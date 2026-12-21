//! Prepare a stock VoxelCraft runtime without ever executing its Setup.
use super::{GAME_HASH, GAME_NAME, Profile, ancestry, checked_dir, digest_file, get_https};
use anyhow::{Context, Result, ensure};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
#[cfg(windows)]
use std::process::{Command, Stdio};
#[cfg(windows)]
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct FilePin {
    name: &'static str,
    sha256: &'static str,
    max: u64,
    exact: Option<u64>,
}
impl FilePin {
    const fn exact(name: &'static str, sha256: &'static str, size: u64) -> Self {
        Self { name, sha256, max: size, exact: Some(size) }
    }
    const fn bounded(name: &'static str, sha256: &'static str, max: u64) -> Self {
        Self { name, sha256, max, exact: None }
    }
    fn verify(self, path: &Path) -> Result<()> {
        let hash = digest_file(path, self.max, self.exact)
            .with_context(|| format!("Не удалось проверить размер или тип файла {}.", self.name))?;
        ensure!(hash == self.sha256, "Контрольная сумма {} не совпала.", self.name);
        Ok(())
    }
}

struct Source {
    pin: FilePin,
    url: &'static str,
}
struct Distribution<'a> {
    package: Source,
    tool: Source,
    files: &'a [FilePin],
}

