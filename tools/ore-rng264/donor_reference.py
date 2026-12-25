#!/usr/bin/env python3
"""Independent pinned MIT Xoroshiro128++/bounded fragment witness.
No Java named-sequence, hashing or cryptography is copied or executed.
"""
import argparse,hashlib,json,pathlib,subprocess,tempfile,shutil,sys
SHA="4639544256562d0b1069cf7d6ae95ba253ffe52f8bf274228b5b79159cea8e0b"
def extract(s,start,end):
    i=s.index(start);return s[i:s.index(end,i)]
def run(path):
    raw=path.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SHA:raise ValueError("unapproved MIT donor source")
    s=raw.decode()
    head=extract(s,"#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub struct Xoroshiro", "\nimpl Xoroshiro")
    stepping=extract(s,"    pub fn next_long(&mut self)", "\n    pub fn next_float")
    bounded=extract(s,"impl Random for Xoroshiro {\n    fn bounded", "\n    fn boolean").split("\n",1)[1]
    code=r'''
#![allow(dead_code)]
HEAD
impl Xoroshiro{
 STEPPING
 BOUNDED
}
fn main(){
 let seed=42u64^0x61746f6d69632d6f;
 let mut r=Xoroshiro{lo:mix(seed),hi:mix(seed.wrapping_add(0x9e3779b97f4a7c15))};
 println!("{:016x} {:016x}",r.lo,r.hi);
 for n in [4,6,4,6,4,6,1,3,7,17,255,2147483647,4,6,4,6]{
  let draw=r.bounded(n);
  println!("{n} {draw} {:016x} {:016x}",r.lo,r.hi);
 }
}
'''.replace("HEAD",head).replace("STEPPING",stepping).replace("BOUNDED",bounded)
    with tempfile.TemporaryDirectory(prefix="atomic-ore-rng-reference-") as work:
        base=pathlib.Path(work);src=base/"reference.rs";exe=base/("reference.exe" if sys.platform=="win32" else "reference")
        src.write_text(code)
        rustc=shutil.which("rustc") or str(pathlib.Path.home()/".cargo/bin/rustc")
        subprocess.run([rustc,"--edition=2024","-O",str(src),"-o",str(exe)],check=True)
        return subprocess.check_output([str(exe)]).decode().replace("\r\n","\n")
if __name__=="__main__":
    a=argparse.ArgumentParser(description=__doc__);a.add_argument("source",type=pathlib.Path);a.add_argument("--check",type=pathlib.Path);args=a.parse_args()
    facts=run(args.source)
    if args.check and args.check.read_text()!=facts:raise ValueError("different donor stream trace")
    print(facts,end="")
