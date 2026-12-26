"""Bake original procedural terrain tiles, not upstream assets. Usage: python bake.py /local/upstream/clone
Pins are immutable; no game installation, network, JAR or item atlases. Build output is checked in.
"""
import hashlib,io,pathlib,re,shutil,subprocess,sys,tempfile
from PIL import Image
ROOT=pathlib.Path(__file__).resolve().parents[2]
PIN='4ac206015d13bf7475ecbd3648a648ca767d7bae'
src=subprocess.check_output(['git','-C',sys.argv[1],'show',PIN+':src/gfx/texture.rs']).decode()
worldgen=subprocess.check_output(['git','-C',sys.argv[1],'show',PIN+':src/world/worldgen.rs']).decode().split('#[cfg(test)]')[0]
block=(ROOT/'third_party/atomic-voxelgen/src/block.rs').read_text()
allowed=set(re.findall(r'^pub const (\w+): BlockId\s*=',block,re.M)) & set(re.findall(r'\b[A-Z][A-Z0-9_]{2,}\b',worldgen))
allowed-= {'MAX_BLOCK','AIR','MAGENTA'}
with tempfile.TemporaryDirectory() as t:
    td=pathlib.Path(t)
    (td/'block.rs').write_text(block)
    # Only unreachable non-world item colour hook is removed; a wrong tile now fails the bake.
    hook='crate::item::material_color(crate::item::BEEF + (t - T::MATERIAL_DROP) as u16)'
    assert src.count(hook)==1
    body=src.replace(hook,'panic!("non-terrain item is not part of this bake")')+'''
pub fn bake(tile:u32,x:u32,y:u32)->[u8;4]{paint(tile,x,y)}
'''
    (td/'texture.rs').write_text(body)
    names=','.join('block::'+n for n in sorted(allowed))
    (td/'main.rs').write_text('''#![allow(dead_code)]
mod block;mod texture;
use std::{collections::BTreeSet,io::Write};
fn main(){
let mut ids=BTreeSet::new();
for id in ['''+names+'''] {for face in [[-1,0,0],[1,0,0],[0,-1,0],[0,1,0],[0,0,-1],[0,0,1]] {
ids.insert(if block::is_plant(id){block::crop_tile(id,0)}else{block::face_tile(id,face)});
}}
let mut image=vec![0;256*256*4];for tile in ids {assert_ne!(tile,block::tile::MAGENTA);
for y in 0..16 {for x in 0..16 {let i=((tile/16*16+y)*256+tile%16*16+x) as usize*4;
image[i..i+4].copy_from_slice(&texture::bake(tile,x,y));}}}std::io::stdout().write_all(&image).unwrap();}
''')
    subprocess.run([shutil.which('rustc') or str(pathlib.Path.home()/'.cargo/bin/rustc'),'--edition=2024','-O',str(td/'main.rs'),'-o',str(td/'bake')],check=True)
    rgba=subprocess.check_output([str(td/'bake')])
    out=ROOT/'atomic-client/assets/seeded-donor/natural-materials.png'
    Image.frombytes('RGBA',(256,256),rgba).save(out,compress_level=9)
    print(f'{len(allowed)} eligible generator block IDs, raw atlas sha256 {hashlib.sha256(rgba).hexdigest()}')
