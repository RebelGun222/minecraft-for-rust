#![allow(dead_code)]
mod upstream { include!("../vendor/horizon-simplex/simplex.rs"); }
use super::{PerlinNoise,PerlinStream,Legacy48,WorldRandom,GRADIENTS};
pub(super) trait RandomSource {
    fn perlin(&mut self)->PerlinNoise;
}
impl RandomSource for PerlinStream {
    fn perlin(&mut self)->PerlinNoise{
        PerlinNoise::with_draws(self,PerlinStream::unit_double,PerlinStream::bounded)
    }
}
#[derive(Clone,Debug)]
pub(super) struct GradientTable{
    offsets:[f64;3],
    permutations:[u8;256],
}
impl GradientTable{
    fn new(random:&mut impl RandomSource,scale:f64)->Self{
        let p=random.perlin();
        Self{offsets:p.offset.map(|v|v*(scale/256.)),permutations:p.permutation}
    }
    fn permute(&self,i:i32)->i32{i32::from(self.permutations[(i&255) as usize])}
}
fn floor_i32(value:f64)->i32{
    let truncated=value as i32;
    if value<f64::from(truncated){truncated.saturating_sub(1)}else{truncated}
}
/// Scalar Simplex for generation primitives; no registry, launcher or asset dependency.
pub(crate) struct TerrainSimplex(upstream::SimplexNoise);
impl TerrainSimplex{
    pub(crate) fn new(seed:i64,legacy:bool,skip_offsets:bool)->Self{
        let mut rng=if legacy{PerlinStream::Legacy(Legacy48::new(seed))}
            else{PerlinStream::Modern(WorldRandom::new(seed))};
        Self(upstream::SimplexNoise::with_skipped_offsets(&mut rng,skip_offsets))
    }
    pub(crate) fn sample_2d(&self,x:f64,y:f64)->f32{self.0.get2(x,y)}
    pub(crate) fn sample_3d(&self,x:f64,y:f64,z:f64)->f32{self.0.get3(x,y,z)}
}

#[test]
#[ignore="uses the pinned Java scalar simplex oracle"]
fn ready_mit_simplex_matches_original_bits(){
    let rows=std::fs::read_to_string(std::env::var("MC_SIMPLEX_ORACLE").unwrap()).unwrap();
    let mut previous=None;
    let mut generator=None;
    for row in rows.lines(){
        let f:Vec<_>=row.split_ascii_whitespace().collect();
        let kind=f[0]; let seed=f[1].parse::<i64>().unwrap(); let skipped=f[2]=="1";
        if previous!=Some((kind,seed,skipped)){
            assert!(matches!(kind,"legacy"|"modern"));
            generator=Some(TerrainSimplex::new(seed,kind=="legacy",skipped));
            previous=Some((kind,seed,skipped));
        }
        let [x,y,z]=std::array::from_fn(|i|f64::from_bits(u64::from_str_radix(f[i+3],16).unwrap()));
        let want2=u32::from_str_radix(f[6],16).unwrap();
        let want3=u32::from_str_radix(f[7],16).unwrap();
        let g=generator.as_ref().unwrap();
        assert_eq!(g.sample_2d(x,y).to_bits(),want2,"2-D: {row}");
        assert_eq!(g.sample_3d(x,y,z).to_bits(),want3,"3-D: {row}");
    }
    assert_eq!(rows.lines().count(),3584);
}

