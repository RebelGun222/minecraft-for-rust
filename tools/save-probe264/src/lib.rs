//! Strict read-only inspection proof for explicitly authorized disposable copies.
//! This is NOT a native Java save importer. Default level.dat/header scope is unchanged.
//! Separate explicit opt-in inspects one synthetic chunk payload.
#![forbid(unsafe_code)]
mod chunk;
pub use chunk::inspect_authorized_chunk;
// Reuse the production table parser without linking Atomic gameplay/GUI.
// The existing file's embedded registry asset is resolved relative to its
// source, not a second hand-maintained table.
#[allow(dead_code)]
#[path = "../../../atomic-client/src/registry264.rs"]
mod registry264;
use fastnbt::{DeOpts, Value};
use flate2::bufread::GzDecoder;
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File, Metadata},
    io::{self, Cursor, Read},
    path::{Component, Path, PathBuf},
};

const DATA_VERSION: i32 = 5136;
const MAX_LEVEL_COMPRESSED: usize = 8 * 1024 * 1024;
const MAX_LEVEL_NBT: usize = 16 * 1024 * 1024;
const MAX_SEQ: usize = 1_000_000;
const MAX_NODES: usize = 200_000;
const MAX_DEPTH: usize = 64;
const SECTOR: u64 = 4096;
const HEADER: usize = 8192;
const MAX_REGIONS: usize = 64;
type Result<T> = io::Result<T>;

fn fail(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn unsafe_link(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Refuse junctions and all other reparse points, not just symlinks.
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}
fn checked_dir(path: &Path) -> Result<()> {
    for part in path.ancestors() {
        let md = fs::symlink_metadata(part)?;
        if unsafe_link(&md) || !md.is_dir() {
            return Err(fail("linked or non-directory path component"));
        }
    }
    Ok(())
}
fn authorized_root(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute()
        || path.components().any(|c| matches!(c, Component::ParentDir))
        || path.parent().is_none()
    {
        return Err(fail(
            "provide a dedicated absolute copy directory, without '..'",
        ));
    }
    checked_dir(path)?;
    Ok(path.to_path_buf())
}

// Caller must isolate the copy against concurrent renames/writes. Path checks
// plus post-open file metadata are not a race-free openat2 sandbox.
fn open_read(path: &Path) -> Result<(File, Metadata)> {
    checked_dir(path.parent().ok_or_else(|| fail("missing file parent"))?)?;
    let before = fs::symlink_metadata(path)?;
    if unsafe_link(&before) || !before.is_file() {
        return Err(fail("linked or non-regular file"));
    }
    let file = File::open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file()
        || before.len() != opened.len()
        || before.modified()? != opened.modified()?
    {
        return Err(fail("file changed while opening"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if before.nlink() != 1 || opened.nlink() != 1 {
            return Err(fail("hardlinked file is not an isolated copy"));
        }
        if before.dev() != opened.dev() || before.ino() != opened.ino() {
            return Err(fail("file identity changed while opening"));
        }
    }
    Ok((file, opened))
}
fn unchanged(file: &File, before: &Metadata) -> Result<()> {
    let after = file.metadata()?;
    if before.len() != after.len() || before.modified()? != after.modified()? {
        return Err(fail("file changed during inspection"));
    }
    Ok(())
}

// The NBT library's sequence limit alone does not bound recursive depth or
// all allocations. This tiny preflight only validates tag framing and size,
// without interpreting any game-specific data, before using fastnbt.
struct NbtScan<'a> {
    buf: &'a [u8],
    at: usize,
    nodes: usize,
}
impl<'a> NbtScan<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .at
            .checked_add(n)
            .ok_or_else(|| fail("NBT offset overflow"))?;
        let data = self
            .buf
            .get(self.at..end)
            .ok_or_else(|| fail("truncated NBT"))?;
        self.at = end;
        Ok(data)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<usize> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().expect("two bounded bytes")) as usize)
    }
    fn seq(&mut self) -> Result<usize> {
        let raw = i32::from_be_bytes(self.take(4)?.try_into().expect("four bounded bytes"));
        let n = usize::try_from(raw).map_err(|_| fail("negative NBT sequence size"))?;
        if n > MAX_SEQ {
            return Err(fail("NBT sequence exceeds configured bound"));
        }
        Ok(n)
    }
    fn name(&mut self) -> Result<&'a [u8]> {
        let n = self.u16()?;
        let raw = self.take(n)?;
        let decoded =
            cesu8::from_java_cesu8(raw).map_err(|_| fail("invalid Java modified UTF-8"))?;
        if cesu8::to_java_cesu8(decoded.as_ref()).as_ref() != raw {
            return Err(fail("noncanonical Java modified UTF-8"));
        }
        Ok(raw)
    }
    fn node(&mut self, tag: u8, depth: usize) -> Result<()> {
        self.nodes = self
            .nodes
            .checked_add(1)
            .ok_or_else(|| fail("NBT node count overflow"))?;
        if depth > MAX_DEPTH || self.nodes > MAX_NODES {
            return Err(fail("NBT depth or node budget exceeded"));
        }
        match tag {
            1 => {
                self.take(1)?;
            }
            2 => {
                self.take(2)?;
            }
            3 | 5 => {
                self.take(4)?;
            }
            4 | 6 => {
                self.take(8)?;
            }
            7 | 11 | 12 => {
                let n = self.seq()?;
                let width = if tag == 7 {
                    1
                } else if tag == 11 {
                    4
                } else {
                    8
                };
                self.take(
                    n.checked_mul(width)
                        .ok_or_else(|| fail("NBT array byte count overflow"))?,
                )?;
            }
            8 => {
                self.name()?;
            }
            9 => {
                let child = self.byte()?;
                let n = self.seq()?;
                if child > 12 || (child == 0 && n != 0) {
                    return Err(fail("invalid NBT list element type"));
                }
                if n > MAX_NODES.saturating_sub(self.nodes) {
                    return Err(fail("NBT list exceeds node budget"));
                }
                for _ in 0..n {
                    self.node(child, depth + 1)?;
                }
            }
            10 => {
                let mut names = BTreeSet::new();
                loop {
                    let child = self.byte()?;
                    if child == 0 {
                        break;
                    }
                    if child > 12 {
                        return Err(fail("unknown NBT tag id"));
                    }
                    let name = self.name()?;
                    if !names.insert(name) {
                        return Err(fail("duplicate NBT compound key"));
                    }
                    self.node(child, depth + 1)?;
                }
            }
            _ => return Err(fail("invalid NBT payload tag")),
        }
        Ok(())
    }
    fn root(mut self) -> Result<usize> {
        if self.byte()? != 10 {
            return Err(fail("NBT root is not a named compound"));
        }
        let root_name_len = self.name()?.len();
        self.node(10, 0)?;
        if self.at != self.buf.len() {
            return Err(fail("trailing bytes after NBT root"));
        }
        Ok(root_name_len)
    }
}

