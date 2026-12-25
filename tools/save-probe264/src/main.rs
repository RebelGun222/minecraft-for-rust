//! No file-write commands, output is JSON on stdout only.
#![forbid(unsafe_code)]
use atomic62_save_probe::{inspect_authorized_chunk, inspect_authorized_copy, locate};
use std::path::Path;
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [flag, path] if flag == "--authorized-copy" => inspect_authorized_copy(Path::new(path)),
        [flag, path, dimension, x, z] if flag == "--authorized-chunk" => {
            match (
                dimension.to_str(),
                x.to_str().and_then(|s| s.parse::<i32>().ok()),
                z.to_str().and_then(|s| s.parse::<i32>().ok()),
            ) {
                (Some(d), Some(x), Some(z)) => inspect_authorized_chunk(Path::new(path), d, x, z),
                _ => Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "dimension must be a vanilla namespaced key; block coordinates must be signed i32",
                )),
            }
        }
        [flag, x, z] if flag == "--locate" => {
            match (
                x.to_str().and_then(|s| s.parse::<i32>().ok()),
                z.to_str().and_then(|s| s.parse::<i32>().ok()),
            ) {
                (Some(x), Some(z)) => Ok(locate(x, z)),
                _ => Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "coordinates must be signed i32",
                )),
            }
        }
        _ => {
            eprintln!(
                "Usage: atomic62-save-probe --authorized-copy ABSOLUTE_DISPOSABLE_COPY_DIR\n       atomic62-save-probe --locate BLOCK_X BLOCK_Z\n       atomic62-save-probe --authorized-chunk ABSOLUTE_DISPOSABLE_COPY_DIR VANILLA_DIMENSION BLOCK_X BLOCK_Z\nNever run on a live or real player world."
            );
            std::process::exit(2)
        }
    };
    match result {
        Ok(report) => println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("JSON root")
        ),
        Err(e) => {
            eprintln!("Inspection refused: {e}");
            std::process::exit(1);
        }
    }
}
