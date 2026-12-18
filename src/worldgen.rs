//! Seed and positional randomness for the pinned 26.4.1 Overworld.
//! This is an independently verified foundation, not a terrain generator.

const JAVA_DECIMAL_ZERO:[u16;37]=[
    0x30,0x660,0x6f0,0x7c0,0x966,0x9e6,0xa66,0xae6,0xb66,0xbe6,0xc66,0xce6,
    0xd66,0xde6,0xe50,0xed0,0xf20,0x1040,0x1090,0x17e0,0x1810,0x1946,0x19d0,0x1a80,
    0x1a90,0x1b50,0x1bb0,0x1c40,0x1c50,0xa620,0xa8d0,0xa900,0xa9d0,0xa9f0,0xaa50,0xabf0,0xff10,
];
pub fn parse_seed(text:&str)->Option<i64>{
    let s=text.trim_matches(|c:char|c<='\u{20}');
    if s.is_empty(){return None}
    let units=s.encode_utf16().collect::<Vec<_>>();
    let (neg,digits)=match units.as_slice(){
        [45,rest @ ..]=>(true,rest),
        [43,rest @ ..]=>(false,rest),
        rest=>(false,rest),
    };
    let value=digits.iter().try_fold(0i64,|acc,&c|{
        let at=JAVA_DECIMAL_ZERO.partition_point(|&z|z<=c);
        let digit=c.checked_sub(*JAVA_DECIMAL_ZERO.get(at.checked_sub(1)?)?)?;
        if digit>9{return None}
        acc.checked_mul(10)?.checked_sub(i64::from(digit))
    });
    if !digits.is_empty()
        && let Some(n)=value.and_then(|n|if neg{Some(n)}else{n.checked_neg()}){
        return Some(n)
    }
    let h=units.into_iter().fold(0_i32,|h,c|h.wrapping_mul(31).wrapping_add(i32::from(c)));
    Some(i64::from(h))
}
const GOLD:u64=0x9e3779b97f4a7c15;
const SILVER:u64=0x6a09e667f3bcc909;

