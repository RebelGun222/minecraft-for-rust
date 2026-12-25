#!/usr/bin/env python3
"""Execute original pinned MIT number/count/bonus/weight fragments directly.
Usage: donor_reference.py /path/to/voxelcraft/src/loot_data
Strictly local, no donor runtime or assets, no Java RNG parity claim.
"""
import argparse,hashlib,json,re,subprocess,tempfile,shutil,sys
from pathlib import Path
HASHES={
 "number.rs":"5f58bbb9ea7bf4cda22b6f88389d29f336e25660fa11e5cf34ba069a6025fc0a",
 "mod.rs":"55842592d183a4aa07ccb074e0891d83c1c7add4aab6fcff0fd5dfadd52861fd",
 "function.rs":"7241b64b9b039787e932e02b5e3ff1b1f673c21d96dbfb089ae6ff6e0d2752e7",
 "table.rs":"cb8c74a802b1207f42f3697133a1c11ef7a560486f897ed851bd73ed5c0946db",
}
def exact(s,start,end):
    assert s.count(start)==1
    i=s.index(start)
    return s[i:s.index(end,i)]
def load(root):
    out={}
    for name,digest in HASHES.items():
        b=(root/name).read_bytes()
        if hashlib.sha256(b).hexdigest()!=digest:raise ValueError("unapproved donor source: "+name)
        out[name]=b.decode()
    return out

