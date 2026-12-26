//! Version-pinned terrain backend. No game installation, JAR, media, or network at runtime.
#![allow(dead_code)]
pub mod block;
mod chunk;
mod worldgen;
mod world { pub use crate::chunk::*; }
pub use chunk::{CHUNK_SIZE, WORLD_HEIGHT};
pub use worldgen::SEA_LEVEL;
/// All 64 signed Java-style seed bits are retained. The donor's terrain noise itself uses a
/// 32-bit sub-seed; neither matching Java geometry nor Java seed parity is promised.
pub struct Generator(worldgen::Worldgen);
pub struct Tile(chunk::Chunk);
impl Generator {
    pub fn new(seed: i64) -> Self { Self(worldgen::Worldgen::new(seed as u64)) }
    pub fn height(&self, x:i32,z:i32)->i32 { self.0.height(x,z) }
    pub fn biome(&self, x:i32,z:i32)->&'static str { self.0.biome_name(x,z) }
    /// Explicit world bounds prevent hostile or corrupt saves from overflowing donor-coordinate math.
    /// Returning None (not AIR) distinguishes unsupported space from an intentionally empty cell.
    pub fn tile(&self, [x,y,z]:[i32;3])->Option<Tile> {
        if !(0..(WORLD_HEIGHT / CHUNK_SIZE as i32)).contains(&y) ||
            !(-32768..32768).contains(&x) || !(-32768..32768).contains(&z) { return None }
        Some(Tile(self.0.generate_chunk(glam::IVec3::new(x,y,z))))
    }
}
impl Tile {
    pub fn get(&self,[x,y,z]:[usize;3])->Option<(u16,u8)> {
        if x>=CHUNK_SIZE || y>=CHUNK_SIZE || z>=CHUNK_SIZE {return None}
        Some((self.0.get(x,y,z),self.0.state(x,y,z)))
    }
}