fn mix_stafford13(mut v:u64)->u64{
    v=(v^(v>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v=(v^(v>>27)).wrapping_mul(0x94d049bb133111eb);
    v^(v>>31)
}

/// Java's 48-bit LCG; shares next(bits) across sequential octave construction.
#[derive(Clone,Debug)]
pub(crate) struct Legacy48(u64);
impl Legacy48 {
    const MULTIPLIER:u64=0x5deece66d;
    const MASK:u64=(1<<48)-1;
    pub(crate) fn new(seed:i64)->Self {Self((seed as u64^Self::MULTIPLIER)&Self::MASK)}
    fn next(&mut self,bits:u32)->u32 {
        self.0=self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(11)&Self::MASK;
        (self.0>>(48-bits)) as u32
    }
    fn unit_double(&mut self)->f64 {
        let n=(u64::from(self.next(26))<<27)|u64::from(self.next(27));
        (n as f64)*(1./9_007_199_254_740_992.)
    }
    pub(crate) fn bounded(&mut self,bound:u32)->u32 {
        assert!((1..=i32::MAX as u32).contains(&bound));
        let cutoff=(1u32<<31)-((1u32<<31)%bound);
        loop {
            let n=self.next(31);
            if bound.is_power_of_two(){return ((u64::from(n)*u64::from(bound))>>31) as u32}
            if n<cutoff{return n%bound}
        }
    }
}
enum PerlinStream { Modern(WorldRandom), Legacy(Legacy48) }
impl PerlinStream {
    fn unit_double(&mut self)->f64 {
        match self {
            Self::Modern(rng)=>((rng.word()>>11) as f64)*(1./9_007_199_254_740_992.),
            Self::Legacy(rng)=>rng.unit_double(),
        }
    }
    fn bounded(&mut self,n:u32)->u32 {
        match self {Self::Modern(rng)=>rng.bounded(n),Self::Legacy(rng)=>rng.bounded(n)}
    }
}

#[derive(Clone,Debug)]
pub struct WorldRandom {lo:u64, hi:u64}
#[derive(Clone,Debug)]
pub struct PositionalRandom {lo:u64, hi:u64}
impl WorldRandom{
    pub fn new(seed:i64)->Self{
        let lo=seed as u64^SILVER;
        Self::from_words(mix_stafford13(lo),mix_stafford13(lo.wrapping_add(GOLD)))
    }
    fn from_words(lo:u64,hi:u64)->Self{if lo==0&&hi==0{Self{lo:GOLD,hi:SILVER}}else{Self{lo,hi}}}
    pub fn word(&mut self)->u64{
        let result=self.lo.wrapping_add(self.hi).rotate_left(17).wrapping_add(self.lo);
        let mixed=self.hi^self.lo;
        self.lo=self.lo.rotate_left(49)^mixed^(mixed<<21);
        self.hi=mixed.rotate_left(28);
        result
    }
    pub fn bounded(&mut self,bound:u32)->u32{
        assert!((1..=i32::MAX as u32).contains(&bound));
        let threshold=bound.wrapping_neg()%bound;
        loop {
            let product=u64::from(self.word() as u32)*u64::from(bound);
            if product as u32>=threshold{return (product>>32) as u32}
        }
    }
    pub fn positional(&mut self)->PositionalRandom{
        PositionalRandom{lo:self.word(),hi:self.word()}
    }
}
impl PositionalRandom{
    pub fn named(&self,key:&str)->WorldRandom{
        let h=md5::compute(key.as_bytes()).0;
        let lo=u64::from_be_bytes(h[..8].try_into().unwrap());
        let hi=u64::from_be_bytes(h[8..].try_into().unwrap());
        WorldRandom::from_words(lo^self.lo,hi^self.hi)
    }
    pub fn at(&self,p:[i32;3])->WorldRandom{
        let seed=crate::minecraft::position_random::seed_for_block(p) as u64;
        WorldRandom::from_words(seed^self.lo,self.hi)
    }
}

#[test]
#[ignore="uses the pinned Java 26.4.1 worldgen oracle"]
fn vanilla_seed_parsing_and_random_streams(){
    let root=std::path::PathBuf::from(std::env::var_os("MC_WORLDGEN_FIXTURE").unwrap());
    let seed_rows=std::fs::read_to_string(root.join("seeds.tsv")).unwrap();
    assert_eq!(seed_rows.lines().count(),60);
    for row in seed_rows.lines(){
        let (hex,want)=row.split_once('\t').unwrap();
        let raw=(0..hex.len()).step_by(2).map(|i|u8::from_str_radix(&hex[i..i+2],16).unwrap()).collect::<Vec<_>>();
        let source=String::from_utf8(raw).unwrap();
        assert_eq!(parse_seed(&source),want.parse::<i64>().ok(),"{source:?}");
    }
    let random_rows=std::fs::read_to_string(root.join("random.txt")).unwrap();
    assert_eq!(random_rows.lines().count(),987);
    let mut rng=WorldRandom::new(0);
    let mut group=None;
    for row in random_rows.lines(){
        let t=row.split_ascii_whitespace().collect::<Vec<_>>();
        let n=t[1].parse::<i64>().unwrap();
        if group!=Some((t[0],n)){
            group=Some((t[0],n));rng=WorldRandom::new(n);
        }
        let got=match t[0]{
            "long"=>rng.word() as i64,
            "bound"=>i64::from(rng.bounded(t[2].parse().unwrap())),
            "hash"=>WorldRandom::new(n).positional().named(t[2]).word() as i64,
            "pos"=>WorldRandom::new(n).positional().at([t[2].parse().unwrap(),64,t[3].parse().unwrap()]).word() as i64,
            _=>panic!("bad fixture {row}"),
        };
        assert_eq!(got,t.last().unwrap().parse::<i64>().unwrap(),"{row}");
    }
}

#[test]
#[ignore="uses the pinned Java 26.4.1 gradient-noise oracle"]
fn vanilla_perlin_gradient_sample_bits(){
    let root=std::path::PathBuf::from(std::env::var_os("MC_WORLDGEN_FIXTURE").unwrap());
    let rows=std::fs::read_to_string(root.join("perlin.txt")).unwrap();
    assert_eq!(rows.lines().count(),896);
    let mut last=None;
    let mut noise=PerlinNoise::new(&mut WorldRandom::new(0));
    for row in rows.lines(){
        let t=row.split_ascii_whitespace().collect::<Vec<_>>();
        let seed=t[0].parse::<i64>().unwrap();
        if last!=Some(seed){noise=PerlinNoise::new(&mut WorldRandom::new(seed));last=Some(seed);}
        let p=std::array::from_fn(|i|t[i+1].parse::<f64>().unwrap());
        assert_eq!(noise.sample(p).to_bits(),u32::from_str_radix(t[4],16).unwrap(),"{row}");
    }
}
pub struct PerlinNoise {
    offset:[f64;3],
    permutation:[u8;256],
}
const GRADIENTS:[[f32;3];16]=[
    [1.,1.,0.],[-1.,1.,0.],[1.,-1.,0.],[-1.,-1.,0.],
    [1.,0.,1.],[-1.,0.,1.],[1.,0.,-1.],[-1.,0.,-1.],
    [0.,1.,1.],[0.,-1.,1.],[0.,1.,-1.],[0.,-1.,-1.],
    [1.,1.,0.],[0.,-1.,1.],[-1.,1.,0.],[0.,-1.,-1.],
];

fn wrapped_coordinate(x:f64)->f64{
    let half=(16_777_216_f64).next_down();
    if x>=-half&&x<half {x} else {
        const PERIOD:f64=33_554_432.;
        x-((x/PERIOD+0.5).floor()*PERIOD)
    }
}
impl PerlinNoise{
    pub fn new(rng:&mut WorldRandom)->Self{
        Self::with_draws(rng,|rng|((rng.word()>>11) as f64)*(1./9_007_199_254_740_992.),WorldRandom::bounded)
    }
    fn with_draws<R>(rng:&mut R,unit:impl Fn(&mut R)->f64,bounded:impl Fn(&mut R,u32)->u32)->Self{
        let offset=std::array::from_fn(|_|unit(rng)*256.);
        let mut permutation=std::array::from_fn(|i|i as u8);
        for i in 0..256{permutation.swap(i,i+bounded(rng,(256-i) as u32) as usize);}
        Self{offset,permutation}
    }
    pub fn sample(&self,p:[f64;3])->f32{
        self.sample_with_smear(p,None)
    }
    fn sample_with_smear(&self,p:[f64;3],smear:Option<f64>)->f32{
        let q:[f64;3]=std::array::from_fn(|axis|wrapped_coordinate(p[axis])+self.offset[axis]);
        let cell=q.map(|v|v.floor() as i32);
        let [ix,iy,iz]=cell;
        let [x,frac_y,z]=std::array::from_fn(|i|q[i]-f64::from(cell[i]));
        let y=if let Some(scale)=smear.filter(|s|*s!=0.) {
            let limit=if p[1]>=0. && p[1]<frac_y {p[1]}else{frac_y};
            let steps=(limit/scale+f64::from(1e-7_f32)).floor();
            (frac_y-steps*scale) as f32
        }else{frac_y as f32};
        let (x,z)=(x as f32,z as f32);
        let perm=|n:i32|i32::from(self.permutation[(n&255) as usize]);
        let corner=|ox:i32,oy:i32,oz:i32|{
            let h=perm(perm(perm(ix+ox)+iy+oy)+iz+oz) & 15;
            let [a,b,c]=GRADIENTS[h as usize];
            a*(x-ox as f32)+b*(y-oy as f32)+c*(z-oz as f32)
        };
        let fade=|t:f32|t*t*t*(t*(t*6.-15.)+10.);
        let lerp=|t:f32,a:f32,b:f32|a+t*(b-a);
        let fx=fade(x);
        // The vertical offset changes gradient dots, not the smoothstep weight.
        let fy=fade(frac_y as f32);
        let layer=|dz|lerp(fy,lerp(fx,corner(0,0,dz),corner(1,0,dz)),lerp(fx,corner(0,1,dz),corner(1,1,dz)));
        lerp(fade(z),layer(0),layer(1))
    }
}


struct BlendedLayer {noise:PerlinNoise,frequency:f64,amplitude:f32,smear:f64}

/// Scalar old_blended_noise. Bulk fills use a separate execution path in Java.
pub(crate) struct BlendedNoise {
    low:Vec<BlendedLayer>, high:Vec<BlendedLayer>, blend:Vec<BlendedLayer>,
    scale:[f64;3], blend_scale:[f64;3],
}
impl BlendedNoise {
    pub(crate) fn new(seed:i64,legacy:bool,xz_scale:f64,y_scale:f64,xz_factor:f64,y_factor:f64,smear_multiplier:f64)->Self{
        let mut rng=if legacy {PerlinStream::Legacy(Legacy48::new(seed))}
            else{PerlinStream::Modern(WorldRandom::new(seed).positional().named("minecraft:terrain"))};
        let (xz,y)=(684.412*xz_scale,684.412*y_scale);
        let smear=y*smear_multiplier;
        let mut layers=|count:u32,smear:f64,weight:f64|{
            let mut frequency=1.;
            let mut gain=weight/f64::from((1u32<<count)-1);
            (0..count).map(|_|{
                let noise=PerlinNoise::with_draws(&mut rng,PerlinStream::unit_double,PerlinStream::bounded);
                let layer=BlendedLayer{noise,frequency,amplitude:gain as f32,smear:smear*frequency};
                frequency*=0.5;
                gain*=2.;
                layer
            }).collect()
        };
        let low=layers(16,smear,0.9999847412109375);
        let high=layers(16,smear,0.9999847412109375);
        let blend=layers(8,smear/y_factor,12.75);
        Self{low,high,blend,scale:[xz,y,xz],blend_scale:[xz/xz_factor,y/y_factor,xz/xz_factor]}
    }
    pub(crate) fn sample(&self,p:[i32;3])->f32{
        let stack=|layers:&[BlendedLayer],scale:[f64;3]|{
            let coords:[f64;3]=std::array::from_fn(|i|f64::from(p[i])*scale[i]);
            layers.iter().fold(0.,|sum,layer|{
                sum+layer.amplitude*layer.noise.sample_with_smear(coords.map(|x|x*layer.frequency),Some(layer.smear))
            })
        };
        let t=(stack(&self.blend,self.blend_scale)+0.5).clamp(0.,1.);
        if t==0.{stack(&self.low,self.scale)}else if t==1.{stack(&self.high,self.scale)}else{
            let a=stack(&self.low,self.scale);
            let b=stack(&self.high,self.scale);
            a+t*(b-a)
        }
    }
}

#[test]
#[ignore="uses the pinned Java 26.4.1 named-noise oracle and original assets"]
fn all_named_noise_samplers_match_original_bits(){
    let path=std::env::var_os("MC_JAR").unwrap();
    let defs=NoiseRegistry::open(std::path::Path::new(&path)).unwrap();
    let rows=std::fs::read_to_string(std::env::var_os("MC_NAMED_NOISE").unwrap()).unwrap();
    let mut keys=std::collections::BTreeSet::new();
    let mut group=None;
    let mut noise=None;
    for row in rows.lines() {
        let f=row.split_ascii_whitespace().collect::<Vec<_>>();
        let name=f[0];
        let seed=f[1].parse::<i64>().unwrap();
        keys.insert(name);
        if group!=Some((name,seed)) {
            noise=Some(defs.named(seed,name).unwrap());
            group=Some((name,seed));
        }
        let p=std::array::from_fn(|i|f[i+2].parse::<f64>().unwrap());
        assert_eq!(noise.as_ref().unwrap().sample(p).to_bits(),u32::from_str_radix(f[5],16).unwrap(),"{row}");
    }
    assert_eq!(rows.lines().count(),65*7*16);
    assert_eq!(keys.len(),defs.len());
    assert_eq!(keys.len(),65);
    assert!(defs.named(0,"minecraft:missing").is_err());
}
const NOISE_PREFIX:&str="data/minecraft/worldgen/noise/";
const FLAT_PREFIX:&str="data/minecraft/worldgen/flat_level_generator_preset/";
type JsonRegistry=std::collections::BTreeMap<String,serde_json::Value>;

pub(crate) fn jar_registry(path:&std::path::Path,prefix:&str)->anyhow::Result<JsonRegistry>{
    use std::io::Read;
    let mut jar=zip::ZipArchive::new(std::fs::File::open(path)?)?;
    let paths=jar.file_names().filter_map(|s|s.strip_prefix(prefix)?.strip_suffix(".json").map(str::to_owned))
        .collect::<Vec<_>>();
    anyhow::ensure!(!paths.is_empty()&&paths.len()<=1024,"Missing or oversized worldgen registry");
    let mut result=JsonRegistry::new();
    for id in paths {
        anyhow::ensure!(!id.is_empty() && id.split('/').all(|segment|
            !segment.is_empty() && segment.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||matches!(c,b'_'|b'-'))),
            "Invalid vanilla worldgen resource identifier");
        let mut bytes=Vec::new();
        jar.by_name(&format!("{prefix}{id}.json"))?.take(65_537).read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len()<=65_536,"Oversized worldgen resource");
        anyhow::ensure!(result.insert(format!("minecraft:{id}"),serde_json::from_slice(&bytes)?).is_none(),"Duplicate worldgen resource");
    }
    Ok(result)
}

