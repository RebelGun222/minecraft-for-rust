use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const TAG: &str = rebel_launcher::distribution::TAG;
const ASSET: &str = rebel_launcher::distribution::EXE;
#[cfg(windows)]
const FEED: &str =
    "https://api.github.com/repos/RebelGun222/minecraft-for-rust/releases?per_page=30";
const REPOSITORY: &str = "https://github.com/RebelGun222/minecraft-for-rust";
#[cfg(windows)]
const STORE: &str = rebel_launcher::distribution::UPDATE_STORE;
const GAME: &str = ASSET;
const MAX_BINARY: u64 = 32 * 1024 * 1024;
#[cfg(windows)]
const MAX_JSON: u64 = 512 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub number: u64,
    hash: String,
    size: u64,
}
impl Build {
    fn new(number: u64, hash: &str, size: u64) -> Result<Self> {
        ensure!(
            number > 0 && valid_hex(hash, 64) && (512..=MAX_BINARY).contains(&size),
            "Invalid Windows asset metadata"
        );
        Ok(Self {
            number,
            hash: hash.to_owned(),
            size,
        })
    }
    fn directory(&self) -> String {
        format!("{}-{}", self.number, self.hash)
    }
    fn path(&self, store: &Path) -> PathBuf {
        store.join(self.directory()).join(GAME)
    }
    fn url(&self) -> String {
        format!(
            "{REPOSITORY}/releases/download/{TAG}{}/{ASSET}",
            self.number
        )
    }
    fn json(&self) -> Value {
        json!({"build":self.number,"sha256":self.hash,"size":self.size})
    }
    fn parse(item: &Value) -> Result<Self> {
        Self::new(
            item["build"].as_u64().context("Missing build number")?,
            item["sha256"].as_str().context("Missing build hash")?,
            item["size"].as_u64().context("Missing build size")?,
        )
    }
}
fn valid_hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}
fn build_number(tag: &str) -> Option<u64> {
    let s = tag.strip_prefix(TAG)?;
    let v = s.parse::<u64>().ok()?;
    (v > 0 && s == v.to_string()).then_some(v)
}
fn offer(data: &[u8], current: u64) -> Result<Option<Build>> {
    let body: Value = serde_json::from_slice(data)?;
    let rows = body.as_array().context("Invalid GitHub releases list")?;
    ensure!(rows.len() <= 30, "Unexpected number of release entries");
    let mut best = None::<Build>;
    let mut seen = std::collections::BTreeSet::new();
    for item in rows {
        if item["draft"].as_bool() != Some(false) || item["prerelease"].as_bool() != Some(rebel_launcher::distribution::PREVIEW) {
            continue;
        }
        let Some(n) = item["tag_name"]
            .as_str()
            .and_then(build_number)
            .filter(|n| *n > current)
        else {
            continue;
        };
        let Some(assets) = item["assets"].as_array() else {
            continue;
        };
        let files = assets
            .iter()
            .filter(|a| a["name"].as_str() == Some(ASSET))
            .collect::<Vec<_>>();
        let [file] = files.as_slice() else { continue };
        if file["state"].as_str() != Some("uploaded") {
            continue;
        }
        let Some(hash) = file["digest"]
            .as_str()
            .and_then(|s| s.strip_prefix("sha256:"))
        else {
            continue;
        };
        let Ok(b) = Build::new(n, hash, file["size"].as_u64().unwrap_or(0)) else {
            continue;
        };
        if file["browser_download_url"].as_str() != Some(b.url().as_str()) {
            continue;
        }
        ensure!(seen.insert(b.number), "Duplicate build tag in update feed");
        if best.as_ref().is_none_or(|older| older.number < b.number) {
            best = Some(b);
        }
    }
    Ok(best)
}

