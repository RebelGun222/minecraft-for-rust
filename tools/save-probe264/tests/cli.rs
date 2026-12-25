use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};
use std::{fs, io::Write, process::Command};

fn named(buf: &mut Vec<u8>, tag: u8, name: &[u8]) {
    buf.push(tag);
    buf.extend((name.len() as u16).to_be_bytes());
    buf.extend(name);
}

#[test]
fn actual_subprocess_reads_independently_encoded_nbt_and_headers_only() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let region = root.join("dimensions/minecraft/overworld/region");
    fs::create_dir_all(&region).unwrap();
    // Hand encode Java NBT, deliberately independent of fastnbt serializer.
    let mut raw = Vec::new();
    named(&mut raw, 10, b"");
    named(&mut raw, 10, b"Data");
    named(&mut raw, 3, b"DataVersion");
    raw.extend(5136i32.to_be_bytes());
    named(&mut raw, 10, b"Version");
    named(&mut raw, 8, b"Name");
    raw.extend(4u16.to_be_bytes());
    raw.extend(b"26.4");
    raw.push(0);
    named(&mut raw, 12, b"future_unknown");
    raw.extend(2i32.to_be_bytes());
    raw.extend((-7i64).to_be_bytes());
    raw.extend(42i64.to_be_bytes());
    raw.push(0);
    raw.push(0);
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&raw).unwrap();
    let level = gz.finish().unwrap();
    fs::write(root.join("level.dat"), &level).unwrap();
    // Region [-1,-1], local chunk [31,31] -> absolute [-1,-1].
    // Arbitrary payload sentinel: the CLI must not interpret it as valid chunk.
    let mut file = vec![0; 12288];
    file[4092..4096].copy_from_slice(&0x0201u32.to_be_bytes());
    file[8188..8192].copy_from_slice(&123456u32.to_be_bytes());
    file[8192..].fill(0xc7);
    let path = region.join("r.-1.-1.mca");
    fs::write(&path, &file).unwrap();
    let unknown = root.join("opaque.dat");
    fs::write(&unknown, b"uninspected").unwrap();
    let exe = env!("CARGO_BIN_EXE_atomic62-save-probe");
    let run = || {
        Command::new(exe)
            .arg("--authorized-copy")
            .arg(root)
            .output()
            .unwrap()
    };
    let a = run();
    let b = run();
    assert!(
        a.status.success(),
        "{:?}",
        String::from_utf8_lossy(&a.stderr)
    );
    assert_eq!(a.stdout, b.stdout);
    let j: Value = serde_json::from_slice(&a.stdout).unwrap();
    assert_eq!(j["level"]["data_version"], 5136);
    assert_eq!(j["level"]["other_data_tags_uninterpreted"], 1);
    assert_eq!(
        j["dimensions"][0]["regions"][0]["slots"][0]["absolute_chunk"],
        json!([-1, -1])
    );
    assert_eq!(j["chunk_payloads_read"], 0);
    assert_eq!(fs::read(root.join("level.dat")).unwrap(), level);
    assert_eq!(fs::read(path).unwrap(), file);
    assert_eq!(fs::read(unknown).unwrap(), b"uninspected");
    let coords = Command::new(exe)
        .args(["--locate", "-513", "512"])
        .output()
        .unwrap();
    assert!(coords.status.success());
    let j: Value = serde_json::from_slice(&coords.stdout).unwrap();
    assert_eq!(j["region"], json!([-2, 1]));
    assert_eq!(j["local_chunk"], json!([31, 0]));
    let refused = Command::new(exe).arg(root).output().unwrap();
    assert_eq!(refused.status.code(), Some(2));
    let refused = Command::new(exe)
        .args(["--authorized-copy", "."])
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(1));
}