#[derive(Clone,Copy,PartialEq,Eq)]
enum Normalization {Enabled,Disabled,Legacy}
struct NoiseParameters {base_octave:i32,amplitude:f64,count:usize,modifiers:Vec<f64>,normalization:Normalization}
struct NoiseLayer {noise:PerlinNoise,frequency:f64,amplitude:f32}
pub struct NormalNoise {layers:Vec<NoiseLayer>}
pub struct NoiseRegistry {defs:std::collections::BTreeMap<String,NoiseParameters>}

impl NoiseParameters {
    fn parse(v:&serde_json::Value)->anyhow::Result<Self>{
        use anyhow::Context;
        let base_octave=v["base_octave"].as_i64().filter(|n|(-32..=32).contains(n)).context("Invalid base octave")? as i32;
        let amplitude=if v["base_amplitude"].is_null(){1.}else{
            v["base_amplitude"].as_f64().filter(|x|(0.0..=1_000_000.0).contains(x)).context("Invalid base amplitude")?
        };
        let count=if v["octave_count"].is_null(){1}else{
            v["octave_count"].as_u64().filter(|n|(1..=32).contains(n)).context("Invalid octave count")? as usize
        };
        let mut modifiers=Vec::new();
        if !v["amplitude_modifiers"].is_null(){
            let list=v["amplitude_modifiers"].as_array().context("Invalid amplitude modifiers")?;
            anyhow::ensure!(list.is_empty()||list.len()==count,"Wrong number of amplitude modifiers");
            modifiers=list.iter().map(|n|n.as_f64().filter(|v|v.is_finite()&&v.abs()<=1_000_000.)
                .context("Invalid amplitude modifier")).collect::<anyhow::Result<_>>()?;
        }
        let normalization=match v["normalize"].as_str(){
            None if v["normalize"].is_null()=>Normalization::Enabled,
            Some("enabled")=>Normalization::Enabled,
            Some("disabled")=>Normalization::Disabled,
            Some("legacy")=>Normalization::Legacy,
            _=>anyhow::bail!("Unsupported noise normalization"),
        };
        Ok(Self{base_octave,amplitude,count,modifiers,normalization})
    }

