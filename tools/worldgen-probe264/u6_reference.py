#!/usr/bin/env python3
"""Read-only pinned donor reference: exact selected U5/U6 passes, two preset layers.
Full original U6 also executed for potential omitted-rule diagnostics, never imported.
"""
import argparse, collections, hashlib, json, os, pathlib, re, subprocess, tempfile
from run import prepare, require, PIN
from u5_reference import prepare_raw

NAMES=("coal","iron","copper","gold","redstone","lapis","diamond","emerald","high_iron","copper_vein","iron_vein")
SELECT=(0,1,3,6,7)
# Mapping chosen by canonical registered name, never infer an unknown block.
CODES={1:0,72:1,74:2,76:3,70:4,9:5,10:6,20:7,21:8,50:9,51:10,52:11,54:12,58:13,56:14}
ORES=(9,10,20,21,50,51,52,54,58,56)
HOST=r'''
#![allow(dead_code)]
#[path="src/block.rs"] mod block;
#[path="src/chunk.rs"] mod chunk;
#[path="src/worldgen.rs"] mod worldgen;
mod world { pub use crate::chunk::*; }
fn main(){
 let mut a=std::env::args().skip(1);
 let seed:u64=a.next().unwrap().parse().unwrap();
 let y:i32=a.next().unwrap().parse().unwrap();
 let width:usize=a.next().unwrap().parse().unwrap();
 let mode=a.next().unwrap();
 let c=worldgen::Worldgen::new(seed).u6_ref(y,&mode);
 let mut out=Vec::new();
 for z in 0..width { for y in 0..32 { for x in 0..width {
  out.extend_from_slice(&c.get(x,y,z).to_le_bytes());
  out.push(c.state(x,y,z));
 }}}
 use std::io::Write;
 std::io::stdout().write_all(&out).unwrap();
}
'''
def execute(source, cargo, raw=False):
    with tempfile.TemporaryDirectory(prefix="atomic-u6-reference-") as temp:
        p=pathlib.Path(temp)
        (prepare_raw if raw else prepare)(source,p)
        w=p/"src/worldgen.rs"
        s=w.read_text(encoding="utf-8")
        a=s.index("        self.stamp_blobs(chunk, origin, 0x57A1E_B10B")
        b=s.index("        // Dirt + gravel pockets",a)
        b2=s.index("        // Clay — sparse",b)
        b3=s.index("\n    }",b2)
        u5_omitted={"dirt_gravel":s[b:b2],"clay":s[b2:b3]}
        st=s.index("    fn place_ores(")
        end=s.index("    // ── U5:",st)
        calls=re.findall(r"        self\.(?:place_ore|for_cells)\(.*?\n        \}\);",s[st:end],re.S)
        require(len(calls)==len(NAMES),"unexpected source U6 call roster")
        wrapper="\n    pub fn u6_ref(&self,oy:i32,mode:&str)->Chunk {\n        use block::*;\n        let origin=IVec3::new(0,oy,0);\n        let mut host=Chunk::filled(block::STONE);\n        let chunk=&mut host;\n"+s[a:b]+"        match mode {\n"
        selected="\n".join(calls[i] for i in SELECT)
        wrapper+='            "u5"=>{},\n            "admitted"=>{\n'+selected+'\n},\n            "all_u6"=>self.place_ores(chunk,origin),\n'
        wrapper+=r'''
            "stone_only"=>{
                let mut preserved=Vec::new();
                for z in 0..32 {for y in 0..32 {for x in 0..32 {
                    let b=chunk.get(x,y,z);
                    if b!=block::STONE{preserved.push((x,y,z,b));chunk.set(x,y,z,block::BEDROCK);}
                }}}
'''+selected+r'''
                for (x,y,z,b) in preserved {chunk.set(x,y,z,b);}
            },
'''
        for name,call in tuple(zip(NAMES,calls))+tuple(u5_omitted.items()): wrapper+=f'            "{name}"=>{{\n{call}\n}},\n'
        wrapper+='            _=>panic!("unsupported reference mode"),\n        }\n        host\n    }\n'
        w.write_text(s.replace("impl Worldgen {","impl Worldgen {"+wrapper,1),encoding="utf-8")
        (p/"sample.rs").write_text(HOST,encoding="utf-8")
        env=dict(os.environ,CARGO_NET_OFFLINE="true",CARGO_TARGET_DIR=str(p/"target"))
        subprocess.run([cargo,"build","--offline","--locked","--release"],cwd=p,env=env,check=True)
        bin=p/"target/release"/("atomic-native-terrain-sample.exe" if os.name=="nt" else "atomic-native-terrain-sample")
        def read(seed,y,width,mode):
            raw=subprocess.check_output([str(bin),str(seed),str(y),str(width),mode])
            require(len(raw)==width*width*32*3,"wrong reference length")
            return [(int.from_bytes(raw[i:i+2],"little"),raw[i+2]) for i in range(0,len(raw),3)]
        def counts(rows):
            return dict(sorted(collections.Counter(f"{i}:{s}" for i,s in rows).items()))
        reports={}
        for seed in (42,43):
            rows={}
            for y,width in ((64,32),(32,32),(0,16)):
                u5=read(seed,y,width,"u5"); original=read(seed,y,width,"admitted"); accepted=read(seed,y,width,"stone_only"); complete=read(seed,y,width,"all_u6")
                require(all(s==0 and i in CODES for i,s in accepted),"unknown selected source ID/state")
                digest=hashlib.sha256(bytes(CODES[i] for i,s in accepted)).hexdigest()
                require(all(old==new or old==(1,0) for old,new in zip(u5,accepted)),"protected source U5 variant altered")
                omitted={}
                for idx,name in enumerate(NAMES+tuple(u5_omitted)):
                    if idx in SELECT: continue
                    sample=read(seed,y,width,name)
                    changed=[new for old,new in zip(u5,sample) if old!=new]
                    omitted[name]={"changed_cells":len(changed),"ids":counts(changed)}
                overwritten=[old for old,new in zip(u5,original) if old!=new and old!=(1,0)]
                coords={}
                if seed==42:
                    for ore in ORES:
                        pts=[(idx%width-16, (idx//width)%32+y-96,idx//(width*32)-16) for idx,(i,st) in enumerate(accepted) if i==ore]
                        if pts: coords[str(ore)]=[list(p) for p in sorted(pts,key=lambda p:(-p[1],p[0]**2+(p[2]-5)**2,p))[:20]]
                rows[f"{y}/{width}"]={"overwritten_nonstone":counts(overwritten),"sample_ore_coordinates":coords,"u5_counts":counts(u5),"admitted_counts":counts(accepted),"admitted_sha256":digest,"all_u6_counts":counts(complete),"omitted_individual_passes":omitted}
            reports[str(seed)]=rows
        return {"pin":PIN,"pure_stone_host":True,"admitted_passes":[NAMES[i] for i in SELECT],"seeds":reports}
if __name__=="__main__":
    a=argparse.ArgumentParser(description=__doc__)
    g=a.add_mutually_exclusive_group(required=True);g.add_argument("--source",type=pathlib.Path);g.add_argument("--source-files",type=pathlib.Path)
    a.add_argument("--cargo",default="cargo")
    args=a.parse_args()
    result=execute((args.source or args.source_files).resolve(),args.cargo,bool(args.source_files))
    require(result==json.loads((pathlib.Path(__file__).parent/"u6_expected.json").read_text()),"independent donor U6 reference differs")
    print(json.dumps(result,sort_keys=True,indent=2))