// Exact upstream binaries, fetched directly, never embedded or redistributed.
const STOCK: Distribution<'static> = Distribution {
    package: Source {
        pin: FilePin::exact(
            "VoxelCraft-1.11.0-windows-x64-Setup.exe",
            "f30c166b02eabf4ace1747db9d6b404304c2f283439e6817794fd25b9a5da093",
            14_681_038,
        ),
        url: "https://github.com/BrendanH18/VoxelCraft/releases/download/1.11/VoxelCraft-1.11.0-windows-x64-Setup.exe",
    },
    tool: Source {
        pin: FilePin::exact(
            "innoextract-windows-amd64.exe",
            "5700fb1e82e6812bb341b964470537161e07a127d29eecfe176f5198cf215a59",
            5_427_464,
        ),
        url: "https://github.com/crazy-max/innoextract/releases/download/v1.13.0/innoextract-windows-amd64.exe",
    },
    files: &[
        FilePin::exact(GAME_NAME, GAME_HASH, 36_383_232),
        FilePin::exact("INSTALL.txt", "9f9e209551cb633a12d2b5e73ad16384fbccfdc9876325fd099a66256be32946", 4902),
        FilePin::bounded("LICENSE.txt", "969bf9b5d5766df54a2b1917ef14103d108153c687f98d31357edfe1e27e5ec1", 4096),
        FilePin::bounded("LICENSE-MIT", "e5c78b1e9c40cd7236c34a084b830acc08f26b3a3679fe4d622fad74d9867e3c", 8192),
        FilePin::bounded("LICENSE-APACHE", "3ddf9be5c28fe27dad143a5dc76eea25222ad1dd68934a047064e56ed2fa40c5", 32768),
        FilePin::bounded("THIRD-PARTY-LICENSES.html", "5b8c702fa2ff0b55f6c7907cfd9cceb4c7a278b2002a4b8f2542da8ad5838b5a", 512 * 1024),
    ],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadProgress {
    Fetch { tool: bool, bytes: u64, total: u64 },
    Verify,
    Extract,
    Commit,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortableReady { Existing, Downloaded, Repaired }

pub(super) fn verified_runtime(path: &Path) -> Result<()> {
    verify_files(path, STOCK.files)
}

pub fn download_portable(profile: Profile, report: impl FnMut(DownloadProgress)) -> Result<PortableReady> {
    prepare_with(
        &profile,
        &STOCK,
        |input, output| get_https(input.url, input.pin.max, "120", output),
        unpack,
        report,
    )
}

struct Meter<'a> {
    file: &'a mut File,
    total: u64,
    done: u64,
    next: u64,
    callback: &'a mut dyn FnMut(u64),
}
impl Write for Meter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.done.saturating_add(buf.len() as u64) > self.total {
            return Err(io::Error::other("Download is larger than the pinned input"));
        }
        let count = self.file.write(buf)?;
        self.done += count as u64;
        if self.done >= self.next || self.done == self.total {
            (self.callback)(self.done);
            self.next = self.done.saturating_add(256 * 1024);
        }
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> { self.file.flush() }
}
fn fetch(
    input: &Source,
    path: &Path,
    tool: bool,
    obtain: &mut impl FnMut(&Source, &mut dyn Write) -> Result<()>,
    report: &mut impl FnMut(DownloadProgress),
) -> Result<()> {
    let total = input.pin.max;
    let mut cb = |bytes| report(DownloadProgress::Fetch {tool, bytes, total});
    cb(0);
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut out = Meter { file: &mut file, total, done: 0, next: 256 * 1024, callback: &mut cb };
    obtain(input, &mut out).with_context(|| if tool {
        "Не удалось скачать закреплённый распаковщик."
    } else {
        "Не удалось скачать официальный VoxelCraft."
    })?;
    file.sync_all()?;
    input.pin.verify(path)?;
    Ok(())
}
fn verify_files(root: &Path, pins: &[FilePin]) -> Result<()> {
    ancestry(root)?;
    let mut count = 0;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(pin) = pins.iter().find(|f| name == f.name) else {
            anyhow::bail!("В файлах VoxelCraft обнаружен неожиданный объект.");
        };
        pin.verify(&entry.path())?;
        count += 1;
    }
    ensure!(count == pins.len(), "Пакет VoxelCraft неполон.");
    Ok(())
}
fn activate(profile: &Profile, staged: &Path) -> Result<PortableReady> {
    let dest = profile.runtime();
    // Never follow or replace a reparse point or non-directory target.
    let old = match fs::symlink_metadata(&dest) {
        Ok(_) => { checked_dir(&dest)?; true }
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    if !old {
        fs::rename(staged, &dest).context("Не удалось активировать папку игры.")?;
        return Ok(PortableReady::Downloaded);
    }
    // Preserve the entire old runtime, including any extraneous files. Saves
    // are not inside this directory, and the game lock is held by the caller.
    let backup_root = tempfile::Builder::new().prefix(".runtime-backup-").tempdir_in(&profile.root)?;
    let backup = backup_root.path().join("runtime");
    fs::rename(&dest, &backup).context("Не удалось сохранить прежние файлы игры.")?;
    match fs::rename(staged, &dest) {
        Ok(()) => { let _ = backup_root.keep(); Ok(PortableReady::Repaired) }
        Err(failure) => {
            if fs::rename(&backup, &dest).is_err() {
                let preserved = backup_root.keep();
                anyhow::bail!("Не удалось вернуть предыдущие файлы автоматически; они сохранены в {}.", preserved.display());
            }
            Err(failure).context("Не удалось активировать новые файлы; прежняя папка возвращена.")
        }
    }
}
fn prepare_with(
    profile: &Profile,
    dist: &Distribution<'_>,
    mut obtain: impl FnMut(&Source, &mut dyn Write) -> Result<()>,
    mut extract: impl FnMut(&Path, &Path, &Path, &[FilePin]) -> Result<()>,
    mut report: impl FnMut(DownloadProgress),
) -> Result<PortableReady> {
    let _lease = profile.lock()?;
    let runtime = profile.runtime();
    if verify_files(&runtime, dist.files).is_ok() { return Ok(PortableReady::Existing); }
    // Reject a foreign path before making any network request.
    match fs::symlink_metadata(&runtime) {
        Ok(_) => checked_dir(&runtime)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let stage = tempfile::Builder::new().prefix(".portable-stage-").tempdir_in(&profile.root)?;
    let package = stage.path().join(dist.package.pin.name);
    let tool = stage.path().join(dist.tool.pin.name);
    let extracted = stage.path().join("payload");
    fs::create_dir(&extracted)?;
    fetch(&dist.package, &package, false, &mut obtain, &mut report)?;
    fetch(&dist.tool, &tool, true, &mut obtain, &mut report)?;
    report(DownloadProgress::Verify);
    // Re-check right before the only executable (the tool) is allowed to run.
    dist.package.pin.verify(&package)?;
    dist.tool.pin.verify(&tool)?;
    report(DownloadProgress::Extract);
    extract(&tool, &package, &extracted, dist.files)?;
    ancestry(&extracted)?;
    let app = extracted.join("app");
    let dirs = fs::read_dir(&extracted)?.collect::<io::Result<Vec<_>>>()?;
    ensure!(dirs.len() == 1 && dirs[0].file_name() == "app", "Распаковщик вернул неожиданную структуру.");
    verify_files(&app, dist.files)?;
    report(DownloadProgress::Commit);
    activate(profile, &app)
}

#[cfg(windows)]
fn unpack(tool: &Path, package: &Path, output: &Path, files: &[FilePin]) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::process::CommandExt;

    // Absolute paths in a private staging folder. Read-only sharing prevents
    // replacing verified inputs while the ordinary user-mode tool reads them.
    let open = |p: &Path| OpenOptions::new().read(true).share_mode(1).open(p);
    let _package = open(package)?;
    let _tool = open(tool)?;
    STOCK.package.pin.verify(package)?;
    STOCK.tool.pin.verify(tool)?;
    let mut command = Command::new(tool);
    command.creation_flags(0x0800_0000).current_dir(output)
        .arg("--extract").arg("--output-dir").arg(output);
    for f in files { command.arg("--include").arg(f.name); }
    command.arg(package).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = command.spawn().context("Windows не запустила проверенный распаковщик.")?;
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                ensure!(s.success(), "Распаковщик завершился с ошибкой: {s}.");
                return Ok(());
            }
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(100)),
            other => {
                let _ = child.kill();
                let _ = child.wait();
                other.context("Не удалось дождаться распаковки.")?;
                anyhow::bail!("Распаковка не завершилась за 60 секунд.");
            }
        }
    }
}
#[cfg(not(windows))]
fn unpack(_tool: &Path, _package: &Path, _output: &Path, _files: &[FilePin]) -> Result<()> {
    anyhow::bail!("Распаковка клиента поддерживается только в Windows.")
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIXTURE: Distribution<'static> = Distribution {
        package: Source {
            pin: FilePin::exact("fixture-Setup.exe", "c34c06f7b09aa915ba13b16f38bdf7037d38de2c50a58ad8f9f727d6797780d6", 17), url: "",
        },
        tool: Source {
            pin: FilePin::exact("fixture-tool.exe", "c6fe883bbdd5fc751ab18688302c2a414fdcd7eb09a0fd4f2570fddda92ba0c8", 16), url: "",
        },
        files: &[
            FilePin::exact(GAME_NAME, "7d3ba35d12ff35c0a2d4324efa22d8e7cc0e8800d561f81aa5fb0e6883b7ede8", 16),
            FilePin::exact("LICENSE.txt", "9eeb56c3d22d920f52c57c3e41a1a5de9de586471ef4e46126cbae6e5d67061a", 18),
        ],
    };
    fn test_download(s: &Source, out: &mut dyn Write) -> Result<()> {
        out.write_all(if s.pin.name.ends_with("Setup.exe") {b"atomic-test-setup"} else {b"atomic-test-tool"})?;
        Ok(())
    }
    fn test_app(root: &Path) -> Result<()> {
        let app = root.join("app");
        fs::create_dir(&app)?;
        fs::write(app.join(GAME_NAME), b"atomic-test-game")?;
        fs::write(app.join("LICENSE.txt"), b"atomic-test-notice")?;
        Ok(())
    }
    #[test]
    fn commits_verified_bundle_and_reopens_without_any_download_or_extractor() {
        let home = tempfile::tempdir().unwrap();
        let p = Profile::open_under(home.path()).unwrap();
        fs::write(p.data.join("save-marker"), b"preserve").unwrap();
        let mut events = Vec::new();
        let prepared = prepare_with(&p, &FIXTURE, test_download, |tool, setup, out, _| {
            assert_eq!(fs::read(tool)?, b"atomic-test-tool");
            assert_eq!(fs::read(setup)?, b"atomic-test-setup");
            test_app(out)
        }, |e| events.push(e)).unwrap();
        assert_eq!(prepared, PortableReady::Downloaded);
        assert!(events.contains(&DownloadProgress::Extract));
        assert_eq!(events.last(), Some(&DownloadProgress::Commit));
        let p2 = Profile::open_under(home.path()).unwrap();
        let cached = prepare_with(&p2, &FIXTURE, |_, _| panic!("network not allowed"), |_,_,_,_| panic!("no extractor"), |_| {}).unwrap();
        assert_eq!(cached, PortableReady::Existing);
        assert_eq!(fs::read(p2.data.join("save-marker")).unwrap(), b"preserve");
        assert!(!fs::read_dir(&p.root).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".portable-stage-")));
    }

    #[test]
    fn interrupted_oversized_and_tampered_inputs_never_extract_or_commit() {
        for case in 0..4 {
            let home = tempfile::tempdir().unwrap();
            let p = Profile::open_under(home.path()).unwrap();
            let result = prepare_with(&p, &FIXTURE, |source, out| {
                match (case, source.pin.name) {
                    (0, "fixture-Setup.exe") => { out.write_all(b"partial")?; anyhow::bail!("interrupted"); }
                    (1, "fixture-Setup.exe") => { out.write_all(b"atomic-test-setUp")?; Ok(()) }
                    (2, "fixture-tool.exe") => { out.write_all(b"atomic-test-toOl")?; Ok(()) }
                    (3, "fixture-tool.exe") => { out.write_all(b"much larger untrusted bytes")?; Ok(()) }
                    _ => test_download(source, out),
                }
            }, |_,_,_,_| panic!("bad input reached extraction"), |_| {});
            assert!(result.is_err(), "case={case}");
            assert!(!p.runtime().exists());
            assert!(!fs::read_dir(&p.root).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".portable-stage-")));
        }
    }

    #[test]
    fn unknown_or_incomplete_output_never_replaces_existing_runtime() {
        for missing in [false, true] {
            let home = tempfile::tempdir().unwrap();
            let p = Profile::open_under(home.path()).unwrap();
            fs::create_dir(p.runtime()).unwrap();
            fs::write(p.runtime().join("user-marker"), b"preserve").unwrap();
            let result = prepare_with(&p, &FIXTURE, test_download, |_,_,out,_| {
                test_app(out)?;
                let app = out.join("app");
                if missing { fs::remove_file(app.join("LICENSE.txt"))?; }
                else { fs::write(app.join("unexpected.dll"), b"no")?; }
                Ok(())
            }, |_| {});
            assert!(result.is_err());
            assert_eq!(fs::read(p.runtime().join("user-marker")).unwrap(), b"preserve");
        }
    }

    #[test]
    fn repairs_managed_runtime_and_keeps_old_files_and_saved_world() {
        let home = tempfile::tempdir().unwrap();
        let p = Profile::open_under(home.path()).unwrap();
        fs::create_dir(p.runtime()).unwrap();
        fs::write(p.runtime().join("user-marker"), b"preserve").unwrap();
        fs::write(p.data.join("world"), b"preserve").unwrap();
        let result = prepare_with(&p, &FIXTURE, test_download, |_,_,out,_| test_app(out), |_| {}).unwrap();
        assert_eq!(result, PortableReady::Repaired);
        verify_files(&p.runtime(), FIXTURE.files).unwrap();
        let backup = fs::read_dir(&p.root).unwrap().map(|e| e.unwrap()).find(|e| e.file_name().to_string_lossy().starts_with(".runtime-backup-")).unwrap();
        assert_eq!(fs::read(backup.path().join("runtime/user-marker")).unwrap(), b"preserve");
        assert_eq!(fs::read(p.data.join("world")).unwrap(), b"preserve");
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_in_the_staging_manifest_and_foreign_target() {
        let home = tempfile::tempdir().unwrap();
        let p = Profile::open_under(home.path()).unwrap();
        let outside = home.path().join("external.txt");
        fs::write(&outside, b"atomic-test-game").unwrap();
        let result = prepare_with(&p, &FIXTURE, test_download, |_,_,out,_| {
            test_app(out)?;
            let target = out.join("app").join(GAME_NAME);
            fs::remove_file(&target)?;
            std::os::unix::fs::symlink(&outside,&target)?;
            Ok(())
        }, |_| {});
        assert!(result.is_err() && !p.runtime().exists());
        std::os::unix::fs::symlink(home.path(), p.runtime()).unwrap();
        assert!(prepare_with(&p, &FIXTURE, |_,_| panic!("no download"), |_,_,_,_| panic!("no extractor"), |_| {}).is_err());
        assert_eq!(fs::read(&outside).unwrap(), b"atomic-test-game");
    }
}