def run(root):
    raw=load(root)
    # Whitespace and numeric bodies untouched. Only a scoped input/output
    # shell resolves the four donor fragments. No old Ctx/default fallback.
    checked=exact(raw["mod.rs"],"    fn checked_next_int(", "\n\n    pub fn next_int")
    uniform=exact(raw["number.rs"],"            Int::Uniform(min, max) => {","\n            Int::Weighted")
    set_count=exact(raw["function.rs"],"            Kind::SetCount(count, add) => {","\n            Kind::SetItem")
    limit=exact(raw["number.rs"],"    pub fn apply(&self, ctx: &mut Ctx, value: i32) -> i32 {","\n}\n")
    limit_count=exact(raw["function.rs"],"            Kind::LimitCount(limit) =>", "\n            Kind::ApplyBonus")
    bonus=exact(raw["function.rs"],"                    Formula::OreDrops if level > 0 => {","\n                };")
    weights=exact(raw["table.rs"],"            let pick = if valid.len() == 1 {","\n            let (entry")
    # Terminal commas and variants are the original source.
    scaffold=r'''
#![allow(dead_code)]
#[derive(Debug)]struct Overflow;
struct Rng{ticket:u32, trace:Vec<u32>}
impl Rng{fn bounded(&mut self,n:u32)->u32{assert!(n>0);self.trace.push(n);assert!(self.ticket<n);self.ticket}}
struct Ctx{rng:Rng}
impl Ctx{CHECKED}
enum Int{Constant(i32),Uniform(Box<Int>,Box<Int>)}
impl Int{
 fn unsafe_get(&self,ctx:&mut Ctx)->Result<i32,Overflow>{Ok(match self{
 Int::Constant(n)=>*n,
 UNIFORM
 })}
 fn get(&self,ctx:&mut Ctx)->i32{self.unsafe_get(ctx).unwrap()}
}
struct IntLimit(Option<Int>,Option<Int>);
impl IntLimit{LIMIT}
enum Kind{SetCount(Int,bool),LimitCount(IntLimit)}
struct Stack{count:u8}
fn count(s:&mut Stack,kind:&Kind,ctx:&mut Ctx){match kind{
 SET_COUNT
 LIMIT_COUNT
}}
#[derive(Clone,Copy)]enum Formula{OreDrops,Uniform{multiplier:i32}}
fn apply_bonus(formula:&Formula,count:i32,level:i32,ctx:&mut Ctx)->i32{
 match formula { BONUS }
}
fn pick(raw:&[i32],ctx:&mut Ctx)->usize{
 let valid=raw.iter().map(|n|((),*n,())).collect::<Vec<_>>();
 let total:i32=raw.iter().sum();
 WEIGHTS
 pick
}
fn ctx(ticket:u32)->Ctx{Ctx{rng:Rng{ticket,trace:vec![]}}}
fn main(){
 let mut providers=0;
 for lo in 0..=16i32 {
  for hi in lo..=16 {
   for ticket in 0..=(hi-lo) as u32{
    let mut c=ctx(ticket);
    let p=Int::Uniform(Box::new(Int::Constant(lo)),Box::new(Int::Constant(hi)));
    assert_eq!(p.get(&mut c),lo+ticket as i32);
    if lo==hi{assert!(c.rng.trace.is_empty());}else{assert_eq!(c.rng.trace,vec![(hi-lo+1) as u32]);}
    let mut s=Stack{count:17};
    let mut c=ctx(ticket);
    count(&mut s,&Kind::SetCount(p,false),&mut c);
    assert_eq!(s.count,(lo+ticket as i32) as u8);
    if lo==hi{assert!(c.rng.trace.is_empty());}else{assert_eq!(c.rng.trace,vec![(hi-lo+1) as u32]);}
    providers+=1;
   }
  }
 }
 for n in [0,1,16,64,255]{
   let mut c=ctx(0);
   assert_eq!(apply_bonus(&Formula::OreDrops,n,0,&mut c),n);
   assert!(c.rng.trace.is_empty());
   assert_eq!(apply_bonus(&Formula::Uniform{multiplier:1},n,0,&mut c),n);
   assert_eq!(c.rng.trace,vec![1]);
 }
 let mut capped=0;
 for lo in 0..=4i32 {
  for hi in lo..=6{
   for n in 0..=9u8{
    let mut c=ctx(0);
    let mut s=Stack{count:n};
    count(&mut s,&Kind::LimitCount(IntLimit(Some(Int::Constant(lo)),Some(Int::Constant(hi)))),&mut c);
    assert_eq!(s.count,(n as i32).clamp(lo,hi) as u8);
    assert!(c.rng.trace.is_empty());
    capped+=1;
   }
  }
 }
 let mut weighted=0;
 for row in [vec![1],vec![100],vec![1,2],vec![3,1,9],vec![14,4,2,1]]{
  let expected=row.iter().enumerate().flat_map(|(i,w)|std::iter::repeat_n(i,*w as usize)).collect::<Vec<_>>();
  for (ticket,id) in expected.iter().enumerate(){
    let mut c=ctx(ticket as u32);
    assert_eq!(pick(&row,&mut c),*id);
    if row.len()==1{assert!(c.rng.trace.is_empty());}else{assert_eq!(c.rng.trace,vec![expected.len() as u32]);}
    weighted+=1;
  }
 }
 println!("original donor: {providers} exact inclusive provider/set_count cases; 5 ore-zero + 5 uniform-bonus-zero; {capped} exact count limits; {weighted} exact weighted tickets");
}
'''
    for key,body in (("CHECKED",checked),("UNIFORM",uniform),("SET_COUNT",set_count),("LIMIT_COUNT",limit_count),("LIMIT",limit),("BONUS",bonus),("WEIGHTS",weights)):
        scaffold=scaffold.replace(key,body)
    with tempfile.TemporaryDirectory(prefix="atomic-loot-v2-donor-") as work:
        base=Path(work);src=base/"reference.rs";exe=base/("reference.exe" if sys.platform=="win32" else "reference")
        src.write_text(scaffold)
        rustc=shutil.which("rustc") or str(Path.home()/".cargo/bin/rustc")
        subprocess.run([rustc,"--edition=2024","-O",str(src),"-o",str(exe)],check=True)
        subprocess.run([str(exe)],check=True)
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("source",type=Path);run(p.parse_args().source)