fn expect_i32(v: Option<&Value>, label: &str) -> Result<i32> {
    match v {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(fail(format!("missing or non-int {label}"))),
    }
}
fn level(root: &Path) -> Result<Json> {
    let path = root.join("level.dat");
    let (mut file, meta) = open_read(&path)?;
    if meta.len() == 0 || meta.len() > MAX_LEVEL_COMPRESSED as u64 {
        return Err(fail("level.dat compressed size out of bounds"));
    }
    let mut compressed = Vec::new();
    (&mut file)
        .take(MAX_LEVEL_COMPRESSED as u64 + 1)
        .read_to_end(&mut compressed)?;
    unchanged(&file, &meta)?;
    if compressed.len() as u64 != meta.len() || !compressed.starts_with(&[0x1f, 0x8b]) {
        return Err(fail("level.dat must be one bounded GZIP member"));
    }
    let mut decoder = GzDecoder::new(Cursor::new(&compressed));
    let mut raw = Vec::new();
    (&mut decoder)
        .take(MAX_LEVEL_NBT as u64 + 1)
        .read_to_end(&mut raw)?;
    if raw.len() > MAX_LEVEL_NBT || decoder.into_inner().position() != compressed.len() as u64 {
        return Err(fail(
            "level.dat decoded size exceeded or trailing/extra GZIP members",
        ));
    }
    let root_name_len = NbtScan {
        buf: &raw,
        at: 0,
        nodes: 0,
    }
    .root()?;
    let nbt: Value = fastnbt::from_bytes_with_opts(&raw, DeOpts::new().max_seq_len(MAX_SEQ))
        .map_err(|e| fail(format!("NBT decode failed: {e}")))?;
    let Value::Compound(top) = nbt else {
        return Err(fail("level.dat non-compound root"));
    };
    let Some(Value::Compound(data)) = top.get("Data") else {
        return Err(fail("missing Data compound; schema unverified"));
    };
    let version = expect_i32(data.get("DataVersion"), "Data.DataVersion")?;
    if version != DATA_VERSION {
        return Err(fail(format!(
            "unsupported DataVersion {version}; expected {DATA_VERSION}"
        )));
    }
    // The pinned data version is enough for the narrowly scoped probe.
    // If optional Version fields exist, they must not contradict it.
    if let Some(v) = data.get("Version") {
        let Value::Compound(v) = v else {
            return Err(fail("invalid Data.Version"));
        };
        if let Some(id) = v.get("Id") {
            if expect_i32(Some(id), "Data.Version.Id")? != DATA_VERSION {
                return Err(fail("conflicting Version.Id"));
            }
        }
        if let Some(name) = v.get("Name") {
            if !matches!(name,Value::String(s) if s=="26.4") {
                return Err(fail("conflicting Version.Name"));
            }
        }
    }
    // Report existence, not contents, of player reference or unknown metadata.
    let known = [
        "DataVersion",
        "Version",
        "version_history",
        "singleplayer_uuid",
    ];
    let unknown = data.keys().filter(|k| !known.contains(&k.as_str())).count();
    Ok(json!({
        "path":"level.dat","compressed_bytes":compressed.len(),"nbt_bytes":raw.len(),"sha256":sha(&compressed),
        "data_version":version,"root_name_bytes":root_name_len,
        "has_version_history":data.contains_key("version_history"),
        "has_singleplayer_uuid":data.contains_key("singleplayer_uuid"),
        "other_data_tags_uninterpreted":unknown,
        "other_root_tags_uninterpreted":top.len()-1,
        "schema_status":"version-gated metadata only; native 26.4 schema unverified"
    }))
}

