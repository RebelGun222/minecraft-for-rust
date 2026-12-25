//! Experimental, opt-in inspection of exactly one synthetic MCA chunk.
//! Modern section palette assumptions below are not independently measured
//! against an actual Java 26.4 world. No game import or serialization.
use super::{
    DATA_VERSION, HEADER, MAX_SEQ, NbtScan, Result, SECTOR, authorized_root, expect_i32, fail,
    inspect_header, level, locate, open_read, sha, unchanged,
};
use crate::registry264::registry;
use fastnbt::{DeOpts, Value};
use flate2::bufread::{GzDecoder, ZlibDecoder};
use serde_json::{Value as Json, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{Cursor, Read, Seek, SeekFrom},
    path::Path,
};
// An internal Anvil record occupies at most 255 sectors. Limits deliberately
// decline larger/external chunks and decompression bombs, not theoretical maxima.
const MAX_CHUNK_COMPRESSED: usize = 255 * 4096 - 5;
const MAX_CHUNK_NBT: usize = 8 * 1024 * 1024;
const MAX_SECTIONS: usize = 64;
const CELLS: usize = 4096;

fn decode_payload(compression: u8, compressed: &[u8]) -> Result<Vec<u8>> {
    if compression & 0x80 != 0 {
        return Err(fail(
            "external chunk flag refused; .mcc files are never opened",
        ));
    }
    if compressed.is_empty() || compressed.len() > MAX_CHUNK_COMPRESSED {
        return Err(fail(
            "chunk compressed byte size outside dedicated probe bound",
        ));
    }
    let mut raw = Vec::new();
    let used = match compression {
        1 => {
            let mut d = GzDecoder::new(Cursor::new(compressed));
            (&mut d)
                .take(MAX_CHUNK_NBT as u64 + 1)
                .read_to_end(&mut raw)?;
            d.into_inner().position()
        }
        2 => {
            let mut d = ZlibDecoder::new(Cursor::new(compressed));
            (&mut d)
                .take(MAX_CHUNK_NBT as u64 + 1)
                .read_to_end(&mut raw)?;
            d.into_inner().position()
        }
        3 => {
            raw.extend_from_slice(compressed);
            compressed.len() as u64
        }
        _ => {
            return Err(fail(format!(
                "unsupported internal chunk compression marker {compression}"
            )));
        }
    };
    if raw.len() > MAX_CHUNK_NBT {
        return Err(fail("decoded chunk exceeds bounded NBT byte size"));
    }
    if used != compressed.len() as u64 {
        return Err(fail(
            "trailing bytes or additional compressed stream in chunk",
        ));
    }
    Ok(raw)
}
fn compound<'a>(value: Option<&'a Value>, label: &str) -> Result<&'a HashMap<String, Value>> {
    match value {
        Some(Value::Compound(c)) => Ok(c),
        _ => Err(fail(format!("missing or non-compound {label}"))),
    }
}
fn list<'a>(value: Option<&'a Value>, label: &str) -> Result<&'a [Value]> {
    match value {
        Some(Value::List(c)) => Ok(c),
        _ => Err(fail(format!("missing or non-list {label}"))),
    }
}
fn palette_entry(value: &Value) -> Result<(u16, Json)> {
    // Official 26.3 changed the codec field names and introduced compact
    // defaults; the exact Minestom 26.4 writer omits default-valued properties.
    // Heterogeneous NBT lists use a single empty-name compound wrapper for
    // a string; reject every other wrapper and ambiguous legacy spelling.
    let (name, stored, encoding) = match value {
        Value::String(name) => (name.as_str(), None, "compact default string"),
        Value::Compound(entry) if entry.len() == 1 && entry.contains_key("") => {
            let Some(Value::String(name)) = entry.get("") else {
                return Err(fail("unsupported heterogeneous block-state wrapper"));
            };
            (name.as_str(), None, "boxed compact default string")
        }
        Value::Compound(entry) => {
            if entry.contains_key("Name") || entry.contains_key("Properties") {
                return Err(fail(
                    "legacy Name/Properties palette entry refused for DataVersion 5136",
                ));
            }
            if entry.keys().any(|k| k != "id" && k != "properties") {
                return Err(fail("unrecognized 26.4 palette entry field"));
            }
            let name = match entry.get("id") {
                Some(Value::String(n)) => n.as_str(),
                _ => return Err(fail("missing or non-string palette id")),
            };
            (name, entry.get("properties"), "id/properties compound")
        }
        _ => return Err(fail("unsupported palette entry type")),
    };
    let reg = registry();
    let default = reg
        .default_state(name)
        .ok_or_else(|| fail("unknown canonical block id"))?;
    let default_state = reg
        .state_key(default)
        .ok_or_else(|| fail("registry default state missing"))?;
    if default_state.block_key != name {
        return Err(fail("registry default state owner disagreement"));
    }
    let mut props = default_state
        .properties
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let mut explicit = BTreeMap::new();
    if let Some(value) = stored {
        for (key, value) in compound(Some(value), "palette properties")? {
            let Value::String(value) = value else {
                return Err(fail("non-string palette property value"));
            };
            let Some(default_value) = props.get_mut(key.as_str()) else {
                return Err(fail("unrecognized block-state property key"));
            };
            *default_value = value.as_str();
            explicit.insert(key.as_str(), value.as_str());
        }
    }
    let pairs = props.iter().map(|(&k, &v)| (k, v)).collect::<Vec<_>>();
    let id = reg
        .state_id(name, &pairs)
        .ok_or_else(|| fail("unrecognized canonical state or invalid property value"))?;
    let state = reg
        .state_key(id)
        .ok_or_else(|| fail("registry reverse state missing"))?;
    let reverse = state.properties.into_iter().collect::<BTreeMap<_, _>>();
    if state.block_key != name || reverse != props {
        return Err(fail("registry state round-trip disagreement"));
    }
    Ok((
        id,
        json!({"name":name,"properties":props,"explicit_properties":explicit,
        "defaulted_properties":props.keys().filter(|k|!explicit.contains_key(*k)).count(),
        "palette_encoding":encoding,"state_id":id}),
    ))
}