fn true_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !reparse(&m))
}
fn real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !reparse(&m))
}
#[cfg(windows)]
fn reparse(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn reparse(m: &fs::Metadata) -> bool {
    m.file_type().is_symlink()
}
fn pe64_gui(bytes: &[u8]) -> bool {
    let at16 = |n: usize| {
        bytes
            .get(n..n + 2)
            .map(|p| u16::from_le_bytes(p.try_into().unwrap()))
    };
    if bytes.get(..2) != Some(b"MZ") {
        return false;
    }
    let Some(offset) = bytes
        .get(0x3c..0x40)
        .map(|n| u32::from_le_bytes(n.try_into().unwrap()) as usize)
    else {
        return false;
    };
    if offset < 0x40 || offset > bytes.len().saturating_sub(24 + 70) {
        return false;
    }
    bytes.get(offset..offset + 4) == Some(b"PE\0\0")
        && at16(offset + 4) == Some(0x8664)
        && at16(offset + 22).is_some_and(|f| f & 0x2002 == 2)
        && at16(offset + 6).is_some_and(|n| n > 0 && n <= 96)
        && at16(offset + 20).is_some_and(|n| {
            n >= 112
                && offset + 24 + n as usize + 40 * at16(offset + 6).unwrap() as usize <= bytes.len()
        })
        && at16(offset + 24) == Some(0x20b)
        && at16(offset + 24 + 68) == Some(2)
}
fn validate_file(path: &Path, build: &Build) -> Result<()> {
    ensure!(true_file(path), "Invalid update file type");
    let f = fs::File::open(path)?;
    ensure!(
        f.metadata()?.len() == build.size,
        "Update file has the wrong size"
    );
    let mut bytes = Vec::new();
    f.take(build.size + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 == build.size,
        "Incomplete or oversized update"
    );
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == build.hash,
        "Update SHA-256 did not match GitHub"
    );
    ensure!(
        pe64_gui(&bytes),
        "Update is not a GUI Windows x64 executable"
    );
    Ok(())
}
fn token() -> Result<String> {
    use rand_core::{OsRng, RngCore};
    let mut bytes = [0u8; 16];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|e| anyhow::anyhow!("Could not generate an update nonce: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
fn make_folder(path: &Path) -> Result<()> {
    match fs::create_dir(path) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e.into()),
    }
    ensure!(real_dir(path), "Update path must be a regular directory");
    Ok(())
}
fn write_atomic(path: &Path, value: &[u8]) -> Result<()> {
    let dir = path.parent().context("Missing update directory")?;
    let tmp = dir.join(format!(".writing-{}", token()?));
    let out = (|| {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)?;
        file.write_all(value)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if out.is_err() {
        let _ = fs::remove_file(tmp);
    }
    out
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Selection {
    active: Option<Build>,
    previous: Option<Build>,
}
impl Selection {
    fn read(store: &Path) -> Result<Self> {
        let p = store.join("selection.json");
        if !p.try_exists()? {
            return Ok(Self::default());
        }
        ensure!(
            real_dir(store) && true_file(&p),
            "Invalid selection file type"
        );
        let mut bytes = Vec::new();
        fs::File::open(p)?.take(8193).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 8192, "Oversized selection");
        let v: Value = serde_json::from_slice(&bytes)?;
        let field = |k: &str| {
            if v[k].is_null() {
                Ok(None)
            } else {
                Build::parse(&v[k]).map(Some)
            }
        };
        Ok(Self {
            active: field("active")?,
            previous: field("previous")?,
        })
    }
    fn save(&self, store: &Path) -> Result<()> {
        ensure!(real_dir(store), "Invalid selection directory");
        let bytes = serde_json::to_vec(&json!({"active":self.active.as_ref().map(Build::json),
            "previous":self.previous.as_ref().map(Build::json)}))?;
        write_atomic(&store.join("selection.json"), &bytes)
    }
    fn stage(&self, store: &Path, build: Build, current: u64) -> Result<Self> {
        ensure!(
            newer_than(
                build.number,
                current.max(self.active.as_ref().map_or(0, |b| b.number))
            ),
            "Only a newer build can be installed"
        );
        ensure!(
            real_dir(&store.join(build.directory())),
            "Invalid staged folder"
        );
        validate_file(&build.path(store), &build)?;
        // A re-check before updating the pointer prevents replacing a newer
        // build with a stale title menu's earlier offer.
        ensure!(
            Self::read(store)? == *self,
            "Update selection changed; reopen the menu"
        );
        let next = Self {
            active: Some(build),
            previous: self.active.clone(),
        };
        next.save(store)?;
        Ok(next)
    }
    fn reverted(&self) -> Self {
        Self {
            active: self.previous.clone(),
            previous: None,
        }
    }
}
fn download_verified(
    store: &Path,
    build: &Build,
    download: impl FnOnce(&mut fs::File) -> Result<u64>,
) -> Result<()> {
    let dir = store.join(build.directory());
    make_folder(&dir)?;
    let exe = build.path(&store);
    if validate_file(&exe, &build).is_ok() {
        return Ok(());
    }
    let incoming = dir.join(format!(".download-{}", token()?));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&incoming)?;
        ensure!(download(&mut file)? == build.size, "Truncated download");
        file.sync_all()?;
        drop(file);
        validate_file(&incoming, &build)?;
        if validate_file(&exe, &build).is_ok() {
            fs::remove_file(&incoming)?;
            return Ok(());
        }
        if exe.try_exists()? {
            ensure!(true_file(&exe), "Cannot overwrite a linked update file");
        }
        fs::rename(&incoming, &exe)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&incoming);
    }
    result?;
    Ok(())
}
fn newer_than(offer: u64, current: u64) -> bool {
    offer > current
}

