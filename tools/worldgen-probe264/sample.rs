#![allow(dead_code)]
#[path="src/block.rs"] mod block;
#[path="src/chunk.rs"] mod chunk;
#[path="src/worldgen.rs"] mod worldgen;
mod world { pub use crate::chunk::*; }
use glam::IVec3;
use std::collections::BTreeMap;
fn main(){
 let seed:u64=std::env::args().nth(1).expect("seed").parse().unwrap();
 let generator=worldgen::Worldgen::new(seed);
 // Fixed coordinate sample before seeing results. Surface and underground adjacent cubes.
 let mut all=BTreeMap::new();
 let mut supported=0usize; let mut total=0usize;
 for (x,y,z) in [(0,2,0),(0,3,0),(-1,3,0)] {
  let c=generator.generate_chunk(IVec3::new(x,y,z));
  let mut counts=BTreeMap::new();
  println!("chunk {x} {y} {z} biome {}",generator.biome_name(x*32,z*32));
  use std::io::Write;
  let path=format!("sample-{seed}-{x}-{y}-{z}.bin");
  let mut output=std::fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
  for i in 0..chunk::CHUNK_VOLUME {
   let b=c.blocks[i]; let s=c.states[i];
   output.write_all(&b.to_le_bytes()).unwrap(); output.write_all(&[s]).unwrap();
   *counts.entry((b,s)).or_insert(0usize)+=1;
   *all.entry((b,s)).or_insert(0usize)+=1;
   // Only source identities with exact current basic host mapping (not a gameplay proof).
   // Generic donor Wood excluded until oak species identity verified.
   if s==0 && matches!(b,block::AIR|block::STONE|block::DIRT|block::GRASS|block::COAL_ORE|block::IRON_ORE) {supported+=1;}
   total+=1;
  }
  println!("{counts:?}");
 }
 for ((id,state),n) in all { println!("{id} {state} {} {n}",block::display_name(id)); }
 println!("total={total} candidate_supported={supported} unsupported={}",total-supported);
}