    fn layers(&self)->Vec<(i32,f64,f64)>{
        let mut rate=2_f64.powi(self.base_octave);
        let mut gain=self.amplitude;
        if self.normalization!=Normalization::Disabled{
            let n=self.count as i32;
            gain*=0.5_f64.powi(1-n)/(0.5_f64.powi(-n)-1.);
        }
        let mut out=Vec::with_capacity(self.count);
        for i in 0..self.count{
            let m=self.modifiers.get(i).copied().unwrap_or(1.);
            if m!=0. {out.push((self.base_octave+i as i32,rate,m*gain));}
            rate*=2.;
            gain*=0.5;
        }
        out
    }
    fn create(&self,rng:&mut WorldRandom)->NormalNoise{
        let a=rng.positional();
        let b=rng.positional();
        let params=self.layers();
        let mut sum:f64=0.;
        let mut err:f64=0.;
        let mut variance:f64=0.;
        for &(_,_,gain) in &params{
            let abs=gain.abs();
            // The original uses a compensated DoubleStream.sum for gains.
            let adjusted=abs-err;
            let next=sum+adjusted;
            err=(next-sum)-adjusted;
            sum=next;
            let sd=0.2702247831245211*abs;
            variance+=sd*sd;
        }
        let deviation=variance.sqrt()*2_f64.sqrt();
        let factor=if deviation==0.{0.}else if self.normalization==Normalization::Legacy{
            let min=params.first().unwrap().0;
            let max=params.last().unwrap().0;
            self.amplitude*0.5*(1./3.)/(0.1*(1.+1./f64::from(max-min+1)))
        }else{((sum-err)*(1./3.))/deviation};
        let mut layers=Vec::with_capacity(params.len()*2);
        for (octave,frequency,gain) in params{
            let name=format!("octave_{octave}");
            let amplitude=(gain*factor) as f32;
            layers.push(NoiseLayer{noise:PerlinNoise::new(&mut a.named(&name)),frequency,amplitude});
            layers.push(NoiseLayer{noise:PerlinNoise::new(&mut b.named(&name)),frequency:frequency*1.0181268882175227,amplitude});
        }
        NormalNoise{layers}
    }
}
impl NoiseRegistry {
    pub fn open(path:&std::path::Path)->anyhow::Result<Self>{
        let defs=jar_registry(path,NOISE_PREFIX)?.into_iter().map(|(id,value)|{
            Ok((id,NoiseParameters::parse(&value)?))
        }).collect::<anyhow::Result<_>>()?;
        Ok(Self{defs})
    }
    pub fn named(&self,seed:i64,id:&str)->anyhow::Result<NormalNoise>{
        use anyhow::Context;
        let config=self.defs.get(id).with_context(||format!("Missing noise {id}"))?;
        Ok(config.create(&mut WorldRandom::new(seed).positional().named(id)))
    }
    pub fn len(&self)->usize{self.defs.len()}
}
impl NormalNoise{
    pub fn sample(&self,p:[f64;3])->f32{
        self.layers.iter().fold(0.,|sum,layer|sum+layer.amplitude*layer.noise.sample(p.map(|v|v*layer.frequency)))
    }
}

