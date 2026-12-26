//! Bounded first exploration window over the pinned MIT donor. The immutable field and gameplay
//! edits are separate: never serialize a synthetic starter or turn unrecognised blocks into air.
use super::{BlockAt, Cell, Failure, Material};
use atomic_voxelgen::{block as b, Generator, CHUNK_SIZE, WORLD_HEIGHT, SEA_LEVEL};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeSet,sync::{Arc,Mutex,OnceLock}};
pub(crate) const R:i32=64;
pub(crate) const V:u8=1;
pub(crate) const CREATIVE:&str="atomic-exploration-creative-v9";
pub(crate) const SURVIVAL:&str="atomic-exploration-survival-v17";
const N:usize=(R*2) as usize;
const MAX_EDITS:usize=16384;
const DIR:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
pub(crate) fn within([x,y,z]:Cell)->bool{
 (-R..R).contains(&x)&&(-R..R).contains(&z)&&(-SEA_LEVEL..WORLD_HEIGHT-SEA_LEVEL).contains(&y)
}
fn index([x,y,z]:Cell)->usize { ((y+SEA_LEVEL)as usize*N+(z+R)as usize)*N+(x+R)as usize }
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Descriptor{pub(crate) version:u8,pub(crate) seed:i64,pub(crate) removed:Vec<Cell>}
struct Base{ids:Vec<u16>,states:Vec<u8>,visible:Vec<Cell>}
impl Base{
 fn voxel(&self,c:Cell)->(u16,u8){if within(c){let i=index(c);(self.ids[i],self.states[i])}else{(0,0)}}
 fn new(seed:i64)->Self{
  let g=Generator::new(seed);let n=N*N*WORLD_HEIGHT as usize;
  let mut out=Self{ids:vec![0;n],states:vec![0;n],visible:vec![]};
  for cy in 0..WORLD_HEIGHT/32 {for cz in -R/32..R/32 {for cx in -R/32..R/32{
    let t=g.tile([cx,cy,cz]).expect("bounded window");
    for y in 0..CHUNK_SIZE{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
      let c=[cx*32+x as i32,cy*32+y as i32-SEA_LEVEL,cz*32+z as i32];
      let i=index(c);(out.ids[i],out.states[i])=t.get([x,y,z]).unwrap();
    }}}
  }}}
  for y in -SEA_LEVEL..WORLD_HEIGHT-SEA_LEVEL{for z in -R..R{for x in -R..R{
   let c=[x,y,z];let id=out.ids[index(c)];
   if id!=b::AIR && DIR.iter().any(|d|{
     let n=[x+d[0],y+d[1],z+d[2]];
     // Do not render cut faces on the four edges or underside of this finite window.
     within(n) && !b::occludes(id,out.ids[index(n)])
   }){out.visible.push(c);}
  }}}
  out
 }
}
pub(crate) struct Terrain{seed:i64,base:Arc<Base>,removed:BTreeSet<Cell>}
impl Terrain{
 pub(crate) fn load(d:Descriptor)->Result<Self,Failure>{
  if d.version!=V||d.removed.len()>MAX_EDITS||d.removed.iter().any(|&c|!within(c)){
   return Err("Unsupported terrain version or edit bounds".into())
  }
  let original=d.removed.len();let removed:BTreeSet<_>=d.removed.into_iter().collect();
  if removed.len()!=original{return Err("Duplicate terrain edit".into())}
  // save validation and immediate reopen may require the same immutable field several times.
  // Keep precisely one reusable field, not an unbounded cache keyed on arbitrary input seeds.
  static CACHE:OnceLock<Mutex<Option<(i64,Arc<Base>)>>>=OnceLock::new();
  let mut cache=CACHE.get_or_init(||Mutex::new(None)).lock().map_err(|_|"Terrain cache unavailable")?;
  let base=match cache.as_ref(){Some((s,b)) if *s==d.seed=>b.clone(),_=>{
     let base=Arc::new(Base::new(d.seed));*cache=Some((d.seed,base.clone()));base
  }};drop(cache);
  if removed.iter().any(|&c|base.voxel(c).0==b::AIR){return Err("Terrain edit removes a nonexistent block".into())}
  Ok(Self{seed:d.seed,base,removed})
 }
 pub(crate) fn new(seed:i64)->Result<Self,Failure>{Self::load(Descriptor{version:V,seed,removed:vec![]})}
 pub(crate) fn seed(&self)->i64{self.seed}
 pub(crate) fn doc(&self)->Descriptor{Descriptor{version:V,seed:self.seed,removed:self.removed.iter().copied().collect()}}
 pub(crate) fn voxel(&self,c:Cell)->Option<(u16,u8)>{let v=self.base.voxel(c);(v.0!=b::AIR&&!self.removed.contains(&c)).then_some(v)}
 pub(crate) fn remove(&mut self,c:Cell)->bool{self.removed.len()<MAX_EDITS && self.voxel(c).is_some() && self.removed.insert(c)}
 pub(crate) fn append_visible(&self,out:&mut Vec<Cell>){
   out.extend(self.base.visible.iter().filter(|c|!self.removed.contains(*c)).copied());
   for c in &self.removed {for d in DIR{let n=std::array::from_fn(|i|c[i]+d[i]);if self.voxel(n).is_some(){out.push(n)}}}
 }
}
pub(crate) fn mapped((id,s):(u16,u8))->BlockAt {
 // Resolve named data-table entries once, not once per AO sample or colliding cell.
 static CACHE:OnceLock<Vec<BlockAt>>=OnceLock::new();
 if s==0 && id<256 {CACHE.get_or_init(||(0..256).map(|v|mapped_uncached(v,0)).collect())[id as usize]}
 else {BlockAt::Native(id,s)}
}
fn mapped_uncached(id:u16,s:u8)->BlockAt{
 if s==0 {
 let mat=match id{b::STONE=>Some(Material::Stone),b::GRASS=>Some(Material::Grass),b::DIRT=>Some(Material::Dirt),
 b::WOOD=>Some(Material::Wood),b::COAL_ORE=>Some(Material::CoalOre),b::IRON_ORE=>Some(Material::IronOre),_=>None};
 if let Some(m)=mat{return BlockAt::Legacy(m)}
 let java=match id{b::GRANITE=>"minecraft:granite",b::DIORITE=>"minecraft:diorite",b::ANDESITE=>"minecraft:andesite",
 b::TUFF=>"minecraft:tuff",b::DEEPSLATE=>"minecraft:deepslate",b::CALCITE=>"minecraft:calcite",
 b::COPPER_ORE=>"minecraft:copper_ore",b::EMERALD_ORE=>"minecraft:emerald_ore",b::GOLD_ORE=>"minecraft:gold_ore",
 b::DIAMOND_ORE=>"minecraft:diamond_ore",b::LAPIS_ORE=>"minecraft:lapis_ore",
 b::DEEPSLATE_IRON_ORE=>"minecraft:deepslate_iron_ore",b::DEEPSLATE_COAL_ORE=>"minecraft:deepslate_coal_ore",
 b::DEEPSLATE_COPPER_ORE=>"minecraft:deepslate_copper_ore",b::DEEPSLATE_EMERALD_ORE=>"minecraft:deepslate_emerald_ore",
 b::DEEPSLATE_GOLD_ORE=>"minecraft:deepslate_gold_ore",b::DEEPSLATE_DIAMOND_ORE=>"minecraft:deepslate_diamond_ore",
 b::DEEPSLATE_LAPIS_ORE=>"minecraft:deepslate_lapis_ore",_=>""};
 if !java.is_empty(){if let Some(c)=crate::ordinary_shared264::cube(java).or_else(||crate::ordinary_ores264::cube(java)).or_else(||crate::ordinary_stochastic_ore264::cube(java)){return BlockAt::Shared(c)}}
 }
 BlockAt::Native(id,s)
}
#[cfg(test)]
mod tests{
 use super::*;use crate::World;
 #[test]fn ordinary_creative_seeded_field_and_removed_voxel_roundtrip(){
  let dir=tempfile::tempdir().unwrap();let path=dir.path().join("world.json");let mut w=World::for_exploration(42).unwrap();
  let find=|w:&World| w.cells().find(|&p|w.material(p)==Some(Material::Wood)).expect("real generated tree");
  let log=find(&w);assert!(w.set(log,false));assert!(!w.solid(log));
  w.save_creative(&path).unwrap();let bytes=std::fs::read(&path).unwrap();
  assert!(bytes.len()<2048);let loaded=World::open_creative(&path).unwrap();assert!(!loaded.solid(log));assert!(loaded.terrain.is_some());
  let other=World::for_exploration(43).unwrap(); assert!(other.save_creative(&path).is_err());assert_eq!(std::fs::read(&path).unwrap(),bytes);
 }
 #[test]fn default_legacy_is_never_reseeded(){
  let tmp=tempfile::tempdir().unwrap();let p=tmp.path().join("old.json"); World::starter().save_creative(&p).unwrap();
  let before=std::fs::read(&p).unwrap(); assert!(World::open_creative(&p).unwrap().terrain.is_none());
  assert!(World::for_exploration(42).unwrap().save_creative(&p).is_err());assert_eq!(before,std::fs::read(&p).unwrap());
 }
 #[test]fn native_window_actual_content_changes_with_seed_and_contains_air_wood_foliage_water(){
  let t=Terrain::new(42).unwrap();let z=Terrain::new(43).unwrap();
  assert!(t.base.ids!=z.base.ids,"two seeds produced an identical field");
  for id in [b::WOOD,b::LEAVES,b::WATER,b::DIRT,b::GRASS,b::STONE,b::COAL_ORE]{assert!(t.base.ids.contains(&id),"missing {id}")}
  let below=t.base.ids.chunks_exact(N*N).nth(30).unwrap();
  assert!(below.contains(&b::AIR));
  assert!(t.base.visible.iter().map(|c|c[1]).max().unwrap()>=9);
 }
}

