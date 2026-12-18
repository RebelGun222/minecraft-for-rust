//! Production adapter for the tested subset of MIT Horizon's worldgen wrapper.
#![allow(dead_code)]
use super::{Legacy48 as LegacyRandom,PositionalRandom as XoroshiroPosition,WorldRandom as XoroshiroRandom};
#[path="../vendor/horizon-worldgen-random/worldgen.rs"]
pub(crate) mod worldgen;
#[cfg(test)]
use worldgen::{WorldgenRandom,WorldgenSource,slime_chunk_random};

#[derive(Clone,Copy)]
pub(crate) struct BlockPos(pub i32,pub i32,pub i32);

#[derive(Clone,Copy,Debug)] pub(crate) struct InvalidBound;
impl std::fmt::Display for InvalidBound{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str("random bound must be positive")}
}
impl std::error::Error for InvalidBound {}
pub(crate) trait PositionalRandom:Sized {
 type Source:RandomSource;
 fn at(&self,p:BlockPos)->Self::Source;
}
pub(crate) trait RandomSource:Sized {
 type Positional:PositionalRandom<Source=Self>;
 fn set_seed(&mut self,seed:i64);
 fn next_int(&mut self)->i32;
 fn next_int_bound(&mut self,bound:i32)->Result<i32,InvalidBound>;
 fn next_long(&mut self)->i64;
 fn next_boolean(&mut self)->bool;
 fn next_float(&mut self)->f32;
 fn next_double(&mut self)->f64;
 fn fork(&mut self)->Self;
 fn fork_positional(&mut self)->Self::Positional;
}
pub(crate) struct LegacyPosition(i64);
impl PositionalRandom for LegacyPosition {
 type Source=LegacyRandom;
 fn at(&self,p:BlockPos)->Self::Source{LegacyRandom::new(self.0^crate::minecraft::position_random::seed_for_block([p.0,p.1,p.2]))}
}
impl RandomSource for LegacyRandom {
 type Positional=LegacyPosition;
 fn set_seed(&mut self,seed:i64){*self=Self::new(seed);}
 fn next_int(&mut self)->i32{self.next(32) as i32}
 fn next_int_bound(&mut self,bound:i32)->Result<i32,InvalidBound>{ if bound<=0 {Err(InvalidBound)}else{Ok(self.bounded(bound as u32) as i32)}}
 fn next_long(&mut self)->i64{(i64::from(self.next_int())<<32).wrapping_add(i64::from(self.next_int()))}
 fn next_boolean(&mut self)->bool{self.next(1)!=0}
 fn next_float(&mut self)->f32{self.next(24) as f32 * (1.0/16777216.0)}
 fn next_double(&mut self)->f64{self.unit_double()}
 fn fork(&mut self)->Self{Self::new(self.next_long())}
 fn fork_positional(&mut self)->Self::Positional{LegacyPosition(self.next_long())}
}
impl PositionalRandom for XoroshiroPosition {
 type Source=XoroshiroRandom;
 fn at(&self,p:BlockPos)->Self::Source{self.at([p.0,p.1,p.2])}
}
impl RandomSource for XoroshiroRandom {
 type Positional=XoroshiroPosition;
 fn set_seed(&mut self,seed:i64){*self=Self::new(seed);}
 fn next_int(&mut self)->i32{self.word() as i32}
 fn next_int_bound(&mut self,bound:i32)->Result<i32,InvalidBound>{ if bound<=0 {Err(InvalidBound)}else{Ok(self.bounded(bound as u32) as i32)}}
 fn next_long(&mut self)->i64{self.word() as i64}
 fn next_boolean(&mut self)->bool{(self.word()&1)!=0}
 fn next_float(&mut self)->f32{(self.word()>>40) as f32 * (1.0/16777216.0)}
 fn next_double(&mut self)->f64{(self.word()>>11) as f64 * (1.0/9007199254740992.0)}
 fn fork(&mut self)->Self{Self::from_words(self.word(),self.word())}
 fn fork_positional(&mut self)->Self::Positional{self.positional()}
}

