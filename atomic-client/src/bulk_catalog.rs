//! Explicit, read-only access to the pinned Java 26.3 reference catalog.
use crate::rules::RuleSet;
use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

const LAYOUT: &[u8] = include_bytes!("../assets/catalog-26.3-layout.json");
const MANIFEST_LIMIT: u64 = 256 * 1024;
const SECTION_LIMIT: u64 = 32 * 1024 * 1024;
const TOTAL_LIMIT: u64 = 128 * 1024 * 1024;

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BulkTarget {
    pub edition: String,
    pub version: String,
    pub protocol: u32,
    pub data_version: u32,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BulkSection {
    pub name: String,
    pub file: String,
    pub sha256: String,
    pub bytes: u64,
    pub max_bytes: u64,
    pub rows: usize,
    pub count_pointer: String,
    pub status: String,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: String,
    target: BulkTarget,
    sections: Vec<BulkSection>,
    summary: BTreeMap<String, usize>,
}

/// Keeps only the root and metadata. Explicit section reads use the same
/// bytes for integrity checks and parsing; nothing is enabled in the game.
#[derive(Debug)]
pub struct BulkCatalog {
    root: PathBuf,
    layout: Manifest,
}

impl BulkCatalog {
    pub fn load(root: &Path) -> Result<Self, String> {
        Self::load_with_layout(root, LAYOUT)
    }

    fn load_with_layout(root: &Path, expected: &[u8]) -> Result<Self, String> {
        let layout = parse_manifest(expected)?;
        validate_manifest(&layout)?;
        let root = ordinary_directory(root)?;
        let actual = read_file(&root.join("manifest.json"), MANIFEST_LIMIT)
            .map_err(|e| format!("Bulk catalog manifest: {e}"))?;
        let actual = parse_manifest(&actual)?;
        validate_manifest(&actual)?;
        if actual != layout {
            return Err("Bulk catalog manifest does not match the pinned layout".into());
        }

        let mut files: BTreeSet<&str> = layout.sections.iter().map(|s| s.file.as_str()).collect();
        files.insert("manifest.json");
        for entry in fs::read_dir(&root).map_err(|_| "Could not enumerate bulk catalog folder")? {
            let name = entry
                .map_err(|_| "Could not read bulk catalog entry")?
                .file_name();
            if !name.to_str().is_some_and(|name| files.remove(name)) {
                return Err("Unexpected entry in bulk catalog folder".into());
            }
        }
        if !files.is_empty() {
            return Err("Bulk catalog is missing required files".into());
        }

        let catalog = Self { root, layout };
        for section in catalog.sections() {
            let bytes = catalog.section_bytes(section)?;
            check_section(&bytes, section)?;
            if matches!(section.name.as_str(), "ordinary-rules" | "container-rules") {
                RuleSet::parse(&bytes)
                    .map_err(|_| format!("Bulk catalog {}: invalid strict rules", section.name))?;
            }
        }
        Ok(catalog)
    }

    pub fn target(&self) -> &BulkTarget {
        &self.layout.target
    }

    pub fn summary(&self) -> &BTreeMap<String, usize> {
        &self.layout.summary
    }

    pub fn sections(&self) -> &[BulkSection] {
        &self.layout.sections
    }

    pub fn read_section(&self, name: &str) -> Result<Value, String> {
        let section = self.section(name)?;
        check_section(&self.section_bytes(section)?, section)
    }

    pub fn ordinary_rules(&self) -> Result<RuleSet, String> {
        self.read_rules("ordinary-rules")
    }

    pub fn container_rules(&self) -> Result<RuleSet, String> {
        self.read_rules("container-rules")
    }

    fn read_rules(&self, name: &str) -> Result<RuleSet, String> {
        let bytes = self.section_bytes(self.section(name)?)?;
        RuleSet::parse(&bytes).map_err(|_| format!("Bulk catalog {name}: invalid strict rules"))
    }

    fn section(&self, name: &str) -> Result<&BulkSection, String> {
        self.sections()
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| "Unknown bulk catalog section".into())
    }

    fn section_bytes(&self, section: &BulkSection) -> Result<Vec<u8>, String> {
        ordinary_directory(&self.root)?;
        let bytes = read_file(&self.root.join(&section.file), section.max_bytes)
            .map_err(|e| format!("Bulk catalog {}: {e}", section.name))?;
        if bytes.len() as u64 != section.bytes {
            return Err(format!("Bulk catalog {}: length mismatch", section.name));
        }
        if format!("{:x}", Sha256::digest(&bytes)) != section.sha256 {
            return Err(format!("Bulk catalog {}: digest mismatch", section.name));
        }
        Ok(bytes)
    }
}

