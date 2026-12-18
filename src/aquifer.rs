//! Runtime-independent adapter for the MIT Horizon aquifer snapshot.
#![allow(dead_code)]
#[path="../vendor/horizon-aquifer/aquifer.rs"]
mod aquifer;
use crate::worldgen::WorldRandom;
use std::sync::Arc;
mod registry{
    pub type BlockStateId=u32;
    pub struct BlockRegistry {
        pub ids:[BlockStateId;3],
    }
    pub struct State {pub name:String}
    impl BlockRegistry{
        pub fn default_state(&self,s:&str)->Option<BlockStateId>{
            match s{"minecraft:air"=>Some(self.ids[0]),"minecraft:water"=>Some(self.ids[1]),
                "minecraft:lava"=>Some(self.ids[2]),_=>None}
        }
        pub fn state(&self,s:BlockStateId)->Option<&State>{
            static STATES:std::sync::LazyLock<[State;3]>=std::sync::LazyLock::new(||
                ["minecraft:air","minecraft:water","minecraft:lava"].map(|s|State{name:s.into()}));
            self.ids.iter().position(|&id|id==s).map(|i|&STATES[i])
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
        pub fn new(size:[i32;3],min:[i32;3],step:[i32;3])->Result<Self,DensityError>{
            if size.iter().chain(step.iter()).any(|&v|v<=0) {return Err(DensityError)}
            for i in 0..3{
                (size[i]-1).checked_mul(step[i]).and_then(|v|min[i].checked_add(v)).ok_or(DensityError)?;
            }
            size.into_iter().try_fold(1usize,|n,v|n.checked_mul(v as usize)).ok_or(DensityError)?;
            Ok(Self(size,min,step))
        }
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
    pub struct Sampler(pub super::SamplerFn);
    impl Sampler {
        pub fn sample_value(&self,_:&mut SamplerContext,p:[i32;3])->Result<f32,SampleError>{Ok((self.0)(p))}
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
pub(crate) type SamplerFn=Arc<dyn Fn([i32;3])->f32+Send+Sync>;

/// Solid selects the generator's default block; State is an explicit air/fluid ID.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) enum Substance {Solid,State(u32)}

pub(crate) struct ColumnGenerator {
    seed:i64,
    min_y:i32,
    height:i32,
    sea_level:i32,
    ids:[u32;3],
    fields:[SamplerFn;6],
    density:SamplerFn,
}
impl ColumnGenerator {
    /// Field order: barrier, floodedness, spread, lava, exclusion, preliminary surface.
    /// IDs: air, water, lava. Callers supply functions; no installation or assets are opened.
    pub(crate) fn new(seed:i64, min_y:i32, height:i32, sea_level:i32, ids:[u32;3],
        fields:[SamplerFn;6], density:SamplerFn)->anyhow::Result<Self>{
        anyhow::ensure!((1..=4096).contains(&height) && min_y>=-2048 &&
            min_y.checked_add(height).is_some_and(|top|top<=2048),"Invalid terrain height range");
        anyhow::ensure!(ids[0]!=ids[1] && ids[0]!=ids[2] && ids[1]!=ids[2],"Terrain state IDs must be distinct");
        Ok(Self{seed,min_y,height,sea_level,ids,fields,density})
    }

    pub(crate) fn sample(&self,x:i32,z:i32)->anyhow::Result<Vec<Substance>>{
        anyhow::ensure!((-30_000_000..=30_000_000).contains(&x)&&(-30_000_000..=30_000_000).contains(&z),
            "Column outside supported terrain border");
        let fields=AquiferSamplers(self.fields.clone().map(sampler::Sampler));
        let picker=aquifer::GlobalFluidPicker::new(self.sea_level,self.ids[1],self.ids[2],self.ids[0]);
        let random=WorldRandom::new(self.seed).positional().named("minecraft:aquifer").positional();
        let registry=registry::BlockRegistry{ids:self.ids};
        let volume=noise::DensityVolume::new([1,self.height,1],[x,self.min_y,z],[1,1,1])
            .map_err(|_|anyhow::anyhow!("Invalid column volume"))?;
        let mut ctx=sampler::SamplerContext;
        let mut aquifer=aquifer::NoiseBasedAquifer::new(fields,picker,random,
            aquifer::RegistryAquiferBlockStates::new(&registry)?,volume,&mut ctx)?;
        (self.min_y..self.min_y+self.height).map(|y|{
            let p=[x,y,z];
            let density=(self.density)(p) as f64;
            Ok(match aquifer.compute_substance(&mut ctx,p,density)?{
                None=>Substance::Solid,
                Some(id)=>Substance::State(id),
            })
        }).collect()
    }
}

#[test]
fn it_generates_a_local_column_without_an_installed_game(){
    let constant=|v:f32|->SamplerFn{Arc::new(move |_|v)};
    let fields=[0.,-1.,0.,0.,0.,64.].map(constant);
    let density:SamplerFn=Arc::new(|p|if p[1]>=0 {1.}else{-1.});
    let generator=ColumnGenerator::new(71,-64,192,63,[0,89,105],fields,density).unwrap();
    let data=generator.sample(-15,16).unwrap();
    assert_eq!(data.len(),192);
    assert_eq!(data[0],Substance::State(105));
    assert_eq!(data[64],Substance::Solid);
    assert!(data[64..].iter().all(|&x|x==Substance::Solid));
    assert!(generator.sample(30_000_001,0).is_err());
}
