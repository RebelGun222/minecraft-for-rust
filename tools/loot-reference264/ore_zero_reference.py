"""Run only the verbatim pinned MIT VoxelCraft OreDrops match arms in an independent counted host, no assets/game runtime."""
import argparse,hashlib,os,pathlib,re,subprocess,tempfile
SOURCE_SHA='7241b64b9b039787e932e02b5e3ff1b1f673c21d96dbfb089ae6ff6e0d2752e7'
def require(ok,why):
    if not ok: raise ValueError(why)
def run(source):
    raw=source.read_bytes()
    require(hashlib.sha256(raw).hexdigest()==SOURCE_SHA,'wrong pinned VoxelCraft source')
    m=re.findall(r'Formula::OreDrops if level > 0 => \{[^}]+\}\s*Formula::OreDrops => count,',raw.decode())
    require(len(m)==1,'ambiguous original match arms')
    # Rust harness has no copied game context, assets or RNG implementation.
    # Only the hash-verified verbatim match arms are inserted.
    prefix='''enum Formula { OreDrops }
struct Counted { calls:u32, state:u64 }
impl Counted { fn bounded(&mut self, bound:u32)->u32 {
    assert_eq!(bound,3);self.calls+=1;self.state=self.state.wrapping_add(1);2
}}
struct Ctx {rng:Counted}
fn original(count:i32,level:i32,ctx:&mut Ctx)->i32{match Formula::OreDrops{'''
    suffix='''}}
fn main(){
 let mut ctx=Ctx{rng:Counted{calls:0,state:0x5eeda11}};
 let initial=ctx.rng.state;
 for n in [0,1,16,64]{assert_eq!(original(n,0,&mut ctx),n);}
 assert_eq!(ctx.rng.calls,0);assert_eq!(ctx.rng.state,initial);
 assert_eq!(original(2,1,&mut ctx),4);
 assert_eq!(ctx.rng.calls,1);assert_ne!(ctx.rng.state,initial);
 println!("Pinned donor OreDrops: 4 level-zero cases, zero draws, state unchanged; level-one control 1 draw");
}'''
    with tempfile.TemporaryDirectory(prefix='atomic-ore-zero-') as tmp:
        base=pathlib.Path(tmp);src=base/'reference.rs';exe=base/('reference.exe' if os.name=='nt' else 'reference')
        src.write_text(prefix+m[0]+suffix)
        subprocess.run(['rustc','--edition=2024',str(src),'-o',str(exe)],check=True)
        subprocess.run([str(exe)],check=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('source',type=pathlib.Path)
    run(p.parse_args().source)