pub(crate) fn strict_value(bytes: &[u8]) -> Result<Value, serde_json::Error> {
    serde_json::from_slice(bytes).map(|Strict(value)| value)
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest, String> {
    let value =
        strict_value(bytes).map_err(|_| "Invalid or duplicate bulk catalog manifest JSON")?;
    serde_json::from_value(value).map_err(|_| "Invalid bulk catalog manifest fields".into())
}

fn validate_manifest(layout: &Manifest) -> Result<(), String> {
    let t = &layout.target;
    if layout.schema != "atomic-catalog-bulk-v1"
        || t.edition != "java"
        || t.version != "26.3"
        || t.protocol != 777
        || t.data_version != 5023
        || layout.sections.is_empty()
        || layout.sections.len() > 128
    {
        return Err("Unsupported bulk catalog schema or target".into());
    }
    let mut names = BTreeSet::new();
    let mut total = 0;
    for s in &layout.sections {
        if s.name.is_empty()
            || s.name == "manifest"
            || s.name.len() > 64
            || !s
                .name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || s.file != format!("{}.json", s.name)
            || !names.insert(&s.name)
            || s.sha256.len() != 64
            || !s
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || s.bytes == 0
            || s.bytes > s.max_bytes
            || s.max_bytes > SECTION_LIMIT
            || s.count_pointer.len() > 256
            || !valid_pointer(&s.count_pointer)
            || s.status.is_empty()
            || s.status.len() > 128
        {
            return Err("Invalid or duplicate bulk catalog section metadata".into());
        }
        total += s.bytes;
        if total > TOTAL_LIMIT {
            return Err("Bulk catalog declared bytes exceed the package limit".into());
        }
    }
    Ok(())
}

fn valid_pointer(pointer: &str) -> bool {
    if !pointer.is_empty() && !pointer.starts_with('/') {
        return false;
    }
    let mut bytes = pointer.bytes();
    while let Some(c) = bytes.next() {
        if c == b'~' && !matches!(bytes.next(), Some(b'0' | b'1')) {
            return false;
        }
    }
    true
}

fn check_section(bytes: &[u8], s: &BulkSection) -> Result<Value, String> {
    let Strict(value) = serde_json::from_slice(bytes)
        .map_err(|_| format!("Bulk catalog {}: malformed or duplicate JSON", s.name))?;
    let count = match value.pointer(&s.count_pointer) {
        Some(Value::Object(rows)) => rows.len(),
        Some(Value::Array(rows)) => {
            if !unique_rows(rows) {
                return Err(format!("Bulk catalog {}: duplicate rows", s.name));
            }
            rows.len()
        }
        _ => return Err(format!("Bulk catalog {}: missing row collection", s.name)),
    };
    if count != s.rows {
        return Err(format!("Bulk catalog {}: row count mismatch", s.name));
    }
    Ok(value)
}

fn unique_rows(rows: &[Value]) -> bool {
    let mut named = BTreeSet::new();
    let mut anonymous = BTreeSet::new();
    for row in rows {
        let identity = row.as_object().and_then(|object| {
            let key = object.get("key").or_else(|| object.get("id"))?.as_str()?;
            // E.g. an art index can have a block and item with the same key.
            Some((object.get("kind").and_then(Value::as_str), key))
        });
        if let Some(identity) = identity {
            if !named.insert(identity) {
                return false;
            }
        } else if !anonymous.insert(row.to_string()) {
            return false;
        }
    }
    true
}

fn unsafe_link(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT, including junctions and mount points.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    false
}

fn ordinary_directory(path: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("Bulk catalog requires an explicit path".into());
    }
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|_| "Could not resolve bulk catalog path")?
            .join(path)
    };
    let mut checked = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::ParentDir => return Err("Parent paths are not bulk catalog folders".into()),
            Component::CurDir => continue,
            Component::Prefix(_) => checked.push(component.as_os_str()),
            Component::RootDir | Component::Normal(_) => {
                checked.push(component.as_os_str());
                let meta = fs::symlink_metadata(&checked)
                    .map_err(|_| "Bulk catalog directory does not exist or is inaccessible")?;
                if !meta.is_dir() || unsafe_link(&meta) {
                    return Err("Bulk catalog directories must be ordinary directories".into());
                }
            }
        }
    }
    Ok(checked)
}

fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>, &'static str> {
    let initial = fs::symlink_metadata(path).map_err(|_| "missing or inaccessible file")?;
    if !initial.is_file() || unsafe_link(&initial) {
        return Err("file is not an ordinary local file");
    }
    if initial.len() > limit {
        return Err("file exceeds its byte limit");
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: don't follow a substituted final link.
        options.custom_flags(0x0020_0000);
    }
    let file = options.open(path).map_err(|_| "could not open file")?;
    let opened = file
        .metadata()
        .map_err(|_| "could not identify opened file")?;
    if !opened.is_file() || unsafe_link(&opened) || opened.len() > limit {
        return Err("opened file is not ordinary or exceeds its byte limit");
    }
    same_file(&initial, &opened)?;
    let mut bytes = Vec::with_capacity(opened.len() as usize);
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "could not read file")?;
    if bytes.len() as u64 > limit {
        return Err("file exceeds its byte limit");
    }
    let after = fs::symlink_metadata(path).map_err(|_| "file changed while reading")?;
    if !after.is_file() || unsafe_link(&after) {
        return Err("file changed while reading");
    }
    same_file(&opened, &after)?;
    Ok(bytes)
}

fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> Result<(), &'static str> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (a.dev(), a.ino()) != (b.dev(), b.ino()) {
            return Err("file was replaced while reading");
        }
    }
    if a.len() != b.len() {
        return Err("file length changed while reading");
    }
    Ok(())
}