#[cfg(test)]
mod gameplay{
 use super::*; use crate::{catalog::{Item,Station},survival::{Survival,Mining}};
 #[test]fn generated_tree_survival_mine_pick_up_craft_and_reopen(){
  let tmp=tempfile::tempdir().unwrap();let path=tmp.path().join("world.json");
  crate::survival_app::write_exploration_world(&path,-2026).unwrap();
  let (mut w,mut s)=Survival::open(&path).unwrap();
  let pos=w.cells().find(|&c|w.material(c)==Some(Material::Wood)).expect("natural trunk");
  let acted=s.mine(&mut w,Some(pos),true,0,1000);
  assert!(matches!(acted,Mining::Broken));
  assert_eq!(s.pickup(pos.map(|p|p as f32+0.5),100),1);
  let i=crate::catalog::catalog().recipes.iter().position(|r|r.output==Item::Planks).expect("registered planks");
  s.craft(i,Station::Hands).unwrap();assert_eq!(s.count(Item::Planks),4);
  s.save(&w,&path).unwrap();let bytes=std::fs::read(&path).unwrap();let j:serde_json::Value=serde_json::from_slice(&bytes).unwrap();
  assert_eq!(j["version"],17);assert_eq!(j["world"]["version"],14);assert_eq!(j["world"]["terrain"]["seed"],-2026);
  let (w2,s2)=Survival::open(&path).unwrap();assert!(!w2.solid(pos));assert_eq!(s2.count(Item::Planks),4);
 }
}

/// Observational frames only. No inputs, injected inventory or edits. Hard cap per world session.
pub(crate) struct FrameProbe{seed:Option<i64>,start:Option<[f32;3]>,walked:bool}
impl FrameProbe{
 pub(crate) fn new(w:&crate::World)->Self{
  Self{seed:if std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1"){w.terrain.as_ref().map(Terrain::seed)}else{None},start:None,walked:false}
 }
 pub(crate) fn observe(&mut self,pos:[f32;3]){
  let Some(seed)=self.seed else{return};if let Some(s)=self.start{
   if !self.walked && (pos[0]-s[0]).hypot(pos[2]-s[2])>=0.25 {
    self.walked=true;eprintln!("Atomic seeded walk: {seed} {:.4} {:.4} {:.4}",pos[0],pos[1],pos[2])
   }
  }else{self.start=Some(pos);eprintln!("Atomic seeded first frame: {seed} {:.4} {:.4} {:.4}",pos[0],pos[1],pos[2]);}
 }
}