pub struct FlatPreset {
    pub biome:String,
    pub layers:Vec<u32>,
}
pub fn flat_presets_from_jar(path:&std::path::Path)->anyhow::Result<std::collections::BTreeMap<String,FlatPreset>>{
    use anyhow::Context;
    jar_registry(path,FLAT_PREFIX)?.into_iter().map(|(id,v)|{
        let settings=&v["settings"];
        let biome=settings["biome"].as_str().context("Flat preset missing biome")?.to_owned();
        let rows=settings["layers"].as_array().context("Flat preset missing layers")?;
        anyhow::ensure!(rows.len()<=4064,"Too many flat layers");
        let mut layers=Vec::new();
        for row in rows{
            let block=row["block"].as_str().context("Missing flat layer block")?;
            let n=row["height"].as_u64().filter(|n|*n<=4064).context("Invalid flat layer height")? as usize;
            anyhow::ensure!(layers.len()+n<=4064,"Flat layers exceed Java world height limit");
            let id=crate::java_save::default_vanilla_block_id(block)?;
            layers.resize(layers.len()+n,id);
        }
        Ok((id,FlatPreset{biome,layers}))
    }).collect()
}

#[test]
#[ignore="uses the pinned Java FlatLevelGeneratorSettings oracle"]
fn all_flat_preset_layers_match_original(){
    let path=std::env::var_os("MC_JAR").unwrap();
    let defs=flat_presets_from_jar(std::path::Path::new(&path)).unwrap();
    let rows=std::fs::read_to_string(std::env::var_os("MC_FLAT_PRESETS").unwrap()).unwrap();
    let mut lines=rows.lines();
    assert_eq!(lines.next(),Some("max 4064"));
    let mut count=0;
    for row in lines {
        let mut f=row.split_ascii_whitespace();
        let name=f.next().unwrap();
        let p=&defs[name];
        assert_eq!(p.biome,f.next().unwrap(),"{name}");
        let expected=f.map(|n|n.parse::<u32>().unwrap()).collect::<Vec<_>>();
        assert_eq!(p.layers,expected,"{name}");
        count+=1;
    }
    assert_eq!(count,9);
    assert_eq!(defs.len(),9);
}

