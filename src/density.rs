//! Scalar sampler for the shared, independently verified density graph nodes.
//! This does not emulate interpolation at chunk-cell scale or generate terrain.
use std::{collections::{BTreeMap,BTreeSet},path::Path,sync::Arc};
use anyhow::{Context,Result,bail,ensure};
use serde_json::Value;
use crate::worldgen::{NormalNoise,NoiseRegistry,jar_registry};

type Expr=Arc<Node>;
enum Node {
    Const(f32),
    Gradient {axis:usize,from:i32,to:i32,start:f32,step:f32},
    Noise {noise:Arc<NormalNoise>,xz:f64,y:f64,offset:[Option<Expr>;3]},
    Shift(Arc<NormalNoise>,bool),
    Unary(&'static str,Expr),
    Binary(&'static str,Expr,Expr),
    Clamp(Expr,f32,f32),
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
            Self::Unary(op,input)=>{
                let v=input.sample(p);
                match *op{
                    "abs"=>v.abs(),"square"=>v*v,"cube"=>v*v*v,
                    "half_negative"=>if v>0.{v}else{v*0.5},
                    "quarter_negative"=>if v>0.{v}else{v*0.25},
                    _=>unreachable!(),
                }
            }
            Self::Binary(op,left,right)=>{
                let a=left.sample(p);
                let b=right.sample(p);
                match *op{
                    "add"=>a+b,"sub"=>a-b,"mul"=>a*b,
                    "min"=>a.min(b),"max"=>a.max(b),_=>unreachable!(),
                }
            }
            Self::Clamp(input,low,high)=>input.sample(p).clamp(*low,*high),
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
}

impl ScalarDensity {
    pub fn open(path:&Path,seed:i64)->Result<Self>{
        Ok(Self{definitions:jar_registry(path,"data/minecraft/worldgen/density_function/")?,
            noise_registry:NoiseRegistry::open(path)?,noise:BTreeMap::new(),compiled:BTreeMap::new(),
            active:BTreeSet::new(),seed})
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
        if let Some(s)=self.noise.get(id){return Ok(s.clone())}
        let s=Arc::new(self.noise_registry.named(self.seed,id)?);
        self.noise.insert(id.to_owned(),s.clone());
        Ok(s)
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
            "gradient"=>{
                let axis=match v["axis"].as_str(){Some("x")=>0,Some("y")=>1,Some("z")=>2,_=>bail!("Unsupported gradient axis")};
                ensure!(v["mode"].is_null()||v["mode"].as_str()==Some("clamp"),"Unsupported gradient mode");
                let (from,to)=(i("from_coordinate")?,i("to_coordinate")?);
                let dx=to.checked_sub(from).filter(|n|*n!=0).context("Invalid gradient extent")?;
                let start=checked_f32(n("from_value")?)?;
                let end=checked_f32(n("to_value")?)?;
                Node::Gradient{axis,from,to,start,step:(end-start)/(dx as f32)}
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
            "abs"|"square"|"cube"|"half_negative"|"quarter_negative"=>{
                let k=["abs","square","cube","half_negative","quarter_negative"].into_iter().find(|&s|s==kind).unwrap();
                Node::Unary(k,input(self,"input")?)
            }
            "add"|"sub"|"mul"|"min"|"max"=>{
                let k=["add","sub","mul","min","max"].into_iter().find(|&s|s==kind).unwrap();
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
    assert_eq!(rows.lines().count(),8064);
    assert_eq!(names.len(),18);
    assert!(sampler.as_mut().unwrap().sample("minecraft:overworld/final_density",[0,0,0]).is_err());
}