#[path="../vendor/horizon-biome-temperature/biome_temperature.rs"]
pub(crate) mod biome_temperature;
pub type Object=std::collections::BTreeMap<String,Box<serde_json::value::RawValue>>;
#[derive(Debug)]
pub enum DecodeError{Field(&'static str),Json(serde_json::Error)}
impl From<serde_json::Error> for DecodeError{
    fn from(e:serde_json::Error)->Self{Self::Json(e)}
}
type Raw=serde_json::value::RawValue;
fn required<'a>(object:&'a Object,name:&'static str)->Result<&'a Raw,DecodeError>{
    optional(object,name).ok_or(DecodeError::Field(name))
}
fn optional<'a>(object:&'a Object,name:&str)->Option<&'a Raw>{object.get(name).map(Box::as_ref)}
fn number_text(raw:&Raw)->Result<&str,DecodeError>{
    let s=raw.get();
    if s.as_bytes().first().is_some_and(|x|*x==b'-'||x.is_ascii_digit()){Ok(s)}
    else{Err(DecodeError::Field("number"))}
}
mod position{
    #[derive(Debug,Clone,Copy)]
    pub struct BlockPos {pub x:i32,pub y:i32,pub z:i32}
    impl BlockPos{
        pub fn new(x:i32,y:i32,z:i32)->Self{Self{x,y,z}}
        pub fn pack(&self)->i64 { crate::minecraft::core::block_pos::as_long([self.x,self.y,self.z]) }
    }
}
mod random{
    pub struct LegacyRandom;
    impl LegacyRandom{
        pub fn new(seed:i64)->super::PerlinStream{super::PerlinStream::Legacy(super::Legacy48::new(seed))}
    }
}
mod noise{
    pub use super::upstream::SimplexNoise;
    use std::sync::Arc;
    pub trait Noise:Send+Sync {fn get2(&self,x:f64,z:f64)->f32;}
    impl Noise for SimplexNoise {fn get2(&self,x:f64,z:f64)->f32{SimplexNoise::get2(self,x,z)}}
    pub struct NoiseStack(Vec<(Arc<dyn Noise>,f64,f32)>);
    impl NoiseStack{
        pub fn builder()->Self{Self(Vec::new())}
        pub fn add(&mut self,noise:Arc<dyn Noise>,frequency:f64,amplitude:f32){self.0.push((noise,frequency,amplitude));}
        pub fn build(self)->Result<Self,()>{Ok(self)}
    }
    impl Noise for NoiseStack {
        fn get2(&self,x:f64,z:f64)->f32{
            self.0.iter().fold(0.,|sum,(noise,f,a)|sum+noise.get2(x*f,z*f)*a)
        }
    }
}
#[test]
#[ignore="uses the pinned Java biome climate and cache oracle"]
fn ready_mit_biome_temperature_matches_original() {
    use biome_temperature::{BiomeTemperature,BiomeTemperatureSettings,Precipitation,TemperatureModifier};
    use position::BlockPos;
    let rows=std::fs::read_to_string(std::env::var("MC_BIOME_TEMP_ORACLE").unwrap()).unwrap();
    let mut group=None;
    let mut model=None;
    let mut mod_change=0;
    let (mut frozen_diff,mut uncached_diff,mut cached_diff,mut precip_diff)=(0,0,0,0);
    for row in rows.lines(){
        let f:Vec<_>=row.split_ascii_whitespace().collect();
        let [name,modifier,base,x,y,z,sea,want_mod,want_uncached,want_cached,want_precip]=f[..] else{panic!("{row}")};
        if group!=Some(name){
            let base=f32::from_bits(u32::from_str_radix(base,16).unwrap());
            let json=format!(r#"{{"temperature":{base},"temperature_modifier":"{modifier}","has_precipitation":{},"downfall":0.5}}"#,name!="desert");
            let settings=BiomeTemperatureSettings::from_json(&json).unwrap();
            model=Some(BiomeTemperature::new(settings));group=Some(name);
        }
        let [x,y,z,sea]=[x,y,z,sea].map(|s|s.parse::<i32>().unwrap());
        let target=BlockPos::new(x,y,z);
        let model=model.as_mut().unwrap();
        let settings=model.settings();
        let actual_mod=settings.modifier.modify(target,settings.base_temperature);
        let actual_uncached=settings.height_adjusted(target,sea);
        let actual_cached=model.temperature(target,sea);
        let actual_precip=match model.precipitation_at(target,sea){Precipitation::Rain=>"RAIN",Precipitation::None=>"NONE",Precipitation::Snow=>"SNOW"};
        let [m,u,c]=[want_mod,want_uncached,want_cached].map(|v|u32::from_str_radix(v,16).unwrap());
        mod_change+=usize::from(settings.modifier==TemperatureModifier::Frozen&&m!=settings.base_temperature.to_bits());
        if actual_mod.to_bits()!=m{frozen_diff+=1;if frozen_diff<=4{println!("MOD {row}; actual {:08x}",actual_mod.to_bits());}}
        if actual_uncached.to_bits()!=u{uncached_diff+=1;if uncached_diff<=4{println!("UNC {row}; actual {:08x}",actual_uncached.to_bits());}}
        if actual_cached.to_bits()!=c{cached_diff+=1;if cached_diff<=4{println!("CACHE {row}; actual {:08x}",actual_cached.to_bits());}}
        if actual_precip!=want_precip{precip_diff+=1;}
    }
    let count=rows.lines().count();
    println!("cases={count}, applied_frozen_modifier={mod_change}, mod_diffs={frozen_diff}, uncached_diffs={uncached_diff}, cache_diffs={cached_diff}, precip_diffs={precip_diff}");
    assert_eq!(count,16128);
    assert!(mod_change>0);
    assert_eq!((frozen_diff,uncached_diff,cached_diff,precip_diff),(0,0,0,0));
}
