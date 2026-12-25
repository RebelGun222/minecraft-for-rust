#!/usr/bin/env python3
"""Run exact source parser and grid matcher slices from pinned MIT donor, no donor build."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE=Path(__file__).resolve().parent
PIN='af4618ba05e64ba59d168053767733027af32488'
MC='7161196877ca83314bf2ebf209f4def73fe0456f'
FILES={
 'src/datapack/recipes.rs':'093cd14c4cc5fc482e6dc713adde44eed4eb8abf74d217c10b789b0fd5e72664',
 'src/datapack/tests.rs':'6ef30370b1e7fdba1c3402d2bbb0ef1ed4a4b9fa6350df2ba8f825263f64b255',
 'tests/java_recipes.rs':'fd576041a2a5b0f43340facffaff12f1a2d195e898b57d045e7fd6804769e16b',
 'tests/java_recipes/compare.rs':'76239ca5df647c8c0d7644a60b78229003051f41fe7e72382c9ca4c9dab517cc',
 'LICENSE-MIT':'d98619a42d0b01af82152ba57898b39056f16563c06e2347748510cd072c0061',
}
IDS=['mace','spyglass','creaking_heart','waxed_chiseled_copper','waxed_exposed_chiseled_copper','waxed_weathered_chiseled_copper','waxed_oxidized_chiseled_copper']
def require(ok,msg):
 if not ok: raise ValueError(msg)
def git(path,*args):
 return subprocess.check_output(['git','-C',str(path),*args],env={**os.environ,'GIT_NO_LAZY_FETCH':'1','GIT_TERMINAL_PROMPT':'0','GIT_NO_REPLACE_OBJECTS':'1','GIT_OPTIONAL_LOCKS':'0'})
def build(donor,mcmeta):
 require(git(donor,'rev-parse','HEAD').decode().strip()==PIN,'wrong donor revision')
 require(git(mcmeta,'rev-parse','HEAD').decode().strip()==MC,'wrong factual source revision')
 files={}
 for path,sha in FILES.items():
  raw=git(donor,'cat-file','blob',PIN+':'+path)
  require(hashlib.sha256(raw).hexdigest()==sha,'source digest mismatch: '+path)
  files[path]=raw
 require(files['LICENSE-MIT']==(HERE/'LICENSE-VOXELCRAFT-MIT').read_bytes(),'license mismatch')
 src=files['src/datapack/recipes.rs'].decode()
 parse=src[src.index('            let cell = |x: usize'):src.index('\n        }\n        "crafting_shapeless"')]
 trim=src[src.index('fn trimmed(grid:'):src.index('\n/// The potion a stack carries')]
 match=src[src.index('            Shape::Shaped(w, h, pattern) => {',src.index('pub fn matches_grid')):src.index('\n            Shape::Shapeless(needed)',src.index('pub fn matches_grid'))]
 code='''use std::collections::BTreeMap;
type Item = u16;
#[derive(Copy,Clone)] struct Stack { item:Item }
struct Grid { size:usize, cells: Vec<Option<Stack>> }
enum Shape { Shaped(usize,usize,Vec<Option<Vec<Item>>>) }
fn shrink(rows:&[&str], symbols:BTreeMap<char,Vec<Item>>) -> Result<Shape,String> { let width=rows[0].chars().count(); Ok({
'''+parse+'\n})}\n'+trim+'\nfn matches(shape:&Shape, grid:&Grid)->bool { match shape {\n'+match+'\n}}\nfn main(){ let mut count=0;\n'
 for rid in IDS:
  d=json.loads(git(mcmeta,'cat-file','blob',MC+':data/minecraft/recipe/'+rid+'.json'))
  require(d['type']=='minecraft:crafting_shaped' and all(isinstance(v,str) for v in d['key'].values()),'unexpected factual recipe')
  keys={k:i+1 for i,k in enumerate(d['key'])}
  init=''.join(f"symbols.insert('{k}',vec![{v}]);" for k,v in keys.items())
  code+='''{ let mut symbols=BTreeMap::new();'''+init+f' let r=shrink(&{json.dumps(d["pattern"])},symbols).unwrap(); let Shape::Shaped(w,h,p)=&r; assert_eq!((*w,*h),(1,{len(d["pattern"])}));' + ''' for n in [2,3] { if n<*h {continue;} for y in 0..=n-h {for x in 0..=n-w {let mut g=Grid{size:n,cells:vec![None;n*n]};for j in 0..*h {for i in 0..*w {g.cells[(y+j)*n+x+i]=p[j*w+i].as_ref().map(|q|Stack{item:q[0]});}} assert!(matches(&r,&g));count+=1;let old=g.cells[y*n+x];g.cells[y*n+x]=None;assert!(!matches(&r,&g));g.cells[y*n+x]=old;g.cells[y*n+x]=Some(Stack{item:999});assert!(!matches(&r,&g));}}}}\n'''
 code+='''assert_eq!(count,46);
 // Reproduce the upstream asymmetric padded regression with semantic stand-ins.
 let r=shrink(&["   "," D ","#  "],[('D',vec![1]),('#',vec![2,3])].into()).unwrap();
 let Shape::Shaped(w,h,_)=r;assert_eq!((w,h),(2,2));
 let grid=|a:usize,b:usize,item:Item| {let mut g=Grid{size:3,cells:vec![None;9]};g.cells[a]=Some(Stack{item:1});g.cells[b]=Some(Stack{item});g};
 assert!(matches(&r,&grid(4,6,2)));assert!(matches(&r,&grid(1,5,3)));assert!(!matches(&r,&grid(4,8,1)));
 println!("46 positive placements, 92 wrong/missing variants; asymmetric offset + mirror and wrong-case check passed");}\n'''
 return code
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--donor',required=True,type=Path);p.add_argument('--mcmeta',required=True,type=Path);p.add_argument('--rustc',default='rustc');a=p.parse_args()
 with tempfile.TemporaryDirectory(prefix='atomic-shaped-source-') as td:
  root=Path(td);src=root/'slice.rs';src.write_text(build(a.donor,a.mcmeta));exe=root/('slice.exe' if os.name=='nt' else 'slice')
  subprocess.run([a.rustc,'--edition','2024',str(src),'-o',str(exe)],check=True)
  subprocess.run([str(exe)],check=True)