fn region_coords(name: &str) -> Result<(i32, i32)> {
    let stem = name
        .strip_prefix("r.")
        .and_then(|s| s.strip_suffix(".mca"))
        .ok_or_else(|| fail("unrecognized MCA file name"))?;
    let (x, z) = stem
        .split_once('.')
        .ok_or_else(|| fail("invalid MCA coordinate name"))?;
    let checked = |s: &str| -> Result<i32> {
        let r: i32 = s
            .parse()
            .map_err(|_| fail("non-integral or overflow region coordinate"))?;
        if r.to_string() != s {
            return Err(fail("noncanonical region coordinate"));
        }
        let min = i64::from(r) * 512;
        if min < i64::from(i32::MIN) || min + 511 > i64::from(i32::MAX) {
            return Err(fail("region covers coordinates outside signed block range"));
        }
        Ok(r)
    };
    Ok((checked(x)?, checked(z)?))
}

/// Pure mathematical transform: Euclidean division is required for negatives.
pub fn locate(block_x: i32, block_z: i32) -> Json {
    let cx = block_x.div_euclid(16);
    let cz = block_z.div_euclid(16);
    let rx = cx.div_euclid(32);
    let rz = cz.div_euclid(32);
    let lx = cx.rem_euclid(32);
    let lz = cz.rem_euclid(32);
    json!({"block":[block_x,block_z],"chunk":[cx,cz],"region":[rx,rz],
        "region_filename":format!("r.{rx}.{rz}.mca"),"local_chunk":[lx,lz],"local_block":[block_x.rem_euclid(16),block_z.rem_euclid(16)],"slot":lx+32*lz})
}