#[cfg(test)]
trait Counts { fn counts(&self)->Vec<i32>; }
#[cfg(test)]
impl Counts for LegacyRandom {fn counts(&self)->Vec<i32>{vec![]}}
#[cfg(test)]
impl Counts for XoroshiroRandom {fn counts(&self)->Vec<i32>{vec![]}}
#[cfg(test)]
impl<R:WorldgenSource+Counts> Counts for WorldgenRandom<R> {
    fn counts(&self)->Vec<i32>{
        let mut counts=self.source().counts();counts.push(self.count());counts
    }
}
#[cfg(test)]
fn mixed(r:&mut impl RandomSource)->String{
 format!("{}/{}/{}/{}/{}/{:x}/{:x}",r.next_int_bound(10).unwrap(),r.next_int_bound(256).unwrap(),r.next_int_bound(1073741825).unwrap(),r.next_long(),u8::from(r.next_boolean()),r.next_float().to_bits(),r.next_double().to_bits())
}
#[cfg(test)]
fn check<R:WorldgenSource+Counts>(r:&mut WorldgenRandom<R>,f:&[&str],depth:usize){
 let assert_counters=|r:&WorldgenRandom<R>,field:&str| {
  let s:Vec<_>=field.split('/').map(|x|x.parse::<i32>().unwrap()).collect();
  assert_eq!(s.len(),depth);
  assert_eq!(r.counts(),s);
 };
 let num=|idx:usize|f[idx].parse::<i32>().unwrap();
 let long=|idx:usize|f[idx].parse::<i64>().unwrap();
 match f[0] {
  "MC_WORLDGEN_WRAP" => {
   for _ in 0..num(10){r.next_int();}
   assert_counters(r,f[12]);
   let v=match f[3]{
    "base"=>0,
    "reseed"=>{r.set_seed(long(5));0},
    "decoration"=>r.set_decoration_seed(long(5),num(6),num(7)),
    "feature"=>{r.set_feature_seed(long(5),num(8),num(9));0},
    "large"=>{r.set_large_feature_seed(long(5),num(6),num(7));0},
    "salted"=>{r.set_large_feature_with_salt(long(5),num(6),num(7),num(9));0},
    _=>panic!()
   };
   assert_eq!(v,long(11));
   assert_counters(r,f[13]);
   for (width,expected) in [1,5,17,26,27,31,32].into_iter().zip(f[14].split('/')){
    assert_eq!(r.next_bits(width),expected.parse::<i32>().unwrap());
   }
   assert_eq!(mixed(r),f[15]);
   assert_counters(r,f[16]);
  }
  "MC_WORLDGEN_FORK" => {
   for _ in 0..3{r.next_int();}
   assert_counters(r,f[6]);
   let mut child=r.fork();let pos=r.fork_positional();
   assert_counters(r,f[7]);
   assert_eq!(mixed(&mut child),f[8]);assert_eq!(mixed(&mut pos.at(BlockPos(num(4),-64,num(5)))),f[9]);
   assert_eq!(mixed(r),f[10]);assert_counters(r,f[11]);
  }
  _=>panic!()
 }
}
#[cfg(test)]
fn check_depth<R:WorldgenSource+Counts>(r:R,f:&[&str]){
 let d=f[2];
 match d {
  "1"=>check(&mut WorldgenRandom::new(r),f,1),
  "2"=>check(&mut WorldgenRandom::new(WorldgenRandom::new(r)),f,2),
  "3"=>check(&mut WorldgenRandom::new(WorldgenRandom::new(WorldgenRandom::new(r))),f,3),
  _=>panic!()
 }
}
#[test]
#[ignore="uses the pinned Java world-generation random oracle"]
fn ready_mit_worldgen_random_matches_original(){
 let path=std::env::var_os("MC_WORLDGEN_WRAPPER_ORACLE").unwrap();
 let mut cases=[0;3];
 for line in std::fs::read_to_string(path).unwrap().lines(){
  let f=line.split_ascii_whitespace().collect::<Vec<_>>();
  let x=|i:usize|f[i].parse::<i32>().unwrap();
  let s=|i:usize|f[i].parse::<i64>().unwrap();
  if f[0]=="MC_WORLDGEN_SLIME" {
   assert_eq!(mixed(&mut slime_chunk_random(x(3),x(4),s(1),s(2))),f[5]);cases[2]+=1;continue;
  }
  let seed=if f[0]=="MC_WORLDGEN_WRAP"{cases[0]+=1;s(4)}else{cases[1]+=1;s(3)};
  match f[1] {
   "legacy"=>check_depth(LegacyRandom::new(seed),&f),
   "xoroshiro"=>check_depth(XoroshiroRandom::new(seed),&f),
   _=>panic!()
  }
 }
 assert_eq!(cases,[5184,432,288]);println!("All {} official checks passed: {:?}",cases.iter().sum::<i32>(),cases);
}
