//! Java 26.4.1 biome texture lookup and position-dependent grass modifiers.
use std::{collections::HashMap,io::Read,path::Path,sync::OnceLock};
use anyhow::{Context,Result,ensure};
use macroquad::prelude::{Image,ImageFormat};
use serde_json::Value;
use sha2::{Digest,Sha256};

#[derive(Clone,Copy)]
enum Grass { Normal, DarkForest, Swamp }

#[derive(Clone,Copy)]
pub struct Biome {tints:[u32;4],grass:Grass}
impl Biome {
    pub fn foliage(self)->u32 {self.tints[1]}
    pub fn grass(self,x:i32,z:i32)->u32 {
        match self.grass {
            Grass::Normal=>self.tints[0],
            Grass::DarkForest=>((self.tints[0]&0xfefefe)+0x28340a)>>1,
            Grass::Swamp=>if f64::from(swamp_noise(f64::from(x)*0.0225,f64::from(z)*0.0225)) < -0.1 {0x4c763c}else{0x6a7039},
        }
    }
}
pub struct Colors {by_name:HashMap<String,Biome>, pub grass_default:u32}
fn color(value:&Value)->Result<u32>{
    if let Some(s)=value.as_str().and_then(|s|s.strip_prefix('#')){
        ensure!(s.len()==6,"Invalid biome hex color");
        return Ok(u32::from_str_radix(s,16)?)
    }
    value.as_u64().filter(|n|*n<=0xffffff).map(|n|n as u32).context("Invalid biome color")
}
fn read<R:Read+std::io::Seek>(jar:&mut zip::ZipArchive<R>,name:&str)->Result<Vec<u8>>{
    let mut out=Vec::new();
    jar.by_name(name)?.take(1_048_577).read_to_end(&mut out)?;
    ensure!(out.len()<=1_048_576,"Oversized biome asset");
    Ok(out)
}
fn lookup(map:&Image,t:f64,r:f64)->u32{
    let x=((1.-t)*255.) as usize;
    let y=((1.-r*t)*255.) as usize;
    let [r,g,b,_]=map.get_image_data()[y*256+x];
    u32::from_be_bytes([0,r,g,b])
}
impl Colors {
    pub fn load(path:&Path)->Result<Self>{
        let mut jar=zip::ZipArchive::new(std::fs::File::open(path)?)?;
        let mut images=Vec::new();
        for name in ["grass","foliage","dry_foliage"]{
            let bytes=read(&mut jar,&format!("assets/minecraft/textures/colormap/{name}.png"))?;
            ensure!(bytes.get(16..24)==Some(&[0,0,1,0,0,0,1,0]),"Invalid {name} colormap dimensions");
            let img=Image::from_file_with_format(&bytes,Some(ImageFormat::Png))?;
            ensure!(img.width==256&&img.height==256,"Invalid colormap size");
            images.push(img);
        }
        let paths=jar.file_names().filter_map(|s|s.strip_prefix("data/minecraft/worldgen/biome/")
            .and_then(|s|s.strip_suffix(".json")).map(str::to_owned)).collect::<Vec<_>>();
        let mut by_name=HashMap::new();
        for path in paths {
            let biome:Value=serde_json::from_slice(&read(&mut jar,&format!("data/minecraft/worldgen/biome/{path}.json"))?)?;
            let climate=|key:&str|->Result<f64>{Ok(f64::from((biome[key].as_f64().context("Missing biome climate")? as f32).clamp(0.,1.)))};
            let t=climate("temperature")?;
            let r=climate("downfall")?;
            let effects=&biome["effects"];
            let mut tints=[0;4];
            for (i,key) in ["grass_color","foliage_color","dry_foliage_color"].into_iter().enumerate(){
                tints[i]=if effects[key].is_null(){lookup(&images[i],t,r)} else {color(&effects[key])?};
            }
            tints[3]=color(&effects["water_color"])?;
            let grass=match effects["grass_color_modifier"].as_str(){
                None|Some("none")=>Grass::Normal,
                Some("dark_forest")=>Grass::DarkForest,
                Some("swamp")=>Grass::Swamp,
                Some(s)=>anyhow::bail!("Unknown grass modifier {s}"),
            };
            by_name.insert(format!("minecraft:{path}"),Biome{tints,grass});
        }
        ensure!(by_name.contains_key("minecraft:plains"),"No vanilla biomes found");
        Ok(Self{by_name,grass_default:lookup(&images[0],0.5,1.)})
    }
    pub fn biome(&self,name:&str)->Option<Biome>{
        self.by_name.get(name).copied()
    }
    #[cfg(test)]
    fn get(&self,name:&str,x:i32,z:i32)->Option<[u32;4]>{
        let b=self.biome(name)?;
        let mut tints=b.tints;
        tints[0]=b.grass(x,z);
        Some(tints)
    }
}