fn inspect_header(header: &[u8; HEADER], len: u64, rx: i32, rz: i32) -> Result<Vec<Json>> {
    if len < HEADER as u64 || len % SECTOR != 0 {
        return Err(fail("MCA size is not a complete header plus whole sectors"));
    }
    let file_sectors = len / SECTOR;
    let mut occupied = Vec::new();
    let mut entries = Vec::new();
    for index in 0..1024 {
        let p = index * 4;
        let location = u32::from_be_bytes(header[p..p + 4].try_into().expect("bounded location"));
        if location == 0 {
            continue;
        }
        let offset = u64::from(location >> 8);
        let sectors = u64::from(location & 255);
        let end = offset
            .checked_add(sectors)
            .ok_or_else(|| fail("MCA location overflow"))?;
        if offset < 2 || sectors == 0 || end > file_sectors {
            return Err(fail(format!(
                "MCA slot {index}: location outside allocated data"
            )));
        }
        occupied.push((offset, end, index));
        let lx = (index % 32) as i32;
        let lz = (index / 32) as i32;
        let cx = rx
            .checked_mul(32)
            .and_then(|r| r.checked_add(lx))
            .ok_or_else(|| fail("chunk X overflow"))?;
        let cz = rz
            .checked_mul(32)
            .and_then(|r| r.checked_add(lz))
            .ok_or_else(|| fail("chunk Z overflow"))?;
        let t = 4096 + p;
        let stamp = u32::from_be_bytes(header[t..t + 4].try_into().expect("bounded timestamp"));
        entries.push(
            json!({"slot":index,"local_chunk":[lx,lz],"absolute_chunk":[cx,cz],
            "sector_offset":offset,"sector_count":sectors,"timestamp_seconds":stamp,
            "payload_status":"not read or validated"}),
        );
    }
    occupied.sort_unstable();
    for pair in occupied.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(fail(format!(
                "overlapping MCA allocations at slots {} and {}",
                pair[0].2, pair[1].2
            )));
        }
    }
    Ok(entries)
}

fn region_file(path: &Path, rx: i32, rz: i32) -> Result<Json> {
    let (mut file, meta) = open_read(path)?;
    let len = meta.len();
    if len < HEADER as u64 || len % SECTOR != 0 {
        return Err(fail("MCA length outside header/sector format"));
    }
    let mut header = [0; HEADER];
    // Exactly 8192 bytes and no payload reads, including no compression marker.
    file.read_exact(&mut header)?;
    unchanged(&file, &meta)?;
    let entries = inspect_header(&header, len, rx, rz)?;
    Ok(
        json!({"filename":path.file_name().and_then(|n|n.to_str()).ok_or_else(||fail("non-UTF8 file name"))?,
        "region":[rx,rz],"file_bytes":len,"header_sha256":sha(&header),"present_chunk_slots":entries.len(),"slots":entries}),
    )
}