/// Decode modern compact non-spanning long packing. This is a conservative
/// synthetic schema proof, not a native 26.4 byte-equality claim.
fn indices(data: Option<&Value>, palette_len: usize) -> Result<Vec<usize>> {
    if !(1..=CELLS).contains(&palette_len) {
        return Err(fail("section palette size unsupported"));
    }
    if palette_len == 1 {
        if data.is_some() {
            return Err(fail(
                "single-entry palette must omit packed data in this probe",
            ));
        }
        return Ok(vec![0; CELLS]);
    }
    let bits = ((usize::BITS - (palette_len - 1).leading_zeros()) as usize).max(4);
    let per = 64 / bits;
    let count = CELLS.div_ceil(per);
    let Some(Value::LongArray(words)) = data else {
        return Err(fail("multi-entry palette requires an NBT LongArray"));
    };
    if words.len() != count {
        return Err(fail("packed section long-array length mismatch"));
    }
    let mask = (1u64 << bits) - 1;
    let mut result = Vec::with_capacity(CELLS);
    for &signed in words.iter() {
        let word = signed as u64; // NBT long is signed, bit storage is unsigned.
        let used = per.min(CELLS - result.len());
        let used_bits = used * bits;
        // Refuse ambiguous unused high bits, even for the final partial word.
        // This is a deliberate narrow synthetic acceptance rule.
        if used_bits < 64 && word >> used_bits != 0 {
            return Err(fail("nonzero unused packed-long bits"));
        }
        for cell in 0..used {
            let i = ((word >> (cell * bits)) & mask) as usize;
            if i >= palette_len {
                return Err(fail("packed section palette index out of range"));
            }
            result.push(i);
        }
    }
    if result.len() != CELLS {
        return Err(fail("section did not resolve exactly 4096 cells"));
    }
    Ok(result)
}
fn inspect_section(section: &Value) -> Result<(i8, Json)> {
    let section = compound(Some(section), "section")?;
    let y = match section.get("Y") {
        Some(Value::Byte(y)) => *y,
        _ => return Err(fail("section requires signed-byte Y")),
    };
    // Missing block_states is NOT inferred to mean air.
    let states = compound(section.get("block_states"), "section block_states")?;
    if states.keys().any(|k| k != "palette" && k != "data") {
        return Err(fail("unrecognized block_states field"));
    }
    let palette = list(states.get("palette"), "section palette")?;
    if !(1..=CELLS).contains(&palette.len()) {
        return Err(fail("section palette size unsupported"));
    }
    let mut resolved = Vec::with_capacity(palette.len());
    let mut descriptions = Vec::with_capacity(palette.len());
    let mut seen = BTreeSet::new();
    for row in palette {
        let (id, description) = palette_entry(row)?;
        if !seen.insert(id) {
            return Err(fail("duplicate resolved section palette state"));
        }
        resolved.push(id);
        descriptions.push(description);
    }
    let indexes = indices(states.get("data"), palette.len())?;
    let mut counts = vec![0usize; palette.len()];
    let mut cells = Vec::with_capacity(CELLS * 2);
    for i in indexes.iter().copied() {
        counts[i] += 1;
        cells.extend(resolved[i].to_be_bytes());
    }
    let palette = descriptions
        .into_iter()
        .enumerate()
        .map(|(i, mut d)| {
            d["palette_index"] = json!(i);
            d["cells"] = json!(counts[i]);
            d
        })
        .collect::<Vec<_>>();
    Ok((
        y,
        json!({
            "section_y":y,"block_y_range":[i32::from(y)*16,i32::from(y)*16+15],
            "cells_decoded":CELLS,"palette":palette,
            "packing":if resolved.len()==1 {"single palette, no packed data"}else{"non-spanning padded long array"},
            "cell_order":"x + 16*z + 256*y (local section coordinates)",
            "state_ids_u16_be_sha256":sha(&cells),
            "sample_state_ids":[resolved[indexes[0]],resolved[indexes[15]],resolved[indexes[16]],resolved[indexes[255]],resolved[indexes[256]],resolved[indexes[4095]]],
            "sample_linear_indices":[0,15,16,255,256,4095],
            "other_section_tags_uninterpreted":section.len()-2,
        }),
    ))
}
fn inspect_nbt(raw: &[u8], cx: i32, cz: i32) -> Result<Json> {
    // Existing preflight checks sequence/node/depth budgets, duplicate tag
    // names, canonical Java CESU-8, and exact NBT frame before fastnbt.
    let name_len = NbtScan {
        buf: raw,
        at: 0,
        nodes: 0,
    }
    .root()?;
    let value: Value = fastnbt::from_bytes_with_opts(raw, DeOpts::new().max_seq_len(MAX_SEQ))
        .map_err(|e| fail(format!("chunk NBT decode failed: {e}")))?;
    let top = compound(Some(&value), "chunk root")?;
    if expect_i32(top.get("DataVersion"), "chunk DataVersion")? != DATA_VERSION {
        return Err(fail("unsupported chunk DataVersion"));
    }
    if expect_i32(top.get("xPos"), "chunk xPos")? != cx
        || expect_i32(top.get("zPos"), "chunk zPos")? != cz
    {
        return Err(fail("chunk NBT coordinates disagree with header slot"));
    }
    let sections = list(top.get("sections"), "chunk sections")?;
    if !(1..=MAX_SECTIONS).contains(&sections.len()) {
        return Err(fail("section count outside synthetic probe bound"));
    }
    let mut checked = BTreeMap::new();
    for section in sections {
        let (y, report) = inspect_section(section)?;
        if checked.insert(y, report).is_some() {
            return Err(fail("duplicate section Y"));
        }
    }
    let counts = registry().counts();
    if (counts[1], counts[2]) != (1311, 37840) {
        return Err(fail("unexpected registry block/state counts"));
    }
    Ok(json!({
        "data_version":DATA_VERSION,"absolute_chunk":[cx,cz],"root_name_bytes":name_len,
        "registry_blocks":counts[1],"registry_states":counts[2],
        "sections_decoded":checked.len(),"cells_decoded":checked.len()*CELLS,
        "sections":checked.into_values().collect::<Vec<_>>(),
        "other_chunk_tags_uninterpreted":top.len()-4,
    }))
}
/// Read one explicit internal region slot from a quiescent synthetic copy.
/// X/Z are signed block coordinates; the existing Euclidean locate transform
/// maps them to region/chunk/slot without truncation on negative inputs.
pub fn inspect_authorized_chunk(
    path: &Path,
    dimension: &str,
    block_x: i32,
    block_z: i32,
) -> Result<Json> {
    let root = authorized_root(path)?;
    let name = match dimension {
        "minecraft:overworld" => "overworld",
        "minecraft:the_nether" => "the_nether",
        "minecraft:the_end" => "the_end",
        _ => {
            return Err(fail(
                "unsupported dimension; select an exact vanilla namespace",
            ));
        }
    };
    // Check copied level version as well as payload version, without touching
    // the default inspector or scanning unrelated region files.
    let level = level(&root)?;
    let cx = block_x.div_euclid(16);
    let cz = block_z.div_euclid(16);
    let rx = cx.div_euclid(32);
    let rz = cz.div_euclid(32);
    let slot = (cx.rem_euclid(32) + 32 * cz.rem_euclid(32)) as usize;
    let filename = format!("r.{rx}.{rz}.mca");
    let path = root
        .join("dimensions/minecraft")
        .join(name)
        .join("region")
        .join(&filename);
    let (mut file, meta) = open_read(&path)?;
    if meta.len() < HEADER as u64 || meta.len() % SECTOR != 0 {
        return Err(fail("MCA length outside header/sector format"));
    }
    let mut header = [0; HEADER];
    file.read_exact(&mut header)?;
    // Validate all header allocations incl. overlaps before any record read.
    inspect_header(&header, meta.len(), rx, rz)?;
    let loc = u32::from_be_bytes(
        header[slot * 4..slot * 4 + 4]
            .try_into()
            .expect("bounded location"),
    );
    if loc == 0 {
        return Err(fail("requested chunk slot is absent; not inferred as air"));
    }
    let off = u64::from(loc >> 8) * SECTOR;
    let allocated = u64::from(loc & 255) * SECTOR;
    file.seek(SeekFrom::Start(off))?;
    let mut record = [0; 5];
    file.read_exact(&mut record)?;
    let length = u64::from(u32::from_be_bytes(
        record[..4].try_into().expect("bounded record length"),
    ));
    // Anvil length excludes the four-byte length itself, includes the
    // compression marker. No read can cross the selected allocation.
    let compression = record[4];
    // External records may contain ONLY the marker (length=1); refuse
    // them by the external flag before applying internal payload length rules.
    if compression & 0x80 != 0 {
        return Err(fail(
            "external chunk flag refused; .mcc files are never opened",
        ));
    }
    if length < 2 || length > allocated - 4 || length - 1 > MAX_CHUNK_COMPRESSED as u64 {
        return Err(fail(
            "chunk length outside selected sector allocation/budget",
        ));
    }
    if !matches!(compression, 1..=3) {
        return Err(fail(format!(
            "unsupported internal chunk compression marker {compression}"
        )));
    }
    let mut compressed = vec![0; (length - 1) as usize];
    file.read_exact(&mut compressed)?;
    // Read no sector padding, neighboring record, .mcc, or other payload.
    unchanged(&file, &meta)?;
    let raw = decode_payload(compression, &compressed)?;
    let chunk = inspect_nbt(&raw, cx, cz)?;
    Ok(json!({
        "probe_version":"0.2.0-synthetic-chunk","target":"Java 26.4 / DataVersion 5136",
        "scope":"read-only level metadata + one explicit internal chunk payload; block-state sections only",
        "evidence":"synthetic only; native Java 26.4 disk compatibility/byte equality not established",
        "dimension":dimension,"location":locate(block_x,block_z),"level":level,
        "region_filename":filename,"header_sha256":sha(&header),"sector_offset":loc>>8,"sector_count":loc&255,
        "compression":match compression{1=>"gzip",2=>"zlib",_=>"uncompressed"},
        "record_bytes":length+4,"encoded_payload_bytes":compressed.len(),"encoded_payload_sha256":sha(&compressed),
        "decoded_nbt_bytes":raw.len(),"decoded_nbt_sha256":sha(&raw),"chunk":chunk,
        "chunk_payloads_read":1,"world_written":false,"other_chunks_uninspected":true
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastnbt::LongArray;
    use flate2::{
        Compression,
        write::{GzEncoder, ZlibEncoder},
    };
    use std::{fs, io::Write};
    use tempfile::TempDir;

    fn comp(rows: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
        Value::Compound(rows.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }
    fn text(s: &str) -> Value {
        Value::String(s.to_owned())
    }
    fn pal(name: &str, props: &[(&str, &str)]) -> Value {
        let mut rows = HashMap::from([("id".into(), text(name))]);
        if !props.is_empty() {
            rows.insert(
                "properties".into(),
                Value::Compound(
                    props
                        .iter()
                        .map(|(k, v)| (k.to_string(), text(v)))
                        .collect(),
                ),
            );
        }
        Value::Compound(rows)
    }
    fn section(y: i8, palette: Vec<Value>, data: Option<Value>) -> Value {
        let mut states = HashMap::from([("palette".into(), Value::List(palette))]);
        if let Some(data) = data {
            states.insert("data".into(), data);
        }
        comp([
            ("Y", Value::Byte(y)),
            ("block_states", Value::Compound(states)),
        ])
    }
    fn chunk(version: i32, cx: i32, cz: i32, sections: Vec<Value>) -> Vec<u8> {
        fastnbt::to_bytes(&comp([
            ("DataVersion", Value::Int(version)),
            ("xPos", Value::Int(cx)),
            ("zPos", Value::Int(cz)),
            ("sections", Value::List(sections)),
            ("uninterpreted", text("opaque synthetic value")),
        ]))
        .unwrap()
    }
    fn encode(ty: u8, raw: &[u8]) -> Vec<u8> {
        match ty {
            1 => {
                let mut e = GzEncoder::new(Vec::new(), Compression::fast());
                e.write_all(raw).unwrap();
                e.finish().unwrap()
            }
            2 => {
                let mut e = ZlibEncoder::new(Vec::new(), Compression::fast());
                e.write_all(raw).unwrap();
                e.finish().unwrap()
            }
            3 => raw.to_vec(),
            _ => panic!("only supported encoder"),
        }
    }
    fn fixture() -> TempDir {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("dimensions/minecraft/overworld/region")).unwrap();
        let data = fastnbt::to_bytes(&fastnbt::nbt!({"Data":{"DataVersion":5136}})).unwrap();
        fs::write(d.path().join("level.dat"), encode(1, &data)).unwrap();
        fs::write(
            d.path()
                .join("dimensions/minecraft/overworld/region/c.-1.-1.mcc"),
            b"external sentinel untouched",
        )
        .unwrap();
        d
    }
    fn region(d: &TempDir) -> std::path::PathBuf {
        d.path()
            .join("dimensions/minecraft/overworld/region/r.-1.-1.mca")
    }
    fn put_record(d: &TempDir, ty: u8, payload: &[u8], length: Option<u32>) {
        let sectors = (payload.len() + 5).div_ceil(SECTOR as usize).max(1);
        assert!(sectors <= 255);
        let mut file = vec![0; (3 + sectors) * SECTOR as usize];
        // Unrelated slot 0's invalid sentinel must NEVER be read.
        file[0..4].copy_from_slice(&0x0201u32.to_be_bytes());
        file[8192..12288].fill(0xc7);
        let loc = (3u32 << 8) | sectors as u32;
        file[4092..4096].copy_from_slice(&loc.to_be_bytes());
        file[8188..8192].copy_from_slice(&123456u32.to_be_bytes());
        file[12288..12292]
            .copy_from_slice(&length.unwrap_or((payload.len() + 1) as u32).to_be_bytes());
        file[12292] = ty;
        file[12293..12293 + payload.len()].copy_from_slice(payload);
        fs::write(region(d), file).unwrap();
    }
    fn run(d: &TempDir) -> Result<Json> {
        inspect_authorized_chunk(d.path(), "minecraft:overworld", -1, -1)
    }
    fn assert_unchanged(d: &TempDir, action: impl FnOnce()) {
        let paths = [
            d.path().join("level.dat"),
            region(d),
            d.path()
                .join("dimensions/minecraft/overworld/region/c.-1.-1.mcc"),
        ];
        let before = paths
            .iter()
            .map(|p| {
                (
                    fs::read(p).unwrap(),
                    fs::metadata(p).unwrap().modified().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        action();
        for (i, p) in paths.iter().enumerate() {
            assert_eq!(before[i].0, fs::read(p).unwrap());
            assert_eq!(before[i].1, fs::metadata(p).unwrap().modified().unwrap());
        }
    }
    fn packed(values: &[usize], bits: usize) -> Vec<i64> {
        values
            .chunks(64 / bits)
            .map(|row| {
                row.iter()
                    .enumerate()
                    .fold(0u64, |word, (i, &v)| word | ((v as u64) << (i * bits)))
                    as i64
            })
            .collect()
    }
    #[test]
    fn modern_palette_defaults_compact_boxed_and_legacy_refusal() {
        let reg = registry();
        let log_default = reg.default_state("minecraft:oak_log").unwrap();
        for row in [
            pal("minecraft:oak_log", &[]),
            text("minecraft:oak_log"),
            comp([("", text("minecraft:oak_log"))]),
        ] {
            let (id, report) = palette_entry(&row).unwrap();
            assert_eq!(id, log_default);
            assert_eq!(report["properties"]["axis"], "y");
            assert_eq!(report["defaulted_properties"], 1);
        }
        let (id, report) = palette_entry(&pal("minecraft:oak_log", &[("axis", "x")])).unwrap();
        assert_eq!(id, 139);
        assert_eq!(report["explicit_properties"]["axis"], "x");
        assert_eq!(report["defaulted_properties"], 0);
        // Missing properties on a multi-property block are resolved using
        // the pinned registry default, then exact explicit values overlay it.
        let (id, report) =
            palette_entry(&pal("minecraft:oak_stairs", &[("facing", "east")])).unwrap();
        let resolved = reg.state_key(id).unwrap();
        assert!(resolved.properties.contains(&("facing", "east")));
        assert!(report["defaulted_properties"].as_u64().unwrap() > 0);
        for bad in [
            comp([("Name", text("minecraft:stone"))]),
            comp([("id", text("minecraft:stone")), ("Properties", comp([]))]),
            comp([
                ("", text("minecraft:stone")),
                ("id", text("minecraft:stone")),
            ]),
            comp([("", comp([("", text("minecraft:stone"))]))]),
            pal("minecraft:stone", &[("axis", "x")]),
            pal("minecraft:oak_log", &[("axis", "bad")]),
        ] {
            assert!(palette_entry(&bad).is_err());
        }
        // Mixed-list wrapper is a compound on disk and must not be accepted
        // as a duplicate state if alternate spellings resolve to the same ID.
        let bad = section(
            0,
            vec![
                pal("minecraft:oak_log", &[]),
                comp([("", text("minecraft:oak_log"))]),
            ],
            Some(Value::LongArray(LongArray::new(vec![0; 256]))),
        );
        assert!(inspect_section(&bad).is_err());
    }

    #[test]
    fn one_payload_singleton_all_cells_negative_slot_three_compressions_no_write() {
        let d = fixture();
        let raw = chunk(
            DATA_VERSION,
            -1,
            -1,
            vec![section(
                -4,
                vec![pal("minecraft:oak_log", &[("axis", "x")])],
                None,
            )],
        );
        let id = registry()
            .state_id("minecraft:oak_log", &[("axis", "x")])
            .unwrap();
        for ty in [1, 2, 3] {
            put_record(&d, ty, &encode(ty, &raw), None);
            assert_unchanged(&d, || {
                let got = run(&d).unwrap();
                assert_eq!(got["chunk_payloads_read"], 1);
                assert_eq!(got["location"]["slot"], 1023);
                assert_eq!(got["chunk"]["absolute_chunk"], json!([-1, -1]));
                assert_eq!(got["chunk"]["registry_blocks"], 1311);
                assert_eq!(got["chunk"]["registry_states"], 37840);
                let sec = &got["chunk"]["sections"][0];
                assert_eq!(sec["block_y_range"], json!([-64, -49]));
                assert_eq!(sec["cells_decoded"], CELLS);
                assert_eq!(sec["palette"][0]["properties"]["axis"], "x");
                assert_eq!(sec["palette"][0]["cells"], CELLS);
                assert_eq!(sec["palette"][0]["state_id"], id);
                assert_eq!(
                    sec["state_ids_u16_be_sha256"],
                    sha(&id.to_be_bytes().repeat(CELLS))
                );
                assert_eq!(got["world_written"], false);
            });
        }
    }
    #[test]
    fn nonspanning_multi_palette_exact_cell_digest_across_4_and_5_bit_boundaries() {
        for n in [2, 16, 17, 33] {
            let ids = (0..n as u16).collect::<Vec<_>>();
            let palette = ids
                .iter()
                .map(|&id| {
                    let s = registry().state_key(id).unwrap();
                    pal(s.block_key, &s.properties)
                })
                .collect::<Vec<_>>();
            let bits = ((usize::BITS - (n - 1usize).leading_zeros()) as usize).max(4);
            let expected = (0..CELLS).map(|i| (i * 7 + 3) % n).collect::<Vec<_>>();
            let words = packed(&expected, bits);
            if n == 17 {
                assert_eq!(words.len(), 342);
            }
            if n == 16 {
                assert!(words.iter().any(|w| *w < 0));
            }
            let raw = chunk(
                DATA_VERSION,
                0,
                -1,
                vec![section(
                    3,
                    palette,
                    Some(Value::LongArray(LongArray::new(words))),
                )],
            );
            let got = inspect_nbt(&raw, 0, -1).unwrap();
            let sec = &got["sections"][0];
            let bytes = expected
                .iter()
                .flat_map(|&i| ids[i].to_be_bytes())
                .collect::<Vec<_>>();
            assert_eq!(sec["state_ids_u16_be_sha256"], sha(&bytes));
            assert_eq!(sec["cells_decoded"], CELLS);
            for (i, row) in sec["palette"].as_array().unwrap().iter().enumerate() {
                assert_eq!(row["cells"], expected.iter().filter(|&&v| v == i).count());
            }
        }
    }
    #[test]
    fn malformed_payload_headers_compressed_streams_and_external_flags_reject_no_write() {
        let d = fixture();
        let raw = chunk(
            DATA_VERSION,
            -1,
            -1,
            vec![section(0, vec![pal("minecraft:stone", &[])], None)],
        );
        let gz = encode(1, &raw);
        let z = encode(2, &raw);
        let mut extra_gz = gz.clone();
        extra_gz.extend(&gz);
        let mut extra_z = z.clone();
        extra_z.extend([1, 2, 3]);
        let mut corrupt_z = z.clone();
        *corrupt_z.last_mut().unwrap() ^= 1;
        let cases = vec![
            (0x82, z.clone(), None),
            (4, z.clone(), None),
            (127, z.clone(), None),
            (2, z.clone(), Some(0)),
            (2, z.clone(), Some(1)),
            (2, z.clone(), Some(4093)),
            (1, gz[..gz.len() - 1].to_vec(), None),
            (2, z[..z.len() - 1].to_vec(), None),
            (1, extra_gz, None),
            (2, extra_z, None),
            (2, corrupt_z, None),
            (3, vec![0, 1, 2], None),
        ];
        for (ty, bytes, length) in cases {
            put_record(&d, ty, &bytes, length);
            assert_unchanged(&d, || {
                assert!(
                    run(&d).is_err(),
                    "accepted malformed ty={ty}, length={length:?}"
                )
            });
        }
        // Explicit external marker must be rejected for its actual reason.
        for size in [None, Some(1)] {
            put_record(&d, 0x82, &z, size);
            assert_unchanged(&d, || {
                assert!(
                    run(&d)
                        .unwrap_err()
                        .to_string()
                        .contains("external chunk flag")
                )
            });
        }
        // Test a valid selected payload but an overlapping allocation.
        put_record(&d, 2, &z, None);
        let mut file = fs::read(region(&d)).unwrap();
        file[0..4].copy_from_slice(&0x0301u32.to_be_bytes());
        fs::write(region(&d), file).unwrap();
        assert_unchanged(&d, || {
            assert!(run(&d).unwrap_err().to_string().contains("overlapping"))
        });
    }
    #[test]
    fn chunk_decompression_bomb_and_unknown_dimension_or_absent_slot_are_refused() {
        let d = fixture();
        let bomb = encode(2, &vec![0; MAX_CHUNK_NBT + 1]);
        put_record(&d, 2, &bomb, None);
        assert_unchanged(&d, || {
            assert!(run(&d).unwrap_err().to_string().contains("bounded NBT"))
        });
        let raw = chunk(
            DATA_VERSION,
            -1,
            -1,
            vec![section(0, vec![pal("minecraft:stone", &[])], None)],
        );
        put_record(&d, 3, &raw, None);
        let absent =
            inspect_authorized_chunk(d.path(), "minecraft:overworld", -17, -1).unwrap_err();
        assert!(absent.to_string().contains("slot is absent"));
        assert!(inspect_authorized_chunk(d.path(), "minecraft:../../player", -1, -1).is_err());
    }
    #[test]
    fn nbt_section_registry_and_packing_malformed_inputs_refuse() {
        let stone = pal("minecraft:stone", &[]);
        let granite = pal("minecraft:granite", &[]);
        let good = section(0, vec![stone.clone()], None);
        let valid = chunk(DATA_VERSION, 0, 0, vec![good.clone()]);
        assert!(inspect_nbt(&valid, 0, 0).is_ok());
        let mut trailing = valid.clone();
        trailing.push(0);
        let variants = vec![
            chunk(5135, 0, 0, vec![good.clone()]),
            chunk(DATA_VERSION, -1, 0, vec![good.clone()]),
            chunk(DATA_VERSION, 0, 0, vec![]),
            chunk(DATA_VERSION, 0, 0, vec![good.clone(), good.clone()]),
            chunk(DATA_VERSION, 0, 0, vec![section(0, vec![], None)]),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(0, vec![pal("custom:stone", &[])], None)],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(
                    0,
                    vec![comp([("Name", text("minecraft:oak_log"))])],
                    None,
                )],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(
                    0,
                    vec![pal("minecraft:oak_log", &[("axis", "bad")])],
                    None,
                )],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(
                    0,
                    vec![pal("minecraft:stone", &[("axis", "x")])],
                    None,
                )],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(
                    0,
                    vec![stone.clone(), stone.clone()],
                    Some(Value::LongArray(LongArray::new(vec![0; 256]))),
                )],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(
                    0,
                    vec![stone.clone()],
                    Some(Value::LongArray(LongArray::new(vec![]))),
                )],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(0, vec![stone.clone(), granite.clone()], None)],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(
                    0,
                    vec![stone.clone(), granite.clone()],
                    Some(Value::List(vec![])),
                )],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(
                    0,
                    vec![stone.clone(), granite.clone()],
                    Some(Value::LongArray(LongArray::new(vec![0; 255]))),
                )],
            ),
            chunk(
                DATA_VERSION,
                0,
                0,
                vec![section(
                    0,
                    vec![stone.clone(), granite.clone()],
                    Some(Value::LongArray(LongArray::new(vec![2; 256]))),
                )],
            ),
            trailing,
        ];
        for (i, raw) in variants.iter().enumerate() {
            assert!(
                inspect_nbt(raw, 0, 0).is_err(),
                "accepted malformed NBT {i}"
            );
        }
        let mut words = vec![0i64; CELLS.div_ceil(12)];
        words[0] = (1u64 << 63) as i64;
        assert!(
            indices(Some(&Value::LongArray(LongArray::new(words))), 17)
                .unwrap_err()
                .to_string()
                .contains("unused")
        );
        let mut words = vec![0i64; CELLS.div_ceil(12)];
        let last = words.len() - 1;
        words[last] = 1 << 25;
        assert!(
            indices(Some(&Value::LongArray(LongArray::new(words))), 17)
                .unwrap_err()
                .to_string()
                .contains("unused")
        );
    }
}
