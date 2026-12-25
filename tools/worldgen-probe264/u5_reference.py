#!/usr/bin/env python3
"""Compare the production U5 mask against the original pinned MIT donor pass.

No game asset, world, player profile or repository write; temporary compilation.
Pass an already present local source checkout at the exact pinned revision.
"""
import argparse
import collections
import hashlib
import json
import os
import pathlib
import subprocess
import shutil
import tempfile
from run import prepare, require, PIN, FILES, ROOT, disable, checksum

GOLDEN = {
    42: ([30893,828,667,380], "db445d019b6b20d30aef356da0367cd0928fd56a367ad6001add7e2bd03e8a13"),
    43: ([29756,502,787,1723], "97b80aeea41a40cfc709a3feed279f80e83ce911ead7af9e135247ab7f212ad5"),
}
HOST = r'''
#![allow(dead_code)]
#[path="src/block.rs"] mod block;
#[path="src/chunk.rs"] mod chunk;
#[path="src/worldgen.rs"] mod worldgen;
mod world { pub use crate::chunk::*; }
fn main(){
 let seed:u64=std::env::args().nth(1).unwrap().parse().unwrap();
 let c=worldgen::Worldgen::new(seed).first_u5_only();
 let mut out=Vec::new();
 for z in 0..32 {for y in 0..32 {for x in 0..32 {
  let n=match c.get(x,y,z) {block::STONE=>0,block::GRANITE=>1,block::DIORITE=>2,block::ANDESITE=>3,_=>panic!("unsupported mask cell")};
  assert_eq!(c.state(x,y,z),0);
  out.push(n);
 }}}
 use std::io::Write;
 std::io::stdout().write_all(&out).unwrap();
}
'''
def prepare_raw(source, project):
    (project/"src").mkdir()
    for path,digest in FILES.items():
        name=pathlib.Path(path).name
        raw=(source/name).read_bytes()
        require(checksum(raw)==digest,"source checksum differs: "+name)
        if name=="LICENSE":
            require(raw==(ROOT/"LICENSE-DONOR-MIT").read_bytes(),"license mismatch")
            continue
        code=raw.decode("utf-8")
        if name=="worldgen.rs": code=disable(code,"passive_pool")
        if name=="block.rs":
            for fn in ("leaf_drop","bonus_drops","drops"): code=disable(code,fn)
            require(code.count("const APPLE_ITEM:")==1,"apple const mismatch")
            code=code.replace("const APPLE_ITEM:","#[cfg(any())]\nconst APPLE_ITEM:")
        (project/"src"/name).write_text(code,encoding="utf-8")
    for filename in ("Cargo.toml","Cargo.lock"): shutil.copyfile(ROOT/filename,project/filename)

def run(source, cargo, raw=False):
    with tempfile.TemporaryDirectory(prefix="atomic-u5-reference-") as temp:
        p=pathlib.Path(temp)
        (prepare_raw if raw else prepare)(source,p)  # checks pinned exact original file hashes and license
        w=p/"src/worldgen.rs"
        s=w.read_text(encoding="utf-8")
        a=s.index("        self.stamp_blobs(chunk, origin, 0x57A1E_B10B")
        b=s.index("        // Dirt + gravel pockets",a)
        # Exact upstream first invocation and called upstream methods are intact.
        # Only inject a public wrapper with an explicit pure stone host.
        wrapper="\n    pub fn first_u5_only(&self)->Chunk {\n        let origin=IVec3::new(0,64,0);\n        let mut host=Chunk::filled(block::STONE);\n        let chunk=&mut host;\n"+s[a:b]+"        host\n    }\n"
        w.write_text(s.replace("impl Worldgen {","impl Worldgen {"+wrapper,1),encoding="utf-8")
        (p/"sample.rs").write_text(HOST,encoding="utf-8")
        # Existing standalone package uses sample.rs as bin target.
        env=dict(os.environ,CARGO_NET_OFFLINE="true",CARGO_TARGET_DIR=str(p/"target"))
        subprocess.run([cargo,"build","--offline","--locked","--release"],cwd=p,env=env,check=True)
        exe=p/"target/release"/("atomic-native-terrain-sample.exe" if os.name=="nt" else "atomic-native-terrain-sample")
        out={}
        for seed in (42,43):
            raw=subprocess.check_output([str(exe),str(seed)])
            hist=collections.Counter(raw)
            counts=[hist[i] for i in range(4)]
            digest=hashlib.sha256(raw).hexdigest()
            require(len(raw)==32768 and set(hist)=={0,1,2,3} and (counts,digest)==GOLDEN[seed],"donor source digest disagreement")
            out[seed]={"counts":counts,"sha256":digest}
        print(json.dumps({"pin":PIN,"pure_host_only":True,"seeds":out},sort_keys=True))
if __name__=="__main__":
    a=argparse.ArgumentParser(description=__doc__)
    g=a.add_mutually_exclusive_group(required=True)
    g.add_argument("--source",type=pathlib.Path)
    g.add_argument("--source-files",type=pathlib.Path,help="four pinned exact raw source files; checked by SHA-256")
    a.add_argument("--cargo",default="cargo")
    args=a.parse_args()
    run((args.source or args.source_files).resolve(),args.cargo,bool(args.source_files))