fn optional_directory(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(md) => {
            if unsafe_link(&md) || !md.is_dir() {
                return Err(fail("linked or non-directory dimension/region path"));
            }
            checked_dir(path)?;
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
fn dimensions(root: &Path) -> Result<Vec<Json>> {
    let mut result = Vec::new();
    let mut total = 0usize;
    // Do not traverse or open arbitrary custom dimensions, player files, .mcc,
    // POI/entities, legacy folders, datapacks or anything outside this allowlist.
    let dims = root.join("dimensions");
    if !optional_directory(&dims)? {
        return Err(fail("dimensions/ absent; 26.4 layout not established"));
    }
    let namespaced = dims.join("minecraft");
    if !optional_directory(&namespaced)? {
        return Err(fail("dimensions/minecraft/ absent"));
    }
    for name in ["overworld", "the_nether", "the_end"] {
        let dir = namespaced.join(name);
        let region = dir.join("region");
        if !optional_directory(&dir)? || !optional_directory(&region)? {
            result.push(json!({"dimension":format!("minecraft:{name}"),"status":"region directory absent; not interpreted as empty world"}));
            continue;
        }
        let mut files = Vec::new();
        let mut skipped = 0usize;
        for entry in fs::read_dir(&region)? {
            let entry = entry?;
            let ty = entry.file_type()?;
            // Refuse suspicious entries in scanned directories even when extension ignored.
            let md = fs::symlink_metadata(entry.path())?;
            if ty.is_symlink() || unsafe_link(&md) || !md.is_file() {
                return Err(fail("linked or non-regular entry in a region directory"));
            }
            let n = entry.file_name();
            let n = n
                .to_str()
                .ok_or_else(|| fail("non-UTF8 region file name"))?;
            if n.ends_with(".mca") {
                let (rx, rz) = region_coords(n)?;
                total += 1;
                if total > MAX_REGIONS {
                    return Err(fail("region count exceeds small-probe limit"));
                }
                files.push((rx, rz, entry.path()));
            } else {
                skipped += 1;
                if skipped > MAX_REGIONS * 1024 {
                    return Err(fail("too many uninspected region-side files"));
                }
            }
        }
        files.sort_by_key(|(rx, rz, _)| (*rx, *rz));
        let mut report = Vec::new();
        for (rx, rz, path) in files {
            report.push(region_file(&path, rx, rz)?);
        }
        result.push(
            json!({"dimension":format!("minecraft:{name}"),"status":"headers only",
            "skipped_non_mca_files":skipped,"regions":report}),
        );
    }
    Ok(result)
}

/// Input is an explicitly authorized copy, not a live game world. No write APIs
/// are used; the caller must additionally isolate the copy from writers.
pub fn inspect_authorized_copy(path: &Path) -> Result<Json> {
    let root = authorized_root(path)?;
    let level = level(&root)?;
    let dims = dimensions(&root)?;
    Ok(
        json!({"probe_version":"0.1.0","target":"Java 26.4 / DataVersion 5136",
        "scope":"read-only level.dat metadata and vanilla region headers",
        "evidence":"synthetic only; native Java 26.4 compatibility is not established",
        "level":level,"dimensions":dims,"chunk_payloads_read":0,
        "world_written":false,"custom_dimensions_uninspected":true}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::{collections::BTreeMap, io::Write};
    use tempfile::TempDir;

    fn nbt(v: i32) -> Vec<u8> {
        fastnbt::to_bytes(&fastnbt::nbt!({"Data":{
            "DataVersion":v,"Version":{"Name":"26.4","Id":v},
            "version_history":[1,2],"singleplayer_uuid":[I;1,2,3,4],
            "future_unknown":{"nested":[L;1,2,3],"sentinel":"preserve me"}
        },"root_unknown":{ "value": [B; 1,2,3] }}))
        .unwrap()
    }
    fn gzip(bytes: &[u8]) -> Vec<u8> {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(bytes).unwrap();
        enc.finish().unwrap()
    }
    fn slot(bytes: &mut [u8], i: usize, offset: u32, count: u8) {
        bytes[i * 4..i * 4 + 4].copy_from_slice(&((offset << 8) | u32::from(count)).to_be_bytes());
        bytes[4096 + i * 4..4100 + i * 4].copy_from_slice(&1234u32.to_be_bytes());
    }
    fn new_fixture(v: i32) -> TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path().join("dimensions/minecraft/overworld/region");
        fs::create_dir_all(&r).unwrap();
        fs::write(d.path().join("level.dat"), gzip(&nbt(v))).unwrap();
        // Payload bytes deliberately arbitrary, proving no payload schema claim.
        let mut f = vec![0; 5 * SECTOR as usize];
        slot(&mut f, 31, 2, 1);
        slot(&mut f, 32, 3, 2);
        f[HEADER..].fill(0xa5);
        fs::write(r.join("r.-1.0.mca"), f).unwrap();
        fs::write(r.join("c.-1.0.mcc"), b"external payload not read").unwrap();
        fs::write(d.path().join("level.dat_old"), b"old uninspected bytes").unwrap();
        d
    }
    fn manifest(root: &Path) -> BTreeMap<PathBuf, (String, u64, std::time::SystemTime)> {
        fn visit(
            root: &Path,
            p: &Path,
            m: &mut BTreeMap<PathBuf, (String, u64, std::time::SystemTime)>,
        ) {
            for e in fs::read_dir(p).unwrap() {
                let e = e.unwrap();
                let path = e.path();
                if e.file_type().unwrap().is_dir() {
                    visit(root, &path, m);
                } else {
                    let md = e.metadata().unwrap();
                    m.insert(
                        path.strip_prefix(root).unwrap().to_path_buf(),
                        (
                            sha(&fs::read(path).unwrap()),
                            md.len(),
                            md.modified().unwrap(),
                        ),
                    );
                }
            }
        }
        let mut out = BTreeMap::new();
        visit(root, root, &mut out);
        out
    }
    #[test]
    fn valid_synthetic_fixture_preserves_every_file_unknown_tags_and_bytes() {
        let d = new_fixture(DATA_VERSION);
        // Read-only permission on actual copy's metadata file (not security proof for root).
        let p = d.path().join("level.dat");
        let mut permissions = fs::metadata(&p).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&p, permissions).unwrap();
        let before = manifest(d.path());
        let a = inspect_authorized_copy(d.path()).unwrap();
        let b = inspect_authorized_copy(d.path()).unwrap();
        assert_eq!(a, b);
        assert_eq!(a["level"]["data_version"], DATA_VERSION);
        assert_eq!(a["level"]["other_data_tags_uninterpreted"], 1);
        assert_eq!(a["level"]["other_root_tags_uninterpreted"], 1);
        assert_eq!(a["level"]["sha256"], before[Path::new("level.dat")].0);
        let region = &a["dimensions"][0]["regions"][0];
        assert_eq!(region["slots"][0]["absolute_chunk"], json!([-1, 0]));
        assert_eq!(region["slots"][1]["absolute_chunk"], json!([-32, 1]));
        assert_eq!(a["dimensions"][0]["skipped_non_mca_files"], 1);
        assert_eq!(a["chunk_payloads_read"], 0);
        assert_eq!(manifest(d.path()), before);
        // Re-enable cleanup on Windows only after confirming the read transaction.
        #[cfg(windows)]
        {
            let mut permissions = fs::metadata(&p).unwrap().permissions();
            permissions.set_readonly(false);
            fs::set_permissions(&p, permissions).unwrap();
        }
    }
    #[test]
    fn negative_coordinate_boundaries() {
        for (x, c, r, l, b) in [
            (-513, -33, -2, 31, 15),
            (-512, -32, -1, 0, 0),
            (-1, -1, -1, 31, 15),
            (0, 0, 0, 0, 0),
            (15, 0, 0, 0, 15),
            (16, 1, 0, 1, 0),
            (511, 31, 0, 31, 15),
            (512, 32, 1, 0, 0),
        ] {
            let p = locate(x, x);
            assert_eq!(p["chunk"], json!([c, c]));
            assert_eq!(p["region"], json!([r, r]));
            assert_eq!(p["local_chunk"], json!([l, l]));
            assert_eq!(p["local_block"], json!([b, b]));
            assert_eq!(p["slot"], 33 * l);
        }
        assert!(region_coords("r.4194304.0.mca").is_err());
        assert!(region_coords("r.-4194305.0.mca").is_err());
        assert_eq!(
            region_coords("r.-4194304.4194303.mca").unwrap(),
            (-4194304, 4194303)
        );
        assert!(region_coords("r.-0.0.mca").is_err());
        assert!(region_coords("r.01.0.mca").is_err());
    }
    #[test]
    fn unsupported_version_and_conflicting_optional_version_fail_closed() {
        for v in [5023, 5135, 5137] {
            let d = new_fixture(v);
            let before = manifest(d.path());
            assert!(
                inspect_authorized_copy(d.path())
                    .unwrap_err()
                    .to_string()
                    .contains("DataVersion")
            );
            assert_eq!(manifest(d.path()), before);
        }
        let d = new_fixture(DATA_VERSION);
        let n = fastnbt::to_bytes(
            &fastnbt::nbt!({"Data":{"DataVersion":DATA_VERSION,"Version":{"Name":"26.4.1"}}}),
        )
        .unwrap();
        fs::write(d.path().join("level.dat"), gzip(&n)).unwrap();
        assert!(
            inspect_authorized_copy(d.path())
                .unwrap_err()
                .to_string()
                .contains("Version.Name")
        );
    }
    #[test]
    fn malformed_gzip_and_trailing_member_rejected() {
        let d = new_fixture(DATA_VERSION);
        let p = d.path().join("level.dat");
        for mut bytes in [
            vec![1, 2, 3],
            gzip(&nbt(DATA_VERSION)).into_iter().take(20).collect(),
            gzip(&nbt(DATA_VERSION)),
        ] {
            if bytes.len() > 20 {
                bytes.extend(gzip(&nbt(DATA_VERSION)));
            }
            fs::write(&p, &bytes).unwrap();
            let before = manifest(d.path());
            assert!(inspect_authorized_copy(d.path()).is_err());
            assert_eq!(manifest(d.path()), before);
        }
    }
    #[test]
    fn nbt_structural_budgets_duplicates_and_trailing_bytes() {
        let mut deep = vec![10, 0, 0];
        for _ in 0..MAX_DEPTH + 2 {
            deep.extend([10, 0, 1, b'x']);
        }
        deep.extend(vec![0; MAX_DEPTH + 3]);
        let huge_list = vec![10, 0, 0, 9, 0, 1, b'a', 1, 0x7f, 0xff, 0xff, 0xff, 0];
        let negative_array = vec![10, 0, 0, 7, 0, 1, b'a', 0xff, 0xff, 0xff, 0xff, 0];
        let duplicate = vec![10, 0, 0, 1, 0, 1, b'a', 0, 1, 0, 1, b'a', 1, 0];
        let invalid_tag = vec![10, 0, 0, 17, 0, 0, 0];
        let invalid_name = vec![10, 0, 0, 1, 0, 1, 0xff, 0, 0];
        let noncanonical_name = vec![10, 0, 0, 1, 0, 1, 0, 0, 0];
        let mut trailing = nbt(DATA_VERSION);
        trailing.push(0);
        for raw in [
            deep,
            huge_list,
            negative_array,
            duplicate,
            invalid_tag,
            invalid_name,
            noncanonical_name,
            trailing,
        ] {
            assert!(
                NbtScan {
                    buf: &raw,
                    at: 0,
                    nodes: 0
                }
                .root()
                .is_err()
            );
        }
    }
    #[test]
    fn oversized_level_declined() {
        let d = new_fixture(DATA_VERSION);
        let p = d.path().join("level.dat");
        fs::write(&p, gzip(&vec![0; MAX_LEVEL_NBT + 1])).unwrap();
        assert!(
            inspect_authorized_copy(d.path())
                .unwrap_err()
                .to_string()
                .contains("decoded size")
        );
        fs::write(&p, vec![0; MAX_LEVEL_COMPRESSED + 1]).unwrap();
        assert!(
            inspect_authorized_copy(d.path())
                .unwrap_err()
                .to_string()
                .contains("compressed size")
        );
    }
    #[test]
    fn all_malformed_region_headers_declined_without_payload_read() {
        let d = new_fixture(DATA_VERSION);
        let p = d
            .path()
            .join("dimensions/minecraft/overworld/region/r.-1.0.mca");
        for (name, offset, count, second_offset, second_count) in [
            ("header sector", 1, 1, 3, 1),
            ("zero count", 2, 0, 3, 1),
            ("offset beyond file", 6, 1, 3, 1),
            ("range beyond file", 4, 2, 3, 1),
            ("overlap", 2, 2, 3, 1),
            ("zero offset", 0, 1, 3, 1),
        ] {
            let mut raw = vec![0; 5 * SECTOR as usize];
            slot(&mut raw, 31, offset, count);
            slot(&mut raw, 32, second_offset, second_count);
            fs::write(&p, raw).unwrap();
            let before = manifest(d.path());
            assert!(inspect_authorized_copy(d.path()).is_err(), "{name}");
            assert_eq!(manifest(d.path()), before);
        }
        for len in [7000, 8193] {
            fs::write(&p, vec![0; len]).unwrap();
            assert!(inspect_authorized_copy(d.path()).is_err());
        }
    }
    #[test]
    fn absent_chunk_is_zero_header_slot_not_air_and_missing_dimension_not_empty_world() {
        let d = new_fixture(DATA_VERSION);
        let p = d
            .path()
            .join("dimensions/minecraft/overworld/region/r.-1.0.mca");
        fs::write(&p, [0; HEADER]).unwrap();
        let r = inspect_authorized_copy(d.path()).unwrap();
        assert_eq!(r["dimensions"][0]["regions"][0]["present_chunk_slots"], 0);
        assert!(
            r["dimensions"][1]["status"]
                .as_str()
                .unwrap()
                .contains("absent")
        );
    }
    #[cfg(unix)]
    #[test]
    fn hardlinked_world_file_is_not_accepted_as_disposable_copy() {
        let a = new_fixture(DATA_VERSION);
        let b = new_fixture(DATA_VERSION);
        let path = b.path().join("level.dat");
        fs::remove_file(&path).unwrap();
        fs::hard_link(a.path().join("level.dat"), &path).unwrap();
        assert!(
            inspect_authorized_copy(b.path())
                .unwrap_err()
                .to_string()
                .contains("hardlinked")
        );
    }
    #[cfg(unix)]
    #[test]
    fn symlinked_root_level_or_region_refused() {
        use std::os::unix::fs::symlink;
        let a = new_fixture(DATA_VERSION);
        let b = new_fixture(DATA_VERSION);
        let link = b.path().join("linked-root");
        symlink(a.path(), &link).unwrap();
        assert!(inspect_authorized_copy(&link).is_err());
        let path = b.path().join("level.dat");
        fs::remove_file(&path).unwrap();
        symlink(a.path().join("level.dat"), &path).unwrap();
        assert!(inspect_authorized_copy(b.path()).is_err());
        let path = a
            .path()
            .join("dimensions/minecraft/overworld/region/r.0.0.mca");
        symlink(b.path().join("level.dat"), &path).unwrap();
        assert!(inspect_authorized_copy(a.path()).is_err());
    }
}
