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