fn swamp_noise(x:f64,z:f64)->f32{
    static PERM:OnceLock<[u8;256]>=OnceLock::new();
    let p=PERM.get_or_init(||{
        const MUL:u64=0x5deece66d;
        let mut s=(2345^MUL)&((1<<48)-1);
        let mut next=|bits:u32|{
            s=s.wrapping_mul(MUL).wrapping_add(11)&((1<<48)-1);
            (s>>(48-bits)) as u32
        };
        // Java consumes three nextDouble() values even for zero-offset noise.
        for _ in 0..3{next(26);next(27);}
        let mut p=std::array::from_fn(|i|i as u8);
        for i in 0..256{
            let n=(256-i) as u32;
            let k=loop {
                let v=next(31);
                if n.is_power_of_two(){break (u64::from(v)*u64::from(n)>>31) as u32}
                let r=v%n;
                if v-r+n-1<=i32::MAX as u32 {break r}
            };
            p.swap(i,i+k as usize);
        }
        p
    });
    let sq=3_f64.sqrt();
    let (f,g)=(0.5*(sq-1.),(3.-sq)/6.);
    let skew=(x+z)*f;
    let (i,j)=((x+skew).floor() as i32,(z+skew).floor() as i32);
    let unskew=f64::from(i+j)*g;
    let (x,z)=(x-(f64::from(i)-unskew),z-(f64::from(j)-unskew));
    let (a,b)=if x>z{(1,0)}else{(0,1)};
    let perm=|n:i32|i32::from(p[(n&255) as usize]);
    let corner=|ix,iz,x:f64,z:f64|{
        let grad=[[1.,1.],[-1.,1.],[1.,-1.],[-1.,-1.],[1.,0.],[-1.,0.],[1.,0.],[-1.,0.],[0.,1.],[0.,-1.],[0.,1.],[0.,-1.]]
            [(perm(ix+perm(iz))%12) as usize];
        let t=0.5-x*x-z*z;
        if t<0.{0.}else{let t=t*t;t*t*(grad[0]*x+grad[1]*z)}
    };
    (70.*(corner(i,j,x,z)+corner(i+a,j+b,x-f64::from(a)+g,z-f64::from(b)+g)+corner(i+1,j+1,x-1.+2.*g,z-1.+2.*g))) as f32
}

pub fn zoom_seed(seed:i64)->i64 {
    i64::from_le_bytes(Sha256::digest(seed.to_le_bytes())[..8].try_into().unwrap())
}
pub fn quart(seed:i64,p:[i32;3])->[i32;3]{
    let p=p.map(|n|n.wrapping_sub(2));
    let base=p.map(|v|v>>2);
    let frac=p.map(|v|f64::from(v&3)/4.);
    let next=|a:i64,b:i64|a.wrapping_mul(a.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)).wrapping_add(b);
    let fiddle=|a:i64|(f64::from(((a>>24)&1023) as i32)/1024.-0.5)*0.9;
    let mut best=f64::INFINITY;
    let mut answer=base;
    for corner in 0..8 {
        let o=[(corner>>2)&1,(corner>>1)&1,corner&1];
        let q=std::array::from_fn(|i|base[i]+o[i]);
        let mut s=seed;
        for v in q.into_iter().chain(q){s=next(s,i64::from(v));}
        let mut d=[0.;3];
        for i in 0..3{
            let n=frac[i]-f64::from(o[i])+fiddle(s);
            d[i]=n*n;
            s=next(s,seed);
        }
        let distance=(d[2]+d[1])+d[0];
        if distance<best {best=distance;answer=q;}
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore="requires original 26.4.1 assets and Java biome oracles"]
    fn java_biome_colors() {
        let jar=std::env::var_os("MC_JAR").unwrap();
        let db=Colors::load(Path::new(&jar)).unwrap();
        let rows=std::fs::read_to_string(std::env::var_os("MC_BIOME_COLORS").unwrap()).unwrap();
        let mut names=std::collections::BTreeSet::new();
        for row in rows.lines() {
            let f=row.split_ascii_whitespace().collect::<Vec<_>>();
            names.insert(f[0]);
            let colors=db.get(f[0],f[1].parse().unwrap(),f[2].parse().unwrap()).unwrap();
            let expected:Vec<u32>=f[3..].iter().map(|s|u32::from_str_radix(s,16).unwrap()).collect();
            assert_eq!(colors.as_slice(),expected,"{row}");
        }
        assert_eq!(names.len(),68);
    }

    #[test]
    #[ignore="requires Java biome zoom fixtures"]
    fn java_biome_zoom_coordinates() {
        let rows=std::fs::read_to_string(std::env::var_os("MC_BIOME_ZOOM").unwrap()).unwrap();
        assert_eq!(rows.lines().count(),5120);
        let mut last=None;
        let mut seed=0;
        for row in rows.lines() {
            let a=row.split_ascii_whitespace().map(|x|x.parse::<i64>().unwrap()).collect::<Vec<_>>();
            if last!=Some(a[0]) {seed=zoom_seed(a[0]);last=Some(a[0]);}
            assert_eq!(quart(seed,[a[1] as i32,a[2] as i32,a[3] as i32]),[a[4] as i32,a[5] as i32,a[6] as i32],"{row}");
        }
    }
}