// serde_json::Value alone would silently retain the last occurrence of a key.
struct Strict(Value);
struct StrictVisitor;

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor)
    }
}

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON without duplicate keys")
    }
    fn visit_bool<E: Error>(self, v: bool) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_i64<E: Error>(self, v: i64) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_u64<E: Error>(self, v: u64) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_f64<E: Error>(self, v: f64) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_str<E: Error>(self, v: &str) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_unit<E: Error>(self) -> Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut values = Vec::new();
        while let Some(Strict(value)) = seq.next_element()? {
            values.push(value);
        }
        Ok(Strict(Value::Array(values)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
        let mut values = Map::new();
        while let Some((key, Strict(value))) = map.next_entry::<String, Strict>()? {
            if values.insert(key, value).is_some() {
                return Err(A::Error::custom("duplicate JSON key"));
            }
        }
        Ok(Strict(Value::Object(values)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn expected(bytes: &[u8], rows: usize) -> Value {
        json!({
            "schema": "atomic-catalog-bulk-v1",
            "target": {"edition":"java", "version":"26.3", "protocol":777, "data_version":5023},
            "sections": [{"name":"index", "file":"index.json", "sha256":format!("{:x}", Sha256::digest(bytes)),
               "bytes":bytes.len(),"max_bytes":4096,"rows":rows,"count_pointer":"/data~1rows","status":"facts-only"}],
            "summary": {"row_count":rows}
        })
    }

    fn fixture(bytes: &[u8], spec: &Value) -> (tempfile::TempDir, Vec<u8>) {
        let temp = tempfile::tempdir().unwrap();
        let layout = serde_json::to_vec(spec).unwrap();
        fs::write(temp.path().join("manifest.json"), &layout).unwrap();
        fs::write(temp.path().join("index.json"), bytes).unwrap();
        (temp, layout)
    }

    #[test]
    fn only_explicit_reads_and_same_length_changes_fail_hash() {
        let bytes = br#"{"data/rows":[{"key":"k"}]}"#;
        let (temp, layout) = fixture(bytes, &expected(bytes, 1));
        let cat = BulkCatalog::load_with_layout(temp.path(), &layout).unwrap();
        assert_eq!(cat.summary()["row_count"], 1);
        assert_eq!(cat.target().protocol, 777);
        assert_eq!(
            cat.read_section("index").unwrap()["data/rows"][0]["key"],
            "k"
        );
        assert!(cat.read_section("../index").is_err());
        assert!(cat.container_rules().is_err());
        fs::write(
            temp.path().join("index.json"),
            br#"{"data/rows":[{"key":"z"}]}"#,
        )
        .unwrap();
        assert!(
            cat.read_section("index")
                .unwrap_err()
                .contains("digest mismatch")
        );
    }

    #[test]
    fn wrong_target_unknown_fields_duplicate_sections_and_unsafe_filenames_fail() {
        let data = br#"{"data/rows":[]}"#;
        let spec = expected(data, 0);
        let (temp, layout) = fixture(data, &spec);
        for bad in [
            {
                let mut bad = spec.clone();
                bad["target"]["protocol"] = 778.into();
                bad
            },
            {
                let mut bad = spec.clone();
                bad["sections"][0]["file"] = "../index.json".into();
                bad
            },
            {
                let mut bad = spec.clone();
                bad["sections"] = json!([spec["sections"][0].clone(), spec["sections"][0].clone()]);
                bad
            },
            {
                let mut bad = spec.clone();
                bad["extra"] = true.into();
                bad
            },
            {
                let mut bad = spec.clone();
                bad["summary"]["row_count"] = 1.into();
                bad
            },
        ] {
            fs::write(
                temp.path().join("manifest.json"),
                serde_json::to_vec(&bad).unwrap(),
            )
            .unwrap();
            assert!(BulkCatalog::load_with_layout(temp.path(), &layout).is_err());
        }
    }

    #[test]
    fn correct_sha_is_not_enough_for_duplicate_rows_or_keys_and_false_counts() {
        for (data, rows) in [
            (
                br#"{"data/rows":[{"key":"a"},{"key":"a","label":"b"}]}"#.as_slice(),
                2,
            ),
            (
                br#"{"data/rows":{"a":{"label":1,"label":2}}}"#.as_slice(),
                1,
            ),
            (br#"{"data/rows":[]}"#.as_slice(), 1),
        ] {
            let (temp, layout) = fixture(data, &expected(data, rows));
            assert!(BulkCatalog::load_with_layout(temp.path(), &layout).is_err());
        }
    }

    #[test]
    fn section_files_must_match_exactly_and_be_regular() {
        let data = br#"{"data/rows":[]}"#;
        let (temp, layout) = fixture(data, &expected(data, 0));
        let file = temp.path().join("index.json");
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        assert!(BulkCatalog::load_with_layout(temp.path(), &layout).is_err());
        fs::remove_dir(&file).unwrap();
        fs::write(&file, data).unwrap();
        fs::write(temp.path().join("unexpected.json"), b"{}").unwrap();
        assert!(BulkCatalog::load_with_layout(temp.path(), &layout).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlink_root_and_section_are_rejected_even_with_matching_bytes() {
        use std::os::unix::fs::symlink;
        let data = br#"{"data/rows":[]}"#;
        let (temp, layout) = fixture(data, &expected(data, 0));
        let outside = tempfile::tempdir().unwrap();
        let root_alias = outside.path().join("package");
        symlink(temp.path(), &root_alias).unwrap();
        assert!(BulkCatalog::load_with_layout(&root_alias, &layout).is_err());
        let target = outside.path().join("index.json");
        fs::write(&target, data).unwrap();
        let file = temp.path().join("index.json");
        fs::remove_file(&file).unwrap();
        symlink(target, &file).unwrap();
        assert!(BulkCatalog::load_with_layout(temp.path(), &layout).is_err());
    }

    #[test]
    fn recognized_rule_sections_must_pass_the_separate_strict_parser() {
        let data = br#"{"data/rows":[]}"#;
        let mut spec = expected(data, 0);
        spec["sections"][0]["name"] = "ordinary-rules".into();
        spec["sections"][0]["file"] = "ordinary-rules.json".into();
        let (temp, layout) = fixture(data, &spec);
        fs::rename(
            temp.path().join("index.json"),
            temp.path().join("ordinary-rules.json"),
        )
        .unwrap();
        assert!(
            BulkCatalog::load_with_layout(temp.path(), &layout)
                .unwrap_err()
                .contains("invalid strict rules")
        );
    }
}
