use std::{collections::HashMap, io::{Read, Seek}, path::Path};
use sha2::{Digest,Sha256};

#[derive(Clone, Debug)]
pub struct Quad {
    pub face: usize,
    pub tile: usize,
    pub cull: Option<usize>,
    pub points: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
}

#[derive(Default)]
pub struct BlockModels {
    pub quads: HashMap<u32, Vec<Quad>>,
}

const FACE_KEYS: [&str; 6] = ["down","up","north","south","west","east"];
pub const NORMAL: [[i32; 3]; 6] = [[0,-1,0],[0,1,0],[0,0,-1],[0,0,1],[-1,0,0],[1,0,0]];
const CORNERS: [[u8; 4]; 6] = [[4,0,1,5],[2,6,7,3],[3,1,0,2],[6,4,5,7],[2,0,4,6],[7,5,1,3]];
type Jar = zip::ZipArchive<std::fs::File>;
type Json = serde_json::Value;

fn read(jar: &mut Jar, path: &str) -> anyhow::Result<Json> {
    let mut bytes = vec![];
    jar.by_name(path)?.take(262145).read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() <= 262144, "resource size: {path}");
    Ok(serde_json::from_slice(&bytes)?)
}

fn file_key(s: &str) -> &str {s.strip_prefix("minecraft:").unwrap_or(s)}
fn numbers<const N: usize>(v: &Json) -> anyhow::Result<[f32;N]> {
    let a = v.as_array().ok_or_else(||anyhow::anyhow!("missing numeric array"))?;
    anyhow::ensure!(a.len()==N, "wrong array size");
    let mut out=[0.;N];
    for (n,item) in out.iter_mut().zip(a) {
        *n=item.as_f64().filter(|v| v.is_finite() && v.abs() <= 64.)
            .ok_or_else(||anyhow::anyhow!("invalid model coordinate"))? as f32 / 16.;
    }
    Ok(out)
}

fn quadrant(v: &Json) -> anyhow::Result<usize> {
    let n=if v.is_null() {0} else {v.as_i64().ok_or_else(||anyhow::anyhow!("nonintegral rotation"))?};
    anyhow::ensure!(n%90==0, "unsupported non-quadrant rotation");
    Ok(n.rem_euclid(360) as usize / 90)
}

fn roll(mut p: [f32;3], x: usize, y: usize) -> [f32;3] {
    for _ in 0..x { p = [p[0],p[2],-p[1]]; }
    for _ in 0..y { p = [-p[2],p[1],p[0]]; }
    p
}

fn face_after(face: usize, x: usize, y: usize) -> usize {
    let normal=roll(NORMAL[face].map(|n| n as f32),x,y).map(|n| n as i32);
    NORMAL.iter().position(|&n| n==normal).unwrap()
}

fn basis(face: usize, n: usize) -> [f32;3] {
    std::array::from_fn(|i| (((CORNERS[face][n]>>i)&1) as f32)-(((CORNERS[face][0]>>i)&1) as f32))
}

fn bake(jar: &mut Jar, variant: &Json) -> anyhow::Result<Vec<Quad>> {
    let mut model=variant["model"].as_str().ok_or_else(||anyhow::anyhow!("missing model id"))?.to_owned();
    let x=quadrant(&variant["x"])?;
    let y=quadrant(&variant["y"])?;
    let lock=variant["uvlock"].as_bool().unwrap_or(false);
    let mut textures=HashMap::<String,String>::new();
    let mut elements=None;
    for _ in 0..12 {
        let path=file_key(&model);
        anyhow::ensure!(path.starts_with("block/") && !path.contains(".."), "non-block model");
        let v=read(jar,&format!("assets/minecraft/models/{path}.json"))?;
        if let Some(fields)=v["textures"].as_object() {
            for (key,value) in fields {
                if let Some(value)=value.as_str() {
                    textures.entry(key.clone()).or_insert_with(||value.to_owned());
                }
            }
        }
        if elements.is_none() { elements=v["elements"].as_array().cloned(); }
        let Some(parent)=v["parent"].as_str() else {break;};
        model=parent.to_owned();
    }
    let elements=elements.ok_or_else(||anyhow::anyhow!("model contains no supported elements"))?;
    anyhow::ensure!(elements.len()<=16, "unsupported element count");
    let mut quads=vec![];
    for e in elements {
        let lo=numbers::<3>(&e["from"])?;
        let hi=numbers::<3>(&e["to"])?;
        anyhow::ensure!(e["rotation"].is_null(), "element rotation unsupported in the oak slice");
        for (face,key) in FACE_KEYS.iter().enumerate() {
            let f = &e["faces"][key];
            if f.is_null() {continue;}
            let mut tex=f["texture"].as_str().ok_or_else(||anyhow::anyhow!("face without texture"))?;
            for _ in 0..12 {
                let Some(slot)=tex.strip_prefix('#') else {break;};
                tex=textures.get(slot).map(String::as_str).ok_or_else(||anyhow::anyhow!("missing texture slot"))?;
            }
            let tile=match file_key(tex) {
                "block/stone"=>2,"block/oak_log"=>3,"block/oak_planks"=>7,"block/cobblestone"=>8,
                "block/spruce_planks"=>9,"block/oak_log_top"=>10,
                _=>anyhow::bail!("unsupported texture {tex}"),
            };
            let uv=if f["uv"].is_null() {
                anyhow::ensure!(lo==[0.;3] && hi==[1.;3], "implicit UV supported on full cubes only");
                [0.,0.,1.,1.]
            } else {numbers::<4>(&f["uv"])?};
            let rot=quadrant(&f["rotation"])?;
            let into=face_after(face,x,y);
            let u = basis(face,3);
            let v = basis(face,1);
            let du = basis(into,3);
            let dv = basis(into,1);
            let points=CORNERS[face].map(|i| {
                roll(std::array::from_fn(|a| if (i>>a)&1==0 {lo[a]-0.5} else {hi[a]-0.5}),x,y).map(|v| v+0.5)
            });
            let cull=f["cullface"].as_str().and_then(|n| FACE_KEYS.iter().position(|&k|k==n)).map(|d|face_after(d,x,y));
            let uv=std::array::from_fn(|i| {
                let i=(i+rot)%4;
                let a=uv[if i<2 {0} else {2}];
                let b=uv[if i==0||i==3 {1} else {3}];
                if !lock {return [a,b];}
                let p=roll(std::array::from_fn(|j|u[j]*(a-0.5)+v[j]*(b-0.5)),x,y);
                let dot=|axis:[f32;3]| 0.5+(0..3).map(|j|p[j]*axis[j]).sum::<f32>();
                [dot(du),dot(dv)]
            });
            quads.push(Quad {face:into,tile,cull,points,uv});
        }
    }
    Ok(quads)
}

