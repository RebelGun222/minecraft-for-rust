//! Fresh-terrain scalar density for the independently verified density graph nodes.
//! This does not emulate interpolation at chunk-cell scale or generate terrain.
use std::{collections::{BTreeMap,BTreeSet},path::Path,sync::Arc};
use anyhow::{Context,Result,bail,ensure};
use serde_json::Value;
use crate::worldgen::{BlendedNoise,NormalNoise,NoiseRegistry,jar_registry};
use crate::density_upscale::{UpscaleAxis,UpscaleMode,sample_upscale};

type Expr=Arc<Node>;
enum Node {
    Const(f32),
    Gradient {axis:usize,from:i32,to:i32,start:f32,step:f32},
    Noise {noise:Arc<NormalNoise>,xz:f64,y:f64,offset:[Option<Expr>;3]},
    Shift(Arc<NormalNoise>,bool),
    OldBlended(BlendedNoise),
    Unary(&'static str,Expr),
    Binary(&'static str,Expr,Expr),
    Clamp(Expr,f32,f32),
    Lerp(Expr,Expr,Expr),
    Spline(Expr,Vec<SplinePoint>),
    Range(Expr,f32,f32,Expr,Expr),
    Interval(Expr,Vec<f32>,Vec<Expr>),
    TopSurface{density:Expr,upper:Expr,lower:i32,cell:i32},
    Upscale([UpscaleAxis;3],Expr),
}
struct SplinePoint {location:f32,derivative:f32,value:Expr}
fn lerp(t:f32,a:f32,b:f32)->f32{a+t*(b-a)}
fn extend(point:&SplinePoint,x:f32,p:[i32;3])->f32{
    let y=point.value.sample(p);
    if point.derivative==0.{y}else{y+point.derivative*(x-point.location)}
}
fn sample_spline(points:&[SplinePoint],x:f32,p:[i32;3])->f32{
    if x.is_nan(){return f32::NAN}
    let first=&points[0];
    let last=points.last().unwrap();
    if x<=first.location{return extend(first,x,p)}
    if x>=last.location{return extend(last,x,p)}
    let i=points.partition_point(|knot|knot.location<=x);
    let [a,b]=[&points[i-1],&points[i]];
    let y0=a.value.sample(p);
    let y1=b.value.sample(p);
    let dx=b.location-a.location;
    let dy=y1-y0;
    let t=(x-a.location)/dx;
    let u=a.derivative*dx-dy;
    let v=-b.derivative*dx+dy;
    // Keep the original f32 operation order; do not fuse multiply-adds.
    lerp(t,y0,y1)+(t*(1.-t))*lerp(t,u,v)
}
impl Node {
    fn sample(&self,p:[i32;3])->f32{
        match self {
            Self::Const(n)=>*n,
            Self::Gradient{axis,from,to,start,step}=>{
                let x=p[*axis].clamp((*from).min(*to),(*from).max(*to));
                *start+(x-*from) as f32 * *step
            }
            Self::Noise{noise,xz,y,offset}=>{
                let scale=[*xz,*y,*xz];
                let coords=std::array::from_fn(|i|f64::from(p[i])*scale[i]+offset[i].as_ref().map_or(0.,|s|f64::from(s.sample(p))));
                noise.sample(coords)
            }
            Self::Shift(noise,swapped)=>{
                let [x,_,z]=p.map(|n|f64::from(n)*0.25);
                if *swapped{noise.sample([z,x,0.])*4.}else{noise.sample([x,0.,z])*4.}
            }
            Self::OldBlended(noise)=>noise.sample(p),
            Self::Unary(op,input)=>{
                let v=input.sample(p);
                match *op{
                    "abs"=>v.abs(),"square"=>v*v,"cube"=>v*v*v,"negate"=>-v,
                    "squeeze"=>{let v=v.clamp(-1.,1.); v/2.-(v*v*v)/24.},
                    "half_negative"=>if v>0.{v}else{v*0.5},
                    "quarter_negative"=>if v>0.{v}else{v*0.25},
                    _=>unreachable!(),
                }
            }
            Self::Binary(op,left,right)=>{
                let a=left.sample(p);
                if *op=="div" && a==0. && !matches!(left.as_ref(),Self::Const(_)){return 0.}
                let b=right.sample(p);
                match *op{
                    "add"=>a+b,"sub"=>a-b,"mul"=>a*b,"div"=>a/b,
                    "min"=>a.min(b),"max"=>a.max(b),_=>unreachable!(),
                }
            }
            Self::Clamp(input,low,high)=>input.sample(p).clamp(*low,*high),
            Self::Lerp(alpha,a,b)=>{
                let t=alpha.sample(p);
                if t==0.{a.sample(p)}else if t==1.{b.sample(p)}else{lerp(t,a.sample(p),b.sample(p))}
            }
            Self::Spline(coordinate,points)=>sample_spline(points,coordinate.sample(p),p),
            Self::Range(value,min,max,inside,outside)=>{
                let v=value.sample(p);
                if v>=*min&&v<*max{inside.sample(p)}else{outside.sample(p)}
            }
            Self::Interval(input,thresholds,choices)=>{
                let value=input.sample(p);
                let idx=if value.is_nan(){thresholds.len()}else{thresholds.partition_point(|&t|t<=value)};
                choices[idx].sample(p)
            }
            Self::TopSurface{density,upper,lower,cell}=>{
                let mut y=((upper.sample(p)/(*cell as f32)).floor() as i32).wrapping_mul(*cell);
                while y>*lower{
                    if density.sample([p[0],y,p[2]])>0.{return y as f32;}
                    let Some(next)=y.checked_sub(*cell) else{break};
                    y=next;
                }
                *lower as f32
            }
            Self::Upscale(axes,input)=>sample_upscale(*axes,p,|q|input.sample(q)),
        }
    }
}

pub struct ScalarDensity {
    definitions:BTreeMap<String,Value>,
    noise_registry:NoiseRegistry,
    noise:BTreeMap<String,Arc<NormalNoise>>,
    compiled:BTreeMap<String,Expr>,
    active:BTreeSet<String>,
    seed:i64,
    legacy_terrain:bool,
}

impl ScalarDensity {
    /// Only for fresh terrain, with no neighboring old-terrain blending.
    pub fn open(path:&Path,seed:i64)->Result<Self>{
        Self::open_for_settings(path,seed,"overworld")
    }
    pub fn open_for_settings(path:&Path,seed:i64,settings:&str)->Result<Self>{
        let id=format!("minecraft:{settings}");
        let configs=jar_registry(path,"data/minecraft/worldgen/noise_settings/")?;
        let legacy_terrain=configs.get(&id).with_context(||format!("Unknown noise settings {id}"))?
            ["legacy_random_source"].as_bool().context("Missing legacy_random_source")?;
        Ok(Self{definitions:jar_registry(path,"data/minecraft/worldgen/density_function/")?,
            noise_registry:NoiseRegistry::open(path)?,noise:BTreeMap::new(),compiled:BTreeMap::new(),
            active:BTreeSet::new(),seed,legacy_terrain})
    }
    pub fn sample(&mut self,id:&str,p:[i32;3])->Result<f32>{
        Ok(self.compile_named(id,0)?.sample(p))
    }
    fn compile_named(&mut self,id:&str,depth:usize)->Result<Expr>{
        if let Some(node)=self.compiled.get(id){return Ok(node.clone())}
        let def=self.definitions.get(id).with_context(||format!("Unknown density function {id}"))?.clone();
        ensure!(self.active.insert(id.to_owned()),"Cyclic density reference {id}");
        let got=self.compile(&def,depth+1).with_context(||format!("While reading {id}"));
        self.active.remove(id);
        let got=got?;
        self.compiled.insert(id.to_owned(),got.clone());
        Ok(got)
    }
    fn noise(&mut self,id:&str)->Result<Arc<NormalNoise>>{
        ensure!(!self.legacy_terrain,"Named noise outside the modern terrain context is not ported");
        if let Some(s)=self.noise.get(id){return Ok(s.clone())}
        let s=Arc::new(self.noise_registry.named(self.seed,id)?);
        self.noise.insert(id.to_owned(),s.clone());
        Ok(s)
    }
    fn spline(&mut self,v:&Value,depth:usize)->Result<Expr>{
        ensure!(depth<64,"Spline nesting limit");
        if let Some(n)=v.as_f64(){return Ok(Arc::new(Node::Const(checked_f32(n)?)))}
        let coordinate=self.compile(&v["coordinate"],depth+1)?;
        let rows=v["points"].as_array().context("Missing spline knots")?;
        ensure!((1..=256).contains(&rows.len()),"Invalid spline knot count");
        let mut points=Vec::<SplinePoint>::with_capacity(rows.len());
        for row in rows{
            let location=checked_f32(row["location"].as_f64().context("Missing spline location")?)?;
            let derivative=checked_f32(row["derivative"].as_f64().context("Missing spline derivative")?)?;
            ensure!(points.last().is_none_or(|k|k.location<location),"Spline knots must be strictly ordered");
            let value=self.spline(&row["value"],depth+1)?;
            points.push(SplinePoint{location,derivative,value});
        }
        Ok(Arc::new(Node::Spline(coordinate,points)))
    }
    fn compile(&mut self,v:&Value,depth:usize)->Result<Expr>{
        ensure!(depth<64,"Density graph nesting limit");
        if let Some(n)=v.as_f64() {return Ok(Arc::new(Node::Const(checked_f32(n)?)))}
        if let Some(id)=v.as_str(){return self.compile_named(id,depth)}
        let kind=v["type"].as_str().and_then(|s|s.strip_prefix("minecraft:")).context("Missing density type")?;
        let n=|key:&str|v[key].as_f64().filter(|n|n.is_finite()).with_context(||format!("Missing or invalid {key}"));
        let i=|key:&str|v[key].as_i64().and_then(|n|i32::try_from(n).ok()).with_context(||format!("Missing or invalid {key}"));
        let input=|this:&mut Self,key:&str|this.compile(&v[key],depth+1);
        let node=match kind {
            // The oracle uses EMPTY_UNCACHED and block-coordinate sampling.
            "cache"=>return input(self,"input"),
            "spline"=>return self.spline(&v["spline"],depth+1),
            "lerp"=>Node::Lerp(input(self,"alpha")?,input(self,"first")?,input(self,"second")?),
            "range_choice"=>Node::Range(input(self,"input")?,checked_f32(n("min_inclusive")?)?,
                checked_f32(n("max_exclusive")?)?,input(self,"when_in_range")?,input(self,"when_out_of_range")?),
            "find_top_surface"=>{
                let cell=i("cell_height")?;
                let lower=i("lower_bound")?;
                ensure!(cell>0,"Invalid height-search stride");
                Node::TopSurface{density:input(self,"density")?,upper:input(self,"upper_bound")?,lower,cell}
            }
            "upscale"=>{
                let axis=|k:&str|->Result<UpscaleAxis>{
                    let item=&v[k];
                    let mode=item["mode"].as_str().and_then(UpscaleMode::from_name).context("Unsupported interpolation mode")?;
                    let size=item["cell_size"].as_i64().and_then(|n|i32::try_from(n).ok()).context("Invalid interpolation cell size")?;
                    UpscaleAxis::new(size,mode).context("Interpolation cell out of range")
                };
                Node::Upscale([axis("x")?,axis("y")?,axis("z")?],input(self,"input")?)
            }
            "interval_select"=>{
                let thresholds=v["thresholds"].as_array().context("Missing density thresholds")?;
                let choices=v["functions"].as_array().context("Missing density intervals")?;
                ensure!(thresholds.len()<=256 && choices.len()==thresholds.len()+1,"Invalid density intervals");
                let thresholds=thresholds.iter().map(|t|checked_f32(t.as_f64().context("Invalid density threshold")?))
                    .collect::<Result<Vec<_>>>()?;
                ensure!(thresholds.windows(2).all(|p|!p[0].total_cmp(&p[1]).is_gt()),"Density thresholds must be ordered");
                let choices=choices.iter().map(|choice|self.compile(choice,depth+1)).collect::<Result<_>>()?;
                Node::Interval(input(self,"input")?,thresholds,choices)
            }
            // EMPTY_UNCACHED has no old terrain or neighboring structure pieces.
            "blend_density"=>return input(self,"input"),
            "blend_alpha"=>Node::Const(1.),
            "blend_offset"|"beardifier"=>Node::Const(0.),
            "gradient"=>{
                let axis=match v["axis"].as_str(){Some("x")=>0,Some("y")=>1,Some("z")=>2,_=>bail!("Unsupported gradient axis")};
                ensure!(v["mode"].is_null()||v["mode"].as_str()==Some("clamp"),"Unsupported gradient mode");
                let (from,to)=(i("from_coordinate")?,i("to_coordinate")?);
                let dx=to.checked_sub(from).filter(|n|*n!=0).context("Invalid gradient extent")?;
                let start=checked_f32(n("from_value")?)?;
                let end=checked_f32(n("to_value")?)?;
                Node::Gradient{axis,from,to,start,step:(end-start)/(dx as f32)}
            }
            "old_blended_noise"=>{
                let bounded=|key:&str|->Result<f64>{
                    let v=n(key)?;
                    ensure!((0.001..=1000.).contains(&v),"Invalid blended noise field {key}");
                    Ok(v)
                };
                Node::OldBlended(BlendedNoise::new(self.seed,self.legacy_terrain,bounded("xz_scale")?,
                    bounded("y_scale")?,bounded("xz_factor")?,bounded("y_factor")?,bounded("smear_scale_multiplier")?))
            }
            "shift_a"|"shift_b"|"noise"=>{
                let noise=self.noise(v["noise"].as_str().context("Unsupported inline noise definition")?)?;
                if kind!="noise"{Node::Shift(noise,kind=="shift_b")}
                else{
                    let mut offset=[None,None,None];
                    for (o,key) in offset.iter_mut().zip(["shift_x","shift_y","shift_z"]){
                        if !v[key].is_null(){*o=Some(input(self,key)?);}
                    }
                    Node::Noise{noise,xz:n("xz_scale")?,y:n("y_scale")?,offset}
                }
            }
            "abs"|"square"|"cube"|"negate"|"squeeze"|"half_negative"|"quarter_negative"=>{
                let k=["abs","square","cube","negate","squeeze","half_negative","quarter_negative"].into_iter().find(|&s|s==kind).unwrap();
                Node::Unary(k,input(self,"input")?)
            }
            "add"|"sub"|"mul"|"div"|"min"|"max"=>{
                let k=["add","sub","mul","div","min","max"].into_iter().find(|&s|s==kind).unwrap();
                Node::Binary(k,input(self,"left")?,input(self,"right")?)
            }
            "clamp"=>{
                let (low,high)=(checked_f32(n("min")?)?,checked_f32(n("max")?)?);
                ensure!(low<=high,"Invalid clamp extent");
                Node::Clamp(input(self,"input")?,low,high)
            }
            _=>bail!("Density node not ported: {kind}"),
        };
        Ok(Arc::new(node))
    }
}
fn checked_f32(n:f64)->Result<f32>{
    let f=n as f32;
    ensure!(f.is_finite(),"Invalid scalar density constant");
    Ok(f)
}

#[test]
#[ignore="uses original Java 26.4.1 scalar density samples"]
fn climate_and_common_density_functions_match_original_bits(){
    let path=std::env::var_os("MC_JAR").unwrap();
    let rows=std::fs::read_to_string(std::env::var_os("MC_SCALAR_DENSITY").unwrap()).unwrap();
    let mut group=None;
    let mut sampler=None;
    let mut names=BTreeSet::new();
    for row in rows.lines(){
        let f=row.split_ascii_whitespace().collect::<Vec<_>>();
        let seed=f[0].parse::<i64>().unwrap();
        if group!=Some(seed){sampler=Some(ScalarDensity::open(Path::new(&path),seed).unwrap());group=Some(seed);}
        let id=f[1];
        names.insert(id);
        let p=std::array::from_fn(|i|f[i+2].parse::<i32>().unwrap());
        let want=u32::from_str_radix(f[5],16).unwrap();
        assert_eq!(sampler.as_mut().unwrap().sample(id,p).unwrap().to_bits(),want,"{row}");
    }
    assert_eq!(rows.lines().count(),15680);
    assert_eq!(names.len(),35);
}

#[test]
fn spline_knots_and_extrapolation_are_stable(){
    let a=SplinePoint{location: -1.,derivative:2.,value:Arc::new(Node::Const(1.))};
    let b=SplinePoint{location:1.,derivative:0.,value:Arc::new(Node::Const(3.))};
    let points=[a,b];
    for (x,y) in [(-2.,-1.),(-1.,1.),(0.,2.5),(1.,3.),(2.,3.),(f32::INFINITY,3.)]{
        assert_eq!(sample_spline(&points,x,[0;3]),y);
    }
    assert!(sample_spline(&points,f32::NAN,[0;3]).is_nan());
}

#[test]
#[ignore="uses the pinned Java old-blended-noise oracle"]
fn legacy_blended_density_matches_original_bits(){
    let path=std::env::var_os("MC_JAR").unwrap();
    let rows=std::fs::read_to_string(std::env::var_os("MC_OLD_BLEND_FIXTURE").unwrap()).unwrap();
    let mut group=None;
    let mut sampler=None;
    let mut counts=BTreeMap::new();
    for row in rows.lines(){
        let f=row.split_ascii_whitespace().collect::<Vec<_>>();
        let [tag,dimension,seed,x,y,z,want]=f[..] else{panic!("Invalid oracle row: {row}")};
        assert_eq!(tag,"MC_OLD_BLEND");
        let seed=seed.parse::<i64>().unwrap();
        if group!=Some((dimension,seed)){
            sampler=Some(ScalarDensity::open_for_settings(Path::new(&path),seed,dimension).unwrap());
            group=Some((dimension,seed));
        }
        let p=[x,y,z].map(|s|s.parse::<i32>().unwrap());
        let id=format!("minecraft:{dimension}/base_3d_noise");
        let got=sampler.as_mut().unwrap().sample(&id,p).unwrap().to_bits();
        assert_eq!(got,u32::from_str_radix(want,16).unwrap(),"{row}; Rust {got:08x}");
        *counts.entry(dimension).or_insert(0)+=1;
    }
    assert_eq!(counts,BTreeMap::from([("end",1022),("nether",1022),("overworld",1022)]));
}

#[test]
#[ignore="uses the pinned Java final-density oracle"]
fn final_density_and_caves_match_original_uncached_bits(){
    compare_uncached_density("MC_FINAL_DENSITY_FIXTURE", &[
        "minecraft:overworld/final_density","minecraft:overworld_amplified/final_density",
        "minecraft:overworld_large_biomes/final_density","minecraft:overworld/caves/entrances",
        "minecraft:overworld/caves/spaghetti_2d",
    ]);
}

#[test]
#[ignore="uses the pinned Java preliminary surface oracle"]
fn preliminary_and_chunk_surface_match_original_uncached_bits(){
    compare_uncached_density("MC_SURFACE_DENSITY_FIXTURE", &[
        "minecraft:overworld/preliminary_surface_level","minecraft:overworld/chunk_surface_level",
        "minecraft:overworld_amplified/preliminary_surface_level","minecraft:overworld_amplified/chunk_surface_level",
        "minecraft:overworld_large_biomes/preliminary_surface_level","minecraft:overworld_large_biomes/chunk_surface_level",
    ]);
}

#[cfg(test)]
fn compare_uncached_density(var:&str,names:&[&str]){
    let path=std::env::var_os("MC_JAR").unwrap();
    let rows=std::fs::read_to_string(std::env::var_os(var).unwrap()).unwrap();
    let mut group=None;
    let mut sampler=None;
    let mut counts=BTreeMap::new();
    for row in rows.lines(){
        let f=row.split_ascii_whitespace().collect::<Vec<_>>();
        let [tag,preset,id,seed,x,y,z,want]=f[..] else{panic!("Invalid oracle row: {row}")};
        assert_eq!(tag,"MC_FINAL_DENSITY");
        let seed=seed.parse::<i64>().unwrap();
        if group!=Some((preset,seed)){
            sampler=Some(ScalarDensity::open_for_settings(Path::new(&path),seed,preset).unwrap());
            group=Some((preset,seed));
        }
        let p=[x,y,z].map(|s|s.parse::<i32>().unwrap());
        let got=sampler.as_mut().unwrap().sample(id,p).unwrap_or_else(|e|panic!("{row}: {e:#}")).to_bits();
        assert_eq!(got,u32::from_str_radix(want,16).unwrap(),"{row}; Rust {got:08x}");
        *counts.entry(id).or_insert(0_u32)+=1;
    }
    for id in names{assert_eq!(counts.remove(id),Some(896),"{id}");}
    assert!(counts.is_empty());
}

#[test]
#[ignore="uses the pinned Java pre-aquifer column buffers"]
fn base_column_density_signs_match_before_aquifers(){
    let path=std::env::var_os("MC_JAR").unwrap();
    let rows=std::fs::read_to_string(std::env::var_os("MC_COLUMN_DENSITY_FIXTURE").unwrap()).unwrap();
    let mut group=None;
    let mut sampler=None;
    let mut columns=BTreeMap::<(i64,i32,i32),BTreeSet<i32>>::new();
    let (mut positive,mut affected,mut different_bits)=(0,0,0);
    for row in rows.lines(){
        let f=row.split_ascii_whitespace().collect::<Vec<_>>();
        let [tag,seed,x,y,z,bulk,scalar,solid]=f[..] else{panic!("Invalid oracle row: {row}")};
        assert_eq!(tag,"MC_BULK_DENSITY_ROW");
        let seed=seed.parse::<i64>().unwrap();
        let p=[x,y,z].map(|s|s.parse::<i32>().unwrap());
        assert!((-64..320).contains(&p[1]));
        assert!(columns.entry((seed,p[0],p[2])).or_default().insert(p[1]),"Duplicate oracle row {row}");
        if group!=Some(seed){
            sampler=Some(ScalarDensity::open(Path::new(&path),seed).unwrap());
            group=Some(seed);
        }
        let got=sampler.as_mut().unwrap().sample("minecraft:overworld/final_density",p).unwrap();
        let [bulk,scalar]=[bulk,scalar].map(|s|u32::from_str_radix(s,16).unwrap());
        let solid=match solid{"0"=>false,"1"=>true,_=>panic!("Invalid solid flag {row}")};
        assert_eq!(got.to_bits(),scalar,"Wrong Rust scalar: {row}");
        assert_eq!(got>0.,f32::from_bits(bulk)>0.,"Wrong bulk occupancy sign: {row}");
        positive+=usize::from(got>0.);
        affected+=usize::from(solid!=(got>0.));
        different_bits+=usize::from(bulk!=scalar);
    }
    assert_eq!(columns.len(),56);
    assert!(columns.values().all(|ys|ys.len()==384));
    assert_eq!((positive,affected,different_bits),(7019,15,1935));
}

#[test]
#[ignore="uses the pinned Java 26.4.1 original-column fingerprints"]
fn mit_horizon_aquifers_match_original_block_columns(){
    use crate::aquifer::{ColumnGenerator,SamplerFn,Substance};
    use sha2::{Digest,Sha256};
    let jar=std::env::var_os("MC_JAR").unwrap();
    let jar=Path::new(&jar);
    let config=jar_registry(jar,"data/minecraft/worldgen/noise_settings/").unwrap();
    let config=&config["minecraft:overworld"];
    let rows=include_str!("../tests/fixtures/26.4.1-overworld-base-columns.txt");
    let [min_y,height,sea]=[&config["noise"]["min_y"],&config["noise"]["height"],&config["sea_level"]]
        .map(|n|i32::try_from(n.as_i64().unwrap()).unwrap());
    let mut group=None;
    let mut generator=None;
    let (mut solids,mut blocks)=(0,0);
    for row in rows.lines(){
        let f:Vec<_>=row.split_ascii_whitespace().collect();
        let seed=f[0].parse::<i64>().unwrap();
        let [x,z,top]=[f[1],f[2],f[3]].map(|s|s.parse::<i32>().unwrap());
        if group!=Some(seed){
            let mut compiler=ScalarDensity::open(jar,seed).unwrap();
            let bind=|expr:Expr|->SamplerFn{Arc::new(move |p|expr.sample(p))};
            let fields=["barrier","fluid_level_floodedness","fluid_level_spread","lava","exclusion","surface_level"]
                .map(|k|bind(compiler.compile(&config["aquifers"][k],0).unwrap()));
            let density=bind(compiler.compile(&config["noise_router"]["final_density"],0).unwrap());
            generator=Some(ColumnGenerator::new(seed,min_y,height,sea,[0,89,105],fields,density).unwrap());
            group=Some(seed);
        }
        let column=generator.as_ref().unwrap().sample(x,z).unwrap();
        let mut hash=Sha256::new();
        let mut actual_top=None;
        for (i,block) in column.into_iter().enumerate(){
            let id=match block{
                Substance::Solid=>{solids+=1;-1},
                Substance::State(id)=>id as i32,
            };
            if id!=0{actual_top=Some(min_y+i as i32);}
            hash.update(id.to_be_bytes());
            blocks+=1;
        }
        assert_eq!(actual_top,Some(top),"{row}");
        assert_eq!(format!("{:x}",hash.finalize()),f[4],"{row}");
    }
    assert_eq!((blocks,solids),(21504,7034));
}
