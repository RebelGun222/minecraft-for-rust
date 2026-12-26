// Independent host program over the original pinned source-only modules.
#![allow(dead_code)]
#[path="src/block.rs"] mod block;
#[path="src/chunk.rs"] mod chunk;
#[path="src/worldgen.rs"] mod worldgen;
mod world { pub use crate::chunk::*; }
use std::io::{self, Write};
use glam::IVec3;
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(args.len(), 3);
    let seed: i64 = args[0].parse().unwrap();
    let x: i32 = args[1].parse().unwrap();
    let z: i32 = args[2].parse().unwrap();
    let g = worldgen::Worldgen::new(seed as u64);
    let cx = x*32+16;
    let cz = z*32+16;
    let h = g.height(cx,cz);
    let y = (h-1).div_euclid(32);
    assert!((1..chunk::WORLD_HEIGHT_CHUNKS).contains(&y), "no adjacent lower tile");
    let mut output = io::stdout().lock();
    writeln!(output,"{h}\t{}\t{y}",g.biome_name(cx,cz)).unwrap();
    for cy in [y,y-1] {
        let c = g.generate_chunk(IVec3::new(x,cy,z));
        assert_eq!(c.blocks.len(), chunk::CHUNK_VOLUME);
        assert_eq!(c.states.len(), chunk::CHUNK_VOLUME);
        // Original donor indices, x-fastest, then z, then y.
        for i in 0..chunk::CHUNK_VOLUME {
            output.write_all(&c.blocks[i].to_le_bytes()).unwrap();
            output.write_all(&[c.states[i]]).unwrap();
        }
    }
}