impl BlockModels {
    pub fn from_jar(path: &Path) -> anyhow::Result<Self> {
        let mut file=std::fs::File::open(path)?;
        let mut hash=Sha256::new();
        std::io::copy(&mut file,&mut hash)?;
        anyhow::ensure!(format!("{:x}",hash.finalize())=="32a48281531d930e37901a7dda4bfa945f4ad92cbd3bd00308bfcc63a52809a1",
            "model registry requires the checked Java 26.4.1 JAR");
        file.rewind()?;
        let mut jar=zip::ZipArchive::new(file)?;
        let mut defs=HashMap::<&str,Json>::new();
        let mut quads=HashMap::new();
        let mut variants=HashMap::<(&str,&str),Vec<Quad>>::new();
        for row in include_str!("../../tests/fixtures/26.4.1-oak-model-states.txt").lines() {
            let mut parts=row.split_whitespace();
            let id=parts.next().unwrap().parse()?;
            let block=parts.next().unwrap();
            let selector=parts.next().unwrap();
            let selector=if selector=="-" {""} else {selector};
            if !defs.contains_key(block) {
                defs.insert(block,read(&mut jar,&format!("assets/minecraft/blockstates/{block}.json"))?);
            }
            let def=&defs[block];
            let key=(block,selector);
            if !variants.contains_key(&key) { variants.insert(key,bake(&mut jar,&def["variants"][selector])?); }
            quads.insert(id,variants[&key].clone());
        }
        Ok(Self {quads})
    }
}

#[test]
#[ignore = "requires oracle output and original Java 26.4.1 assets"]
fn java_oak_model_oracle() {
    fn flatten(face: usize, tile: usize, mut vertices: [[i32;5];4]) -> Vec<i32> {
        vertices.sort();
        [face as i32,tile as i32].into_iter().chain(vertices.into_iter().flatten()).collect()
    }
    let path = std::env::var_os("MC_JAR").unwrap();
    let m = BlockModels::from_jar(Path::new(&path)).unwrap();
    let rows = std::fs::read_to_string(std::env::var_os("MC_MODEL_QUADS").unwrap()).unwrap();
    let mut want: HashMap<u32, Vec<Vec<i32>>> = HashMap::new();
    for row in rows.lines() {
        let fields = row.split_whitespace().collect::<Vec<_>>();
        let tile = match fields[2] {
            "block/stone"=>2,"block/oak_log"=>3,"block/oak_planks"=>7,"block/cobblestone"=>8,
            "block/spruce_planks"=>9,"block/oak_log_top"=>10,_=>panic!("unsupported oracle texture"),
        };
        let v = fields.iter().enumerate().filter(|(i,_)|*i!=2).map(|(_,n)| n.parse::<i32>().unwrap()).collect::<Vec<_>>();
        assert_eq!(v.len(),22);
        let corners = std::array::from_fn(|i| v[2+i*5..7+i*5].try_into().unwrap());
        want.entry(v[0] as u32).or_default().push(flatten(v[1] as usize,tile,corners));
    }
    assert_eq!(want.len(), 178);
    assert_eq!(m.quads.len(),want.len(),"modeled state count");
    for (id, mut expected) in want {
        let mut got = m.quads[&id].iter().map(|q| flatten(q.face,q.tile,std::array::from_fn(|i| {
            let [x,y,z] = q.points[i];
            let [u,v] = q.uv[i];
            [x,y,z,u,v].map(|n| (n*100000.).round() as i32)
        }))).collect::<Vec<_>>();
        got.sort();
        expected.sort();
        assert_eq!(got,expected,"state {id}");
    }
}