fn await_title(
    child: &mut std::process::Child,
    p: &Path,
    nonce: &str,
    timeout: std::time::Duration,
) -> Result<bool> {
    let end = std::time::Instant::now() + timeout;
    let confirms = || {
        true_file(p)
            && fs::File::open(p).ok().is_some_and(|f| {
                let mut s = String::new();
                f.take(33).read_to_string(&mut s).is_ok() && s == nonce
            })
    };
    loop {
        // A ready token proves that a frame was presented, not that the
        // process survived. Never promote an already exited child.
        if child.try_wait()?.is_some() {
            let _ = fs::remove_file(p);
            return Ok(false);
        }
        if confirms() {
            let still_running = child.try_wait()?.is_none();
            let _ = fs::remove_file(p);
            return Ok(still_running);
        }
        if std::time::Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(p);
            return Ok(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

// Production feed/prepare boundary; no runtime override. Tests supply only
// in-memory responses and assert which real decision branch was taken.
fn check_latest(
    current: u64,
    fetch: impl FnOnce() -> Result<Vec<u8>>,
    prepare: impl FnOnce(Build) -> Result<Option<Build>>,
) -> Result<Option<Build>> {
    match offer(&fetch()?, current)? {
        None => Ok(None),
        Some(build) => prepare(build),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Vec<u8> {
        let mut exe = vec![0; 512];
        exe[..2].copy_from_slice(b"MZ");
        exe[0x3c] = 0x80;
        exe[0x80..0x84].copy_from_slice(b"PE\0\0");
        exe[0x84..0x86].copy_from_slice(&0x8664_u16.to_le_bytes());
        exe[0x86] = 1;
        exe[0x94] = 112;
        exe[0x96] = 2;
        exe[0x98..0x9a].copy_from_slice(&0x20b_u16.to_le_bytes());
        exe[0xdc..0xde].copy_from_slice(&2_u16.to_le_bytes());
        exe
    }
    fn r(number: u64, draft: bool, url: &str, hash: &str) -> Value {
        json!({"tag_name":format!("{TAG}{number}"),"draft":draft,"prerelease":rebel_launcher::distribution::PREVIEW,"assets":[
            {"name":ASSET,"digest":format!("sha256:{hash}"),"size":512,"state":"uploaded","browser_download_url":url}
        ]})
    }
    #[test]
    fn only_a_newer_asset_in_the_pinned_repository_is_offered() {
        let hash = "a".repeat(64);
        let allowed = |n| format!("{REPOSITORY}/releases/download/{TAG}{n}/{ASSET}");
        let mut rows = vec![
            r(5, false, &allowed(5), &hash),
            r(7, false, "https://other.invalid/file", &hash),
            r(8, true, &allowed(8), &hash),
            r(12, false, &allowed(12), "missing"),
            r(4, false, &allowed(4), &hash),
        ];
        assert_eq!(
            offer(&serde_json::to_vec(&rows).unwrap(), 4)
                .unwrap()
                .unwrap()
                .number,
            5
        );
        assert!(
            offer(&serde_json::to_vec(&rows).unwrap(), 5)
                .unwrap()
                .is_none()
        );
        rows.push(r(5, false, &allowed(5), &hash));
        assert!(offer(&serde_json::to_vec(&rows).unwrap(), 4).is_err());
        assert_eq!(build_number(&format!("{TAG}001")), None);
        assert_eq!(build_number(&format!("{TAG}../1")), None);
    }

    #[test]
    fn production_latest_current_gate_checks_real_offer_and_never_stages() {
        let hash = "a".repeat(64);
        let release = |n| r(n, false, &format!("{REPOSITORY}/releases/download/{TAG}{n}/{ASSET}"), &hash);
        let current = serde_json::to_vec(&[release(5), release(4)]).unwrap();
        assert_eq!(check_latest(5, || Ok(current), |_| panic!("current must not stage")).unwrap(), None);
        let bad = check_latest(5, || Ok(b"{invalid".to_vec()), |_| panic!("malformed feed must not stage"));
        assert!(bad.is_err());
        let offline = check_latest(5, || anyhow::bail!("network unavailable"), |_| panic!("offline must not stage"));
        assert!(offline.unwrap_err().to_string().contains("network unavailable"));
        let newer = serde_json::to_vec(&[release(6)]).unwrap();
        assert_eq!(
            check_latest(5, || Ok(newer), |build| {
                assert_eq!(build.number, 6);
                Ok(Some(build))
            }).unwrap().unwrap().number,
            6
        );
    }

    #[test]
    fn refuses_game_assets_prereleases_and_non_adjacent_duplicate_builds() {
        let hash = "a".repeat(64);
        let allowed = |n| format!("{REPOSITORY}/releases/download/{TAG}{n}/{ASSET}");
        let mut game = r(11, false, &allowed(11), &hash);
        game["tag_name"] = json!("horizon-26.3-win-11");
        let mut preview = r(12, false, &allowed(12), &hash);
        preview["prerelease"] = json!(!rebel_launcher::distribution::PREVIEW);
        assert!(
            offer(&serde_json::to_vec(&vec![game, preview]).unwrap(), 9)
                .unwrap()
                .is_none()
        );
        let lo = r(10, false, &allowed(10), &hash);
        let hi = r(11, false, &allowed(11), &hash);
        assert!(offer(&serde_json::to_vec(&vec![lo.clone(), hi, lo]).unwrap(), 9).is_err());
    }

    #[test]
    fn stable_and_preview_cannot_install_each_others_releases_even_with_larger_number() {
        let other = if rebel_launcher::distribution::PREVIEW {"atomic-standalone-win-"} else {"atomic-integration-26.4-win-"};
        let hash = "b".repeat(64);
        let mut wrong = r(999999,false,&format!("{REPOSITORY}/releases/download/{other}999999/{ASSET}"),&hash);
        wrong["tag_name"] = json!(format!("{other}999999"));
        assert!(offer(&serde_json::to_vec(&[&wrong]).unwrap(),1).unwrap().is_none());
        wrong["prerelease"] = json!(!rebel_launcher::distribution::PREVIEW);
        assert!(offer(&serde_json::to_vec(&[&wrong]).unwrap(),1).unwrap().is_none());
        assert_ne!(other,TAG);
        let other_asset = if rebel_launcher::distribution::PREVIEW {"Atomic.exe"} else {"Atomic-26.4-Preview.exe"};
        assert_ne!(ASSET,other_asset);
    }
    #[cfg(feature="integration-preview")]
    #[test]
    #[ignore="explicit release-contract test needs the actual compiled candidate Windows GUI executable"]
    fn candidate_bytes_match_frozen_preview5_release_contract() {
        let p=PathBuf::from(std::env::var_os("ATOMIC_TEST_EXE").expect("candidate Windows executable"));
        let hash=std::env::var("EXPECTED_HASH").expect("known candidate hash");
        let n=std::env::var("ATOMIC_TEST_RELEASE_NUMBER").unwrap().parse::<u64>().unwrap();
        assert!(n>5);
        assert_eq!(p.file_name().unwrap(),ASSET);
        let b=Build::new(n,&hash,fs::metadata(&p).unwrap().len()).unwrap();
        let release=json!({"tag_name":format!("{TAG}{n}"),"prerelease":true,"draft":false,
          "assets":[{"name":ASSET,"digest":format!("sha256:{hash}"),"size":b.size,"state":"uploaded","browser_download_url":b.url()}]});
        let rows=serde_json::to_vec(&[&release]).unwrap();
        assert_eq!(offer(&rows,5).unwrap(),Some(b.clone()));
        assert!(offer(&rows,n).unwrap().is_none());
        validate_file(&p,&b).expect("candidate satisfies Preview #5 size, SHA-256 and PE requirements");
        for (k,v) in [("draft",json!(true)),("prerelease",json!(false))] {
            let mut wrong=release.clone();
            wrong[k]=v;
            assert!(offer(&serde_json::to_vec(&[wrong]).unwrap(),5).unwrap().is_none());
        }
    }

    #[test]
    fn damaged_or_wrong_binary_never_changes_selection_and_rollback_preserves_previous() {
        let root = std::env::temp_dir().join(format!("mc-update-test-{}", token().unwrap()));
        make_folder(&root).unwrap();
        let data = sample();
        assert!(pe64_gui(&data));
        let hash = format!("{:x}", Sha256::digest(&data));
        let one = Build::new(1, &hash, 512).unwrap();
        let two = Build::new(2, &hash, 512).unwrap();
        for b in [&one, &two] {
            make_folder(&root.join(b.directory())).unwrap();
        }
        fs::write(one.path(&root), &data).unwrap();
        fs::write(two.path(&root), vec![0; 512]).unwrap();
        let base = Selection::default();
        let first = base.stage(&root, one.clone(), 0).unwrap();
        assert!(base.stage(&root, one.clone(), 0).is_err());
        assert!(first.stage(&root, two.clone(), 1).is_err());
        assert_eq!(Selection::read(&root).unwrap(), first);
        fs::write(two.path(&root), &data).unwrap();
        let next = first.stage(&root, two.clone(), 1).unwrap();
        assert!(next.stage(&root, one.clone(), 2).is_err());
        assert_eq!(next.reverted(), first);
        next.reverted().save(&root).unwrap();
        assert_eq!(Selection::read(&root).unwrap(), first);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn rejects_wrong_asset_size_architecture_subsystem_and_dll() {
        let mut row = r(
            803,
            false,
            &format!("{REPOSITORY}/releases/download/{TAG}803/{ASSET}"),
            &"a".repeat(64),
        );
        for (field, bad) in [
            ("name", json!("other.exe")),
            ("size", json!(MAX_BINARY + 1)),
            ("state", json!("new")),
            ("size", json!(0)),
        ] {
            let old = row["assets"][0][field].take();
            row["assets"][0][field] = bad;
            assert!(
                offer(&serde_json::to_vec(&[&row]).unwrap(), 0)
                    .unwrap()
                    .is_none()
            );
            row["assets"][0][field] = old;
        }
        for (index, value) in [(0x84, 0), (0xdc, 3), (0x97, 0x20), (0x98, 0), (0x86, 0)] {
            let mut exe = sample();
            exe[index] = value;
            assert!(!pe64_gui(&exe));
        }
    }

    #[test]
    fn download_stage_reopen_play_and_rollback() {
        let tmp = tempfile::tempdir().unwrap();
        let store = tmp.path().join(rebel_launcher::distribution::UPDATE_STORE);
        make_folder(&store).unwrap();
        let files = [
            "Atomic/standalone/worlds/default.json",
            "Atomic/settings.json",
        ]
        .map(|name| tmp.path().join(name));
        for p in &files {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b"keep").unwrap();
        }
        let data =
            std::env::var_os("ATOMIC_TEST_EXE").map_or_else(sample, |p| fs::read(p).unwrap());
        let hash = format!("{:x}", Sha256::digest(&data));
        let mut row = r(
            803,
            false,
            &format!("{REPOSITORY}/releases/download/{TAG}803/{ASSET}"),
            &hash,
        );
        row["assets"][0]["size"] = json!(data.len());
        let feed = serde_json::to_vec(&[row]).unwrap();
        let build = offer(&feed, 0).unwrap().unwrap();
        assert!(offer(&feed, 803).unwrap().is_none());
        for bad in [vec![1; data.len()], vec![1; 64]] {
            assert!(
                download_verified(&store, &build, |f| {
                    f.write_all(&bad)?;
                    Ok(bad.len() as u64)
                })
                .is_err()
            );
            assert!(!build.path(&store).exists());
            assert_eq!(Selection::read(&store).unwrap(), Selection::default());
        }
        download_verified(&store, &build, |f| {
            f.write_all(&data)?;
            Ok(data.len() as u64)
        })
        .unwrap();
        let next = Selection::default()
            .stage(&store, build.clone(), 0)
            .unwrap();
        assert!(next.stage(&store, build.clone(), 0).is_err());
        let active = Selection::read(&store).unwrap().active.unwrap();
        let cmd = rebel_launcher::standalone::game_command(&active.path(&store));
        assert_eq!(cmd.get_program(), build.path(&store));
        assert_eq!(cmd.get_args().next().unwrap(), "--atomic-menu");
        fs::write(build.path(&store), b"bad").unwrap();
        assert!(validate_file(&build.path(&store), &build).is_err());
        next.reverted().save(&store).unwrap();
        assert_eq!(Selection::read(&store).unwrap(), Selection::default());
        for p in &files {
            assert_eq!(fs::read(p).unwrap(), b"keep");
        }
    }

    #[test]
    #[ignore = "spawned by the supervisor regression test only"]
    fn test_child_process() {
        let path = std::env::var_os("MC_TEST_READY").unwrap();
        let data = std::env::var("MC_TEST_READY_DATA").unwrap();
        fs::write(path, data.as_bytes()).unwrap();
        if std::env::var_os("MC_TEST_READY_STAY").is_some() {
            // Bounded wait so even a failed test cannot leave an orphan.
            std::thread::sleep(std::time::Duration::from_secs(10));
        }
    }
    #[test]
    fn supervisor_requires_the_matching_title_token() {
        let dir = std::env::temp_dir().join(format!("mc-updater-boot-{}", token().unwrap()));
        make_folder(&dir).unwrap();
        let mark = dir.join("ready");
        let nonce = token().unwrap();
        let spawn = |s: &str, stay: bool| {
            let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
            cmd.args([
                "--ignored",
                "--exact",
                "self_update::tests::test_child_process",
            ])
            .env("MC_TEST_READY", &mark)
            .env("MC_TEST_READY_DATA", s)
            .env_remove("MC_TEST_READY_STAY")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
            if stay {
                cmd.env("MC_TEST_READY_STAY", "1");
            }
            cmd.spawn().unwrap()
        };
        // Wrong token, then matching token from a child KNOWN to have died.
        // wait() before the supervisor call makes this rejection deterministic.
        for text in ["wrong", nonce.as_str()] {
            let mut child = spawn(text, false);
            assert!(child.wait().unwrap().success());
            assert_eq!(fs::read_to_string(&mark).unwrap(), text);
            assert!(!await_title(&mut child, &mark, &nonce, std::time::Duration::from_secs(8)).unwrap());
            assert!(!mark.exists());
        }
        // An incorrect marker is also rejected while its author is still
        // running; the timeout must terminate that child, not promote it.
        let mut wrong_alive = spawn("wrong", true);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while fs::read_to_string(&mark).as_deref().ok() != Some("wrong")
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let wrote_wrong = fs::read_to_string(&mark).as_deref().ok() == Some("wrong");
        let rejected = await_title(&mut wrong_alive, &mark, &nonce, std::time::Duration::from_millis(150));
        let stopped = wrong_alive.try_wait().unwrap().is_some();
        let _ = wrong_alive.kill();
        wrong_alive.wait().unwrap();
        assert!(wrote_wrong);
        assert!(!rejected.unwrap());
        assert!(stopped);
        assert!(!mark.exists());
        let mut alive = spawn(&nonce, true);
        let accepted = await_title(&mut alive, &mark, &nonce, std::time::Duration::from_secs(8));
        // Clean up before asserting, even on failure.
        let was_alive = alive.try_wait().unwrap().is_none();
        let _ = alive.kill();
        alive.wait().unwrap();
        assert!(accepted.unwrap());
        assert!(was_alive);
        assert!(!mark.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        os::windows::{fs::OpenOptionsExt, process::CommandExt},
        process::{Command, Stdio},
        sync::mpsc,
        time::{Duration, Instant},
    };

    const NO_WINDOW: u32 = 0x0800_0000;
    const READY: &str = "ATOMIC_READY_TOKEN";

    fn compiled_build() -> u64 {
        env!("ATOMIC_RELEASE_BUILD").parse().unwrap()
    }

    #[derive(Clone)]
    struct Installation {
        root: PathBuf,
        store: PathBuf,
        current: PathBuf,
    }
    impl Installation {
        fn detect() -> Result<Self> {
            let current = std::env::current_exe()?.canonicalize()?;
            ensure!(
                current
                    .file_name()
                    .and_then(|v| v.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case(GAME)),
                "Use the original launcher filename: {GAME}"
            );
            let parent = current.parent().context("Missing executable directory")?;
            let root = if let Some(store) = parent
                .parent()
                .filter(|p| p.file_name().is_some_and(|n| n == STORE))
            {
                let name = parent
                    .file_name()
                    .and_then(|s| s.to_str())
                    .context("Invalid build folder")?;
                let (ver, hash) = name.split_once('-').context("Invalid build folder name")?;
                ensure!(
                    ver.parse::<u64>().ok() == Some(compiled_build()) && valid_hex(hash, 64),
                    "Update build number does not match release"
                );
                store
                    .parent()
                    .context("Missing installation folder")?
                    .to_owned()
            } else {
                parent.to_owned()
            };
            ensure!(true_file(&root.join(GAME)), "Stable launcher is missing");
            let store = root.join(STORE);
            Ok(Self {
                root,
                store,
                current,
            })
        }
        fn running_stable(&self) -> bool {
            self.current.parent() == Some(self.root.as_path())
        }
        fn relaunch(&self) -> Result<()> {
            Command::new(self.root.join(GAME))
                .current_dir(&self.root)
                .env_remove(READY)
                .spawn()?;
            Ok(())
        }
        fn lock_selection(&self) -> Result<fs::File> {
            ensure!(real_dir(&self.store), "Invalid update folder");
            let path = self.store.join("selection.lock");
            ensure!(
                !path.try_exists()? || true_file(&path),
                "Invalid update lock file"
            );
            fs::OpenOptions::new()
                .create(true)
                .write(true)
                .share_mode(0)
                .open(path)
                .context("Another update is changing the selected build")
        }
        fn change(&self, build: Option<Build>) -> Result<()> {
            let _lock = self.lock_selection()?;
            let old = Selection::read(&self.store)?;
            let previous = if let Some(b) = build {
                old.stage(&self.store, b, compiled_build())?
            } else {
                ensure!(
                    !self.running_stable()
                        && old
                            .active
                            .as_ref()
                            .is_some_and(|a| a.path(&self.store) == self.current),
                    "The running build is no longer selected"
                );
                let previous = old.reverted();
                previous.save(&self.store)?;
                previous
            };
            if let Err(e) = self.relaunch() {
                if Selection::read(&self.store)? == previous {
                    old.save(&self.store)?;
                }
                return Err(e);
            }
            Ok(())
        }
    }

    fn curl(url: &str, dest: &mut impl Write, limit: u64, seconds: &str) -> Result<u64> {
        let sys = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .context("Windows system directory missing")?;
        ensure!(sys.is_absolute(), "Invalid Windows system directory");
        let exe = sys.join("System32").join("curl.exe");
        let mut child = Command::new(exe)
            .creation_flags(NO_WINDOW)
            // -q must be first: never read a user curl config for executable updates.
            .args([
                "-q",
                "--fail",
                "--silent",
                // Only a fixed numeric HTTP code on stderr; never expose response
                // content, credentials, personal paths, or arbitrary HTTP headers.
                "--write-out",
                "%{stderr}%{http_code}",
                "--location",
                "--max-redirs",
                "3",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--connect-timeout",
                "5",
                "--max-time",
                seconds,
                "--max-filesize",
                &limit.to_string(),
                "--user-agent",
                "Atomic-Update/1",
                "--",
                url,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Could not start Windows curl.exe")?;
        let res = std::io::copy(&mut child.stdout.take().unwrap().take(limit + 1), dest);
        if !matches!(res,Ok(n) if n<=limit) {
            let _ = child.kill();
        }
        let status = child.wait()?;
        let n = res?;
        ensure!(n <= limit, "GitHub response exceeded size limit");
        if !status.success() {
            let code = status.code().map_or_else(|| "unknown".into(), |code| code.to_string());
            if status.code() == Some(22) {
                let mut raw = Vec::new();
                child.stderr.take().context("Missing curl status pipe")?.take(4).read_to_end(&mut raw)?;
                if raw.len() == 3 && raw.iter().all(u8::is_ascii_digit) {
                    let http = std::str::from_utf8(&raw)?;
                    anyhow::bail!("GitHub request did not complete (curl exit {code}, HTTP {http})");
                }
            }
            anyhow::bail!("GitHub request did not complete (curl exit {code})");
        }
        Ok(n)
    }
    fn latest(i: &Installation) -> Result<Option<Build>> {
        check_latest(
            compiled_build(),
            || {
                let mut json = Vec::new();
                curl(FEED, &mut json, MAX_JSON, "12")?;
                Ok(json)
            },
            |build| {
                make_folder(&i.store)?;
                if true_file(&failure_path(i, &build)) {
                    return Ok(None);
                }
                download_verified(&i.store, &build, |file| {
                    curl(&build.url(), file, build.size, "60")
                }).context("Could not verify or download offered build")?;
                Ok(Some(build))
            },
        )
    }

    pub struct Menu {
        install: Installation,
        pending: Option<mpsc::Receiver<Result<Option<Build>>>>,
        staged: Option<Build>,
        manual: bool,
        restart_after: Option<Instant>,
        pub status: String,
    }
    impl Menu {
        fn idle(install: Installation) -> Self {
            Self {
                install,
                pending: None,
                staged: None,
                manual: false,
                restart_after: None,
                status: String::new(),
            }
        }
        pub fn new() -> Option<Self> {
            let mut menu = Self::idle(Installation::detect().ok()?);
            menu.start_check(false);
            Some(menu)
        }
        pub fn can_check(&self) -> bool {
            self.pending.is_none() && self.staged.is_none()
        }
        pub fn check(&mut self) {
            self.start_check(true);
        }
        fn start_check(&mut self, manual: bool) {
            if !self.can_check() {
                return;
            }
            self.manual = manual;
            let source = if manual { "manual" } else { "startup" };
            eprintln!("Atomic update: {source} check started");
            let i = self.install.clone();
            let (send, recv) = mpsc::sync_channel(1);
            std::thread::spawn(move || {
                let _ = send.send(latest(&i));
            });
            self.status = "Проверяем обновления…".into();
            self.pending = Some(recv);
        }
        pub fn poll(&mut self) {
            let Some(rx) = &self.pending else { return };
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err(anyhow::anyhow!("Update check stopped"))
                }
            };
            self.pending = None;
            match result {
                Ok(Some(build)) => {
                    eprintln!("Atomic update: available {}", build.number);
                    self.status = format!("Доступна сборка №{}. Atomic перезапустится.", build.number);
                    // The automatic check works as before. A manual check shows the
                    // found version briefly before the same verified restart path.
                    self.restart_after = self.manual.then(|| Instant::now() + Duration::from_secs(2));
                    self.staged = Some(build);
                }
                Ok(None) => {
                    eprintln!("Atomic update: up-to-date");
                    self.status = "Установлена актуальная версия Atomic.".into();
                }
                Err(e) => {
                    eprintln!("Atomic update: unavailable ({e:#})");
                    self.status = "Не удалось проверить обновления. Попробуй ещё раз.".into();
                }
            }
        }
        pub fn ready(&self) -> bool {
            self.staged.is_some()
        }
        pub fn apply(&mut self) -> bool {
            if self.restart_after.is_some_and(|time| Instant::now() < time) {
                return false;
            }
            let Some(build) = self.staged.take() else {
                return false;
            };
            self.restart_after = None;
            match self.install.change(Some(build)) {
                Ok(()) => true,
                Err(e) => {
                    eprintln!("Install update: {e:#}");
                    self.status = "Не удалось перезапустить Atomic. Попробуй ещё раз.".into();
                    false
                }
            }
        }
    }

    #[cfg(test)]
    #[test]
    fn manual_check_has_one_pending_request_and_reports_each_outcome() {
        let tmp = tempfile::tempdir().unwrap();
        let install = Installation {
            root: tmp.path().to_path_buf(),
            store: tmp.path().join(STORE),
            current: tmp.path().join(GAME),
        };
        let mut menu = Menu::idle(install);
        let fake = Build::new(compiled_build() + 1, &"1".repeat(64), 512).unwrap();
        let current = check_latest(
            compiled_build(),
            || Ok(b"[]".to_vec()),
            |_| panic!("no offer must not stage"),
        );
        for (result, expected) in [
            (Err(anyhow::anyhow!("offline")), "Попробуй ещё раз"),
            (current, "актуальная версия"),
            (Ok(Some(fake)), "Доступна сборка"),
        ] {
            assert!(menu.can_check());
            let (tx, rx) = mpsc::sync_channel(1);
            menu.manual = true;
            menu.pending = Some(rx);
            assert!(!menu.can_check());
            menu.check(); // Must retain this receiver, not start a second request.
            tx.send(result).unwrap();
            menu.poll();
            assert!(menu.status.contains(expected));
        }
        assert!(menu.ready());
        assert!(!menu.can_check());
        assert!(!menu.apply()); // No restart before the manual result has been shown.
        assert!(!tmp.path().join(STORE).exists());
    }

    // The launcher waits for the title window to present a frame. An EXE that
    // never reaches this point is not promoted, even if CreateProcess succeeds.
    fn failure_path(i: &Installation, b: &Build) -> PathBuf {
        i.store.join(format!(".failed-{}", b.directory()))
    }
    fn ready_path(i: &Installation, nonce: &str) -> PathBuf {
        i.store.join(format!(".ready-{nonce}"))
    }
    pub fn mark_ready() {
        let Ok(nonce) = std::env::var(READY) else {
            return;
        };
        if !valid_hex(&nonce, 32) {
            return;
        }
        let Ok(i) = Installation::detect() else {
            return;
        };
        if !i.running_stable() && real_dir(&i.store) {
            let p = ready_path(&i, &nonce);
            if let Ok(mut f) = fs::OpenOptions::new().create_new(true).write(true).open(p) {
                let _ = f.write_all(nonce.as_bytes());
            }
        }
    }
    fn try_boot(i: &Installation, build: &Build) -> Result<bool> {
        if !newer_than(build.number, compiled_build()) {
            return Ok(false);
        }
        let nonce = token()?;
        let p = ready_path(i, &nonce);
        let path = build.path(&i.store);
        ensure!(
            real_dir(&i.store.join(build.directory())),
            "Invalid staged folder"
        );
        let guard = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)?;
        validate_file(&path, build)?;
        let mut child = Command::new(path)
            .current_dir(&i.root)
            .env(READY, &nonce)
            .spawn()?;
        let up = await_title(&mut child, &p, &nonce, Duration::from_secs(30))?;
        drop(guard);
        Ok(up)
    }

    pub fn boot() -> bool {
        let Ok(i) = Installation::detect() else {
            return false;
        };
        if !i.running_stable() {
            return false;
        }
        let Ok(mut selection) = Selection::read(&i.store) else {
            return false;
        };
        for _ in 0..2 {
            let Some(active) = &selection.active else {
                return false;
            };
            if !newer_than(active.number, compiled_build()) {
                return false;
            }
            match try_boot(&i, active) {
                Ok(true) => return true,
                Ok(false) => eprintln!(
                    "Update build {} did not keep a ready title process alive.",
                    active.number
                ),
                Err(e) => eprintln!("Update build {} failed: {e:#}", active.number),
            }
            let _ = write_atomic(&failure_path(&i, active), b"failed\n");
            let fallback = selection.reverted();
            {
                let Ok(_lock) = i.lock_selection() else {
                    return false;
                };
                if Selection::read(&i.store).ok().as_ref() != Some(&selection)
                    || fallback.save(&i.store).is_err()
                {
                    return false;
                }
            }
            selection = fallback;
        }
        false
    }
}
#[cfg(windows)]
pub use windows::{Menu, boot, mark_ready};