#[test]
#[ignore="uses the pinned Java smeared-Perlin oracle"]
fn vanilla_smeared_perlin_matches_original_bits(){
    let rows=std::fs::read_to_string(std::env::var_os("MC_SMEARED_PERLIN_FIXTURE").unwrap()).unwrap();
    let mut group=None;
    let mut sampler=None;
    for row in rows.lines(){
        let f=row.split_ascii_whitespace().collect::<Vec<_>>();
        let [tag,mode,seed,smear,x,y,z,want]=f[..] else{panic!("Invalid oracle row: {row}")};
        assert_eq!(tag,"MC_SMEARED_PERLIN");
        let seed=seed.parse::<i64>().unwrap();
        if group!=Some((mode,seed)){
            let mut rng=match mode{
                "legacy"=>PerlinStream::Legacy(Legacy48::new(seed)),
                "xoroshiro"=>PerlinStream::Modern(WorldRandom::new(seed)),
                _=>panic!("Unknown oracle stream: {mode}"),
            };
            sampler=Some(PerlinNoise::with_draws(&mut rng,PerlinStream::unit_double,PerlinStream::bounded));
            group=Some((mode,seed));
        }
        let [smear,x,y,z]=[smear,x,y,z].map(|s|f64::from_bits(u64::from_str_radix(s,16).unwrap()));
        let got=sampler.as_ref().unwrap().sample_with_smear([x,y,z],Some(smear)).to_bits();
        assert_eq!(got,u32::from_str_radix(want,16).unwrap(),"{row}; Rust {got:08x}");
    }
    assert_eq!(rows.lines().count(),5782);
}

#[path="horizon_simplex.rs"]
pub(crate) mod horizon_simplex;

#[path="horizon_worldgen_random.rs"]
pub(crate) mod horizon_worldgen_random;
