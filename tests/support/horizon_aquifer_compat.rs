#![allow(dead_code)]
// Test-only adapter for the pinned Horizon aquifer. No Horizon code is kept here.
mod aquifer;
use super::{Expr,ScalarDensity};
use crate::worldgen::{jar_registry,WorldRandom};
use sha2::{Digest,Sha256};
use std::path::Path;
mod fast_hash{pub type FxHashMap<K,V>=std::collections::HashMap<K,V>;}
mod registry{
    pub type BlockStateId=u32;
    pub struct BlockRegistry;
    pub struct State {pub name:String}
    impl BlockRegistry{
        pub fn default_state(&self,s:&str)->Option<BlockStateId>{match s{"minecraft:air"=>Some(0),"minecraft:water"=>Some(89),"minecraft:lava"=>Some(105),_=>None}}
        pub fn state(&self,s:BlockStateId)->Option<&State>{
            static STATES:std::sync::LazyLock<[State;3]>=std::sync::LazyLock::new(||
                ["minecraft:air","minecraft:water","minecraft:lava"].map(|s|State{name:s.into()}));
            match s{0=>Some(&STATES[0]),89=>Some(&STATES[1]),105=>Some(&STATES[2]),_=>None}
        }
    }
}
mod position{
    pub struct BlockPos {pub x:i32,pub y:i32,pub z:i32}
    impl BlockPos{
        pub fn new(x:i32,y:i32,z:i32)->Self{Self{x,y,z}}
        pub fn pack(&self)->i64 { ((i64::from(self.x)&0x3ffffff)<<38)|((i64::from(self.z)&0x3ffffff)<<12)|(i64::from(self.y)&0xfff) }
        pub fn unpack(n:i64)->Self{Self{x:(n>>38) as i32,y:((n<<52)>>52) as i32,z:((n<<26)>>38) as i32}}
    }
    pub struct ChunkPos(i32,i32);
    impl ChunkPos{
        pub fn new(x:i32,z:i32)->Self{Self(x,z)}
        pub fn pack(&self)->i64{(i64::from(self.1)<<32)|i64::from(self.0 as u32)}
    }
}
mod random{
    use super::position::BlockPos;
    pub trait PositionalRandom {type R:RandomSource;fn at(&self,p:BlockPos)->Self::R;}
    pub trait RandomSource {fn next_int_bound(&mut self,n:i32)->Option<i32>;}
    impl RandomSource for crate::worldgen::WorldRandom{
        fn next_int_bound(&mut self,n:i32)->Option<i32>{Some(self.bounded(n as u32) as i32)}
    }
    impl PositionalRandom for crate::worldgen::PositionalRandom{
        type R=crate::worldgen::WorldRandom;
        fn at(&self,p:BlockPos)->Self::R{self.at([p.x,p.y,p.z])}
    }
}
mod noise{
    #[derive(Debug)] pub struct DensityError;
    #[derive(Clone,Copy)] pub struct DensityVolume([i32;3],[i32;3],[i32;3]);
    impl DensityVolume{
        pub fn new(size:[i32;3],min:[i32;3],step:[i32;3])->Result<Self,DensityError>{Ok(Self(size,min,step))}
        pub fn minimum(&self)->[i32;3]{self.1}
        pub fn maximum(&self)->[i32;3]{std::array::from_fn(|i|self.1[i]+(self.0[i]-1)*self.2[i])}
        pub fn sizes(&self)->[i32;3]{self.0}
        pub fn size(&self)->usize{self.0.into_iter().map(|n|n as usize).product()}
        pub fn point(&self,offset:[i32;3])->[i32;3]{std::array::from_fn(|i|self.1[i]+self.2[i]*offset[i])}
    }
}
mod sampler{
    use super::noise::{DensityError,DensityVolume};
    pub struct SamplerContext;
    #[derive(Debug)] pub struct SampleError;
    impl std::fmt::Display for SampleError {fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str("sample error")}}
    impl From<DensityError> for SampleError {fn from(_:DensityError)->Self{Self}}
    pub struct Sampler(pub super::Expr);
    impl Sampler {
        pub fn sample_value(&self,_:&mut SamplerContext,p:[i32;3])->Result<f32,SampleError>{Ok(self.0.sample(p))}
        pub fn sample_volume(&self,ctx:&mut SamplerContext,out:&mut [f32],v:DensityVolume)->Result<(),SampleError>{
            let [xs,ys,zs]=v.sizes();
            let mut i=0;
            for z in 0..zs{for x in 0..xs{for y in 0..ys{
                out[i]=self.sample_value(ctx,v.point([x,y,z]))?;i+=1;
            }}}
            Ok(())
        }
    }
}
#[derive(Clone,Copy)] enum AquiferField {Barrier, Floodedness, Spread, Lava, Exclusion, SurfaceLevel}
struct AquiferSamplers([sampler::Sampler;6]);
impl AquiferSamplers{fn get(&self,field:AquiferField)->&sampler::Sampler{&self.0[field as usize]}}
#[test]
#[ignore="requires the isolated Horizon and Java compatibility fixture"]
fn verify_external_horizon_aquifer_columns(){
    let path=std::env::var_os("MC_JAR").unwrap();
    let path=Path::new(&path);
    let configs=jar_registry(path,"data/minecraft/worldgen/noise_settings/").unwrap();
    let config=&configs["minecraft:overworld"]["aquifers"];
    let rows=std::fs::read_to_string(std::env::var_os("MC_COLUMN_DENSITY_FIXTURE").unwrap()).unwrap();
    let input=std::env::var("MC_HORIZON_DENSITY_INPUT").unwrap();
    assert!(matches!(input.as_str(),"rust"|"java"));
    let use_java_bulk=input=="java";
    let fingerprints=std::fs::read_to_string("tests/fixtures/26.4.1-overworld-base-columns.txt").unwrap();
    let reference:std::collections::HashMap<_,_>=fingerprints.lines().map(|line|{
        let p:Vec<_>=line.split_ascii_whitespace().collect();
        ((p[0].parse::<i64>().unwrap(),p[1].parse::<i32>().unwrap(),p[2].parse::<i32>().unwrap()),p[4])
    }).collect();
    let mut group=None;
    let mut key=None;
    let mut density=None;
    let mut aquifer=None;
    let mut hash=Sha256::new();
    let mut ctx=sampler::SamplerContext;
    let blocks=registry::BlockRegistry;
    let picker=aquifer::GlobalFluidPicker::new(63,89,105,0);
    let mut actual_solids=0;
    let mut wrong_solids=0;
    let mut hashes_matched=0;
    let mut points=0;
    for row in rows.lines(){
        let f:Vec<_>=row.split_ascii_whitespace().collect();
        let seed=f[1].parse::<i64>().unwrap();
        let [x,y,z]=[f[2],f[3],f[4]].map(|s|s.parse::<i32>().unwrap());
        if group!=Some(seed){density=Some(ScalarDensity::open(path,seed).unwrap());group=Some(seed);}
        if key!=Some((seed,x,z)){
            if let Some(old)=key {
                let got=format!("{:x}",std::mem::take(&mut hash).finalize());
                hashes_matched+=usize::from(got==reference[&old]);
            }
            key=Some((seed,x,z));
            let compiled=["barrier","fluid_level_floodedness","fluid_level_spread","lava","exclusion","surface_level"]
                .map(|k|sampler::Sampler(density.as_mut().unwrap().compile(&config[k],0).unwrap()));
            let random=WorldRandom::new(seed).positional().named("minecraft:aquifer").positional();
            let volume=noise::DensityVolume::new([1,384,1],[x,-64,z],[1,1,1]).unwrap();
            aquifer=Some(aquifer::NoiseBasedAquifer::new(AquiferSamplers(compiled),picker,random,
                aquifer::RegistryAquiferBlockStates::new(&blocks).unwrap(),volume,&mut ctx).unwrap());
        }
        let bulk=if use_java_bulk{f32::from_bits(u32::from_str_radix(f[5],16).unwrap())}else{
            density.as_mut().unwrap().sample("minecraft:overworld/final_density",[x,y,z]).unwrap()
        };
        let next=aquifer.as_mut().unwrap().compute_substance(&mut ctx,[x,y,z],bulk as f64).unwrap();
        actual_solids+=usize::from(next.is_none());
        wrong_solids+=usize::from(next.is_none()!=(f[7]=="1"));
        points+=1;
        hash.update(next.map(|state|state as i32).unwrap_or(-1).to_be_bytes());
    }
    hashes_matched+=usize::from(format!("{:x}",hash.finalize())==reference[&key.unwrap()]);
    println!("input={input} points={points}, actual_solids={actual_solids}, wrong_solids={wrong_solids}, whole_columns_match={hashes_matched}/56");
    assert_eq!(points,21504);
    assert_eq!(actual_solids,7034);
    assert_eq!(wrong_solids,0);
    assert_eq!(hashes_matched,56);
}
