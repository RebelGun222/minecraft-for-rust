use crate::{biome_color::{Biome,Colors}, chunk::Column, minecraft::block_collision::{StateShape, state_shape}};
#[path="client_level.rs"]
mod client_level;
use macroquad::models::Vertex;
use macroquad::prelude::*;
use std::{collections::HashMap, io::Read, path::PathBuf, sync::Arc};
use crate::minecraft::block_models::{BlockModels, BASE_TEXTURES, NORMAL};
const N: i32 = 128;
const H: i32 = 512;
fn jar_path() -> Option<PathBuf> {
    let mut paths = Vec::new();
    if let Some(p) = std::env::var_os("MC_JAR") {
        paths.push(p.into());
    }
    #[cfg(windows)]
    if let Some(root)=crate::updater::resource_root(){paths.push(root.join("26.4.1.jar"));}
    if let Ok(p) = std::env::current_exe() {
        paths.push(p.with_file_name("26.4.1.jar"));
    }
    if let Some(p) = std::env::var_os("APPDATA") {
        paths.push(PathBuf::from(p).join(".minecraft/versions/26.4.1/26.4.1.jar"));
    }
    paths.into_iter().find(|p| p.is_file())
}
#[derive(Clone, Copy)]
struct AtlasLayout {cols:usize,rows:usize}

impl AtlasLayout {
    fn new(count:usize)->Self {
        let cols=count.clamp(1,16);
        Self {cols, rows:count.max(1).div_ceil(cols)}
    }
    fn texel(self, tile:usize)->(usize,usize) {(tile%self.cols*16,tile/self.cols*16)}
    fn uv(self,tile:usize,u:f32,v:f32)->Vec2 {
        let (x,y)=self.texel(tile);
        vec2((x as f32 + 0.5 + 15.*u.clamp(0.,1.))/(self.cols*16) as f32,
            (y as f32 + 0.5 + 15.*v.clamp(0.,1.))/(self.rows*16) as f32)
    }
    fn source(self,tile:usize)->Rect {
        let (x,y)=self.texel(tile);
        Rect::new(x as f32,y as f32,16.,16.)
    }
}

struct BlockAtlas {texture:Texture2D, layout:AtlasLayout}

fn atlas_pixels(models:&BlockModels) -> (AtlasLayout,Vec<u8>,usize,usize) {
    let mut zip=jar_path().and_then(|p|std::fs::File::open(p).ok())
        .and_then(|f|zip::ZipArchive::new(f).ok());
    let layout=AtlasLayout::new(models.textures.len());
    let stride=layout.cols*16;
    let mut pixels=vec![0;stride*layout.rows*16*4];
    let mut base_found=0;
    let mut extra_found=0;
    for (i,key) in models.textures.iter().enumerate() {
        let base=i<BASE_TEXTURES.len();
        let tile=zip.as_mut().and_then(|z| {
            let f=z.by_name(&format!("assets/minecraft/textures/{key}.png")).ok()?;
            let mut png=vec![];
            f.take(262145).read_to_end(&mut png).ok()?;
            let width=u32::from_be_bytes(png.get(16..20)?.try_into().ok()?);
            let height=u32::from_be_bytes(png.get(20..24)?.try_into().ok()?);
            if png.len()>262144 || width!=16 || !(16..=2048).contains(&height) || (!base && height!=16) {return None;}
            Image::from_file_with_format(&png,Some(ImageFormat::Png)).ok()
                .filter(|img| img.width==16 && img.height>=16)
        });
        if tile.is_some() {
            if base {base_found+=1;} else {extra_found+=1;}
        }
        let (ox,oy)=layout.texel(i);
        for y in 0..16 {
            for x in 0..16 {
                let at=((oy+y)*stride+ox+x)*4;
                let rgba=tile.as_ref().map(|img|img.get_image_data()[y*16+x])
                    .unwrap_or_else(|| if (x/8+y/8)%2==0 {[255,0,255,255]}else{[0,0,0,255]});
                pixels[at..at+4].copy_from_slice(&rgba);
            }
        }
    }
    (layout,pixels,base_found,extra_found)
}

fn atlas(models:&BlockModels)->BlockAtlas {
    let (layout,pixels,base,extra)=atlas_pixels(models);
    println!("Loaded {base} of 12 block textures");
    println!("Loaded {extra} of {} model textures", models.textures.len()-BASE_TEXTURES.len());
    let texture=Texture2D::from_rgba8((layout.cols*16) as u16,(layout.rows*16) as u16,&pixels);
    texture.set_filter(FilterMode::Nearest);
    BlockAtlas{texture,layout}
}

const BLEND_RADIUS:i32=2;
struct TintGrid {
    origin:[i32;2],
    zoom_seed:Option<i64>,
    cells:HashMap<(i32,i32,i32),Vec<u32>>,
    biomes:Vec<Option<Biome>>,
    fallback:Option<Biome>,
    grass_default:u32,
}
impl TintGrid {
    fn new(db:&Colors,snapshot:Option<&mut crate::java_save::Snapshot>)->Self {
        let fallback=db.biome("minecraft:plains");
        let grass_default=db.grass_default;
        let mut cells=HashMap::new();
        let Some(map)=snapshot else {return Self{origin:[0,0],zoom_seed:None,cells,biomes:Vec::new(),fallback,grass_default}};
        for c in &mut map.columns {
            for (section,slab) in c.sections.iter_mut().enumerate(){
                if !slab.biomes.is_empty(){
                    cells.insert((c.x,section as i32-4,c.z),std::mem::take(&mut slab.biomes));
                }
            }
        }
        let biomes=map.biome_names.iter().map(|name|db.biome(name)).collect();
        Self{origin:map.origin,zoom_seed:map.zoom_seed,cells,biomes,fallback,grass_default}
    }
    fn biome(&self,[x,y,z]:[i32;3])->Option<Biome>{
        if self.cells.is_empty(){return self.fallback}
        let y=y.clamp(-64,319);
        if let Some(b)=self.cells.get(&(x>>4,y>>4,z>>4)).filter(|b|b.len()==4096){
            return self.biomes[b[(((y&15)*16+(z&15))*16+(x&15)) as usize] as usize].or(self.fallback)
        }
        // 26.4.1 normally stores a block-resolution biome. Quart noise is
        // only a fallback for sections without that table.
        let p=[x,y,z];
        let q=self.zoom_seed.map_or_else(||p.map(|v|v.div_euclid(4)),|seed|crate::biome_color::quart(seed,p));
        let [x,y,z]=[q[0],q[1].clamp(-16,79),q[2]];
        if let Some(b)=self.cells.get(&(x>>2,y>>2,z>>2)).filter(|b|b.len()==64){
            return self.biomes[b[(((y&3)*4+(z&3))*4+(x&3)) as usize] as usize].or(self.fallback)
        }
        self.fallback
    }
    fn sample(&self,pos:IVec3,foliage:bool)->u32{
        let [x,y,z]=[self.origin[0]+pos.x,pos.y-64,self.origin[1]+pos.z];
        let fallback=if foliage {0x48b518}else{self.grass_default};
        let resolve=|x,z|self.biome([x,y,z]).map_or(fallback,|b|if foliage {b.foliage()}else{b.grass(x,z)});
        if self.cells.is_empty(){return resolve(x,z)}
        let mut sum=[0_u32;3];
        for dz in -BLEND_RADIUS..=BLEND_RADIUS {for dx in -BLEND_RADIUS..=BLEND_RADIUS {
            let tint=resolve(x+dx,z+dz);
            for (total,shift) in sum.iter_mut().zip([16,8,0]) {*total+=(tint>>shift)&255;}
        }}
        let n=((2*BLEND_RADIUS+1)*(2*BLEND_RADIUS+1)) as u32;
        ((sum[0]/n)<<16)|((sum[1]/n)<<8)|(sum[2]/n)
    }
}
fn lit(tint:u32,shade:f32)->Color{
    let c=|shift:u32|((tint>>shift)&255) as f32*shade/255.;
    Color::new(c(16),c(8),c(0),1.)
}

struct World {
    cells: Vec<u8>,
    collision_overrides: HashMap<usize, &'static StateShape>,
    models: Arc<BlockModels>,
    model_cells: HashMap<usize, (u32, usize)>,
    height: i32,
    tint:Option<Arc<TintGrid>>,
}
fn index(p: IVec3) -> Option<usize> {
    if (0..N).contains(&p.x) && (0..N).contains(&p.z) && (0..H).contains(&p.y) {
        Some(((p.y * N + p.z) * N + p.x) as usize)
    } else {
        None
    }
}
#[derive(Clone, Copy, Debug)]
struct BlockTarget { pos: IVec3, face: u8, point: Vec3 }
impl BlockTarget {
    fn neighbor(self) -> IVec3 {
        self.pos + [-IVec3::Y, IVec3::Y, -IVec3::Z, IVec3::Z, -IVec3::X, IVec3::X][self.face as usize]
    }
}

impl World {
    #[cfg(test)]
    fn new() -> Self { Self::with_models(Arc::default()) }

    fn with_models(models: Arc<BlockModels>) -> Self {
        Self {
            cells: vec![0; (N * N * H) as usize],
            collision_overrides: HashMap::new(),
            models,
            model_cells: HashMap::new(),
            height: 0,
            tint:None,
        }
    }
    fn reset_with_models(&self) -> Self {
        let mut w=Self::with_models(self.models.clone());
        w.tint=self.tint.clone();
        w
    }
    fn tint_for(&self,state:u32,pos:IVec3)->u32 {
        match state {
            8..=9=>self.tint.as_ref().map_or(0xffffff,|t|t.sample(pos,false)),
            267..=658=>match leaf_tint_rule(state){
                LeafTint::Biome=>self.tint.as_ref().map_or(0xffffff,|t|t.sample(pos,true)),
                LeafTint::Solid(rgb)=>rgb,
            },
            _=>0xffffff,
        }
    }
    fn get(&self, p: IVec3) -> u8 {
        index(p).map_or(0, |i| self.cells[i])
    }
    fn set(&mut self, p: IVec3, b: u8) {
        if let Some(i) = index(p) {
            if !self.collision_overrides.is_empty() { self.collision_overrides.remove(&i); }
            if !self.model_cells.is_empty() { self.model_cells.remove(&i); }
            self.cells[i] = b;
            self.height = self.height.max(p.y + 1)
        }
    }
    fn top(&self, x: i32, z: i32) -> i32 {
        (0..self.height)
            .rev()
            .find(|&y| self.get(ivec3(x, y, z)) != 0)
            .unwrap_or(0)
    }
    fn flat(&mut self, edits:&crate::offline::Edits) {
        for y in 0..crate::offline::FLAT_TILES.len() {
            for z in 0..N {
                for x in 0..N {
                    let p=ivec3(x,y as i32,z);
                    let tile=crate::offline::FLAT_TILES[y];
                    self.set(p,tile);
                    if tile==1 && let Some(v)=self.models.variant_at(9,[p.x,p.y-64,p.z]){
                        self.model_cells.insert(index(p).unwrap(),(9,v));
                    }
                }
            }
        }
        for (&p,&tile) in edits {self.set(IVec3::from_array(p),tile);}
    }
    fn demo(&mut self) {
        for x in 0..N {
            for z in 0..N {
                let a = x as f32 - 64.;
                let b = z as f32 - 64.;
                let river = (a + 5. * (b * 0.095).sin()).abs();
                let hills =
                    (a * 0.15).sin() * 3. + (b * 0.18).cos() * 2. + ((a + b) * 0.06).sin() * 4.;
                let mut h = (8.
                    + ((river - 4.) * 0.55).clamp(-3., 6.)
                    + (hills + 3.) * ((river - 9.) / 20.).clamp(0., 1.))
                    as i32;
                if (70..=84).contains(&x) && (52..=67).contains(&z) {
                    h = 11
                }
                for y in 0..=h.max(9) {
                    self.set(
                        ivec3(x, y, z),
                        if y > h {
                            7
                        } else if h <= 10 {
                            6
                        } else if y == h {
                            1
                        } else if y >= h - 2 {
                            2
                        } else {
                            3
                        },
                    );
                }
            }
        }
        for x in 3..125 {
            for z in 3..125 {
                if (x * 131 + z * 79 + x * z * 53) % 83 != 0
                    || (46..89).contains(&x) && (47..76).contains(&z)
                {
                    continue;
                }
                let h = self.top(x, z);
                if self.get(ivec3(x, h, z)) != 1 {
                    continue;
                }
                for y in 1..=6 {
                    self.set(ivec3(x, h + y, z), 4)
                }
                for y in 4..=7 {
                    for dx in -2i32..=2 {
                        for dz in -2i32..=2 {
                            if dx.abs() + dz.abs() <= if y >= 6 { 1 } else { 3 }
                                && (dx != 0 || dz != 0 || y == 7)
                            {
                                self.set(ivec3(x + dx, h + y, z + dz), 5)
                            }
                        }
                    }
                }
            }
        }
        for x in 53..=71 {
            for z in 60..=62 {
                self.set(ivec3(x, 11, z), 8)
            }
            if x % 4 == 1 {
                for z in [59, 63] {
                    for y in 5..=12 {
                        self.set(ivec3(x, y, z), 4)
                    }
                }
            }
        }
        for x in 73..=81 {
            for z in 55..=65 {
                self.set(ivec3(x, 11, z), 9);
                for y in 12..=15 {
                    let end = x == 73 || x == 81;
                    let side = z == 55 || z == 65;
                    if end && side {
                        self.set(ivec3(x, y, z), 4)
                    } else if (end || side)
                        && !(x == 73 && z == 61 && y < 15)
                        && !(y == 13 && (z == 58 || z == 63 || x == 77))
                    {
                        self.set(ivec3(x, y, z), 8)
                    }
                }
            }
        }
        for x in 71..=83 {
            for z in 54..=66 {
                let roof = 16 + (6 - (z - 60i32).abs()) / 2;
                self.set(ivec3(x, roof, z), 10);
                if x == 73 || x == 81 {
                    for y in 16..roof {
                        self.set(ivec3(x, y, z), 8)
                    }
                }
            }
        }
        for y in 16..=21 {
            self.set(ivec3(79, y, 58), 9)
        }
    }
    fn load(&mut self, cols: &[Column]) {
        for c in cols {
            let x = (c.x as i64 - cols[0].x as i64) * 16 + 56;
            let z = (c.z as i64 - cols[0].z as i64) * 16 + 56;
            if !(-15..128).contains(&x) || !(-15..128).contains(&z) {
                continue;
            }
            self.load_at(c,x as i32,z as i32);
        }
    }
    fn clear_column(&mut self, x: i32, z: i32) {
        for y in 0..self.height {
            for dz in 0..16 {
                let i = index(ivec3(x, y, z + dz)).unwrap();
                self.cells[i..i+16].fill(0);
                if !self.collision_overrides.is_empty() {
                    for j in i..i+16 { self.collision_overrides.remove(&j); }
                }
                if !self.model_cells.is_empty() {
                    for j in i..i+16 { self.model_cells.remove(&j); }
                }
            }
        }
    }

    fn load_at(&mut self, c: &Column, x: i32, z: i32) {
        for (i, section) in c.sections.iter().take(32).enumerate() {
            if section.non_air == 0 { continue; }
            for (j, &id) in section.blocks.iter().enumerate() {
                let p = ivec3(x + (j % 16) as i32, (i * 16 + j / 256) as i32,
                    z + ((j / 16) % 16) as i32);
                if id == 0 { continue; }
                let shape = state_shape(id);
                let tile = shape.map_or_else(|| match id {
                    8 | 9 => 1,
                    10..=13 => 2,
                    14 => 9,
                    267..=658=>5,
                    _ => 3,
                }, |shape| shape.tile);
                self.set(p, tile);
                if let Some(i) = index(p) {
                    let world_pos = [c.x.wrapping_mul(16).wrapping_add((j%16) as i32),
                        p.y-64, c.z.wrapping_mul(16).wrapping_add(((j/16)%16) as i32)];
                    if let Some(variant)=self.models.variant_at(id,world_pos) {
                        self.model_cells.insert(i,(id,variant));
                    }
                }
                if let (Some(i), Some(shape)) = (index(p), shape) {
                    // Standard full cubes and invisible empty tiles need no per-cell storage.
                    if tile != 0 && shape.boxes.as_ref() != [[0., 0., 0., 1., 1., 1.]] {
                        self.collision_overrides.insert(i, shape);
                    }
                }
            }
        }
    }

    fn hits(&self, eye: Vec3) -> bool {
        let feet = eye.y - 1.62;
        let lo = vec3(eye.x - 0.3, feet, eye.z - 0.3);
        let hi = vec3(eye.x + 0.3, feet + 1.8, eye.z + 0.3);
        let start = lo.floor().as_ivec3();
        let end = hi.floor().as_ivec3();
        let cube = [[0., 0., 0., 1., 1., 1.]];
        // Position storage is f32. Don't count touching surfaces as interpenetration.
        const CONTACT_TOLERANCE: f32 = 0.000002;
        for x in start.x..=end.x {
            for y in start.y..=end.y {
                for z in start.z..=end.z {
                    let p = ivec3(x, y, z);
                    let Some(i) = index(p) else { continue; };
                    if self.cells[i] == 0 { continue; }
                    let boxes = self.collision_overrides.get(&i)
                        .map_or(cube.as_slice(), |shape| shape.boxes.as_ref());
                    let p = p.as_vec3();
                    if boxes.iter().any(|b| {
                        let min = p + vec3(b[0], b[1], b[2]);
                        let max = p + vec3(b[3], b[4], b[5]);
                        (hi - min).min(max - lo).min_element() > CONTACT_TOLERANCE
                    }) { return true; }
                }
            }
        }
        false
    }
    fn outline_boxes(&self, pos: IVec3) -> &'static [[f32; 6]] {
        let Some(i) = index(pos) else { return &[]; };
        if self.cells[i] == 0 { return &[]; }
        // The original Java outline and collision boxes independently matched
        // for each supported state. Other states still use the prototype cube.
        self.collision_overrides.get(&i)
            .map_or(crate::minecraft::block_target::CUBE.as_slice(), |shape| shape.boxes.as_ref())
    }

    fn pick_block(&self, start: Vec3, end: Vec3) -> Option<BlockTarget> {
        let hit = crate::minecraft::block_target::clip(
            start.to_array().map(f64::from), end.to_array().map(f64::from),
            |pos| self.outline_boxes(IVec3::from_array(pos)),
        )?;
        Some(BlockTarget {pos: IVec3::from_array(hit.block), face: hit.face,
            point: Vec3::from_array(hit.point.map(|v| v as f32))})
    }

    fn fully_occludes(&self, p: IVec3) -> bool {
        index(p).is_some_and(|i| !matches!(self.cells[i],0|5|7) && !self.collision_overrides.contains_key(&i))
    }

    fn model_vertices(&self, pos: IVec3, layout: AtlasLayout) -> Option<Vec<Vertex>> {
        let (state,variant) = *self.model_cells.get(&index(pos)?)?;
        let quads = &self.models.quads[&state][variant].quads;
        let mut vertices = Vec::with_capacity(quads.len()*4);
        let mut tint=None;
        for q in quads {
            if q.cull.is_some_and(|d|self.fully_occludes(pos+IVec3::from_array(NORMAL[d]))) {continue;}
            let light = [0.48,1.,0.7,0.7,0.84,0.84][q.face];
            let rgb=if q.tint==Some(0) {*tint.get_or_insert_with(||self.tint_for(state,pos))}else{0xffffff};
            for i in 0..4 {
                let [u,v] = q.uv[i].map(|n| n.clamp(0.,1.));
                let mut v=Vertex::new2(pos.as_vec3()+Vec3::from_array(q.points[i]),
                    layout.uv(q.tile,u,v),
                    lit(rgb,light));
                // Shader channel, not a geometric normal. Water and ordinary
                // opaque cubes must keep their separate alpha behavior.
                if (267..=658).contains(&state) || ((8..=9).contains(&state)&&q.face>=2&&q.tint==Some(0)){
                    v.normal.x=1.;
                }
                vertices.push(v);
            }
        }
        Some(vertices)
    }

    fn meshes(&self, t: &BlockAtlas) -> Vec<Mesh> {
        self.region(t,0,0,N)
    }
    fn region(&self,t:&BlockAtlas,x0:i32,z0:i32,width:i32)->Vec<Mesh>{
        let mut list = Vec::new();
        let blank = || Mesh {
            vertices: vec![],
            indices: vec![],
            texture: Some(t.texture.clone()),
        };
        let mut m = blank();
        for y in 0..self.height {
            for z in z0..z0+width {
                for x in x0..x0+width {
                    let p = ivec3(x, y, z);
                    let b = self.get(p);
                    if b == 0 {
                        continue;
                    }
                    if let Some(vertices) = self.model_vertices(p,t.layout) {
                        for face in vertices.chunks_exact(4) {
                            let id = m.vertices.len() as u16;
                            m.vertices.extend_from_slice(face);
                            m.indices.extend([id,id+1,id+2,id,id+2,id+3]);
                            if m.indices.len() >= 4500 {
                                list.push(m);
                                m = blank();
                                if list.len() >= if width==16 {24} else {320} {return list;}
                            }
                        }
                        continue;
                    }
                    for n in [
                        IVec3::Y,
                        IVec3::X,
                        -IVec3::X,
                        IVec3::Z,
                        -IVec3::Z,
                        -IVec3::Y,
                    ] {
                        if self.get(p + n) != 0 && !index(p+n).is_some_and(|i|
                            self.model_cells.contains_key(&i) && self.collision_overrides.contains_key(&i)) {
                            continue;
                        }
                        let tile = match (b, n.y) {
                            (1, 0) => 11,
                            (1, -1) => 1,
                            (4, 1) | (4, -1) => 10,
                            _ => b - 1,
                        };
                        let u = if n.x == 0 { Vec3::X } else { Vec3::Z };
                        let v = if n.y == 0 { Vec3::Y } else { Vec3::Z };
                        let center = p.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5;
                        let light = if n.y == 1 {
                            1.
                        } else if n.y < 0 {
                            0.48
                        } else if n.x != 0 {
                            0.84
                        } else {
                            0.7
                        };
                        let id = m.vertices.len() as u16;
                        let rgb=match (b,n.y){
                            (1,1)=>self.tint_for(9,p),
                            (5,_)=>self.tint_for(294,p),
                            _=>0xffffff,
                        };
                        for (a, d) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                            let pt = center + u * (a - 0.5) + v * (d - 0.5);
                            let shade = light * (if n.y == 0 && d == 0. { 0.84 } else { 1. });
                            let mut vertex=Vertex::new2(pt,t.layout.uv(tile as usize,a,1.-d),lit(rgb,shade));
                            if b==5 {vertex.normal.x=1.;}
                            m.vertices.push(vertex);
                        }
                        m.indices.extend([id, id + 1, id + 2, id, id + 2, id + 3]);
                        if m.indices.len() >= 4500 {
                            list.push(m);
                            m = blank();
                            if list.len() >= if width==16 { 24 } else {320} {
                                return list;
                            }
                        }
                    }
                }
            }
        }
        if !m.indices.is_empty() {
            list.push(m)
        }
        list
    }
}
// Java CUTOUT uses a 0.5 alpha threshold. Discard, rather than write
// transparent depth, so geometry rendered behind leaf holes remains visible.
const CUTOUT_THRESHOLD:f32=0.5;
fn terrain_material()->Result<Material,macroquad::Error>{
    use macroquad::miniquad::{BlendFactor,BlendState,BlendValue,Comparison,Equation,PipelineParams};
    let vertex=r#"#version 100
        attribute vec3 position;
        attribute vec2 texcoord;
        attribute vec4 color0;
        attribute vec4 normal;
        varying mediump vec2 uv;
        varying lowp vec4 tint;
        varying lowp float cutout;
        uniform mat4 Model;
        uniform mat4 Projection;
        void main() {
            gl_Position=Projection*Model*vec4(position,1.0);
            tint=color0/255.0;
            uv=texcoord;
            cutout=normal.x;
        }"#;
    let fragment=format!(r#"#version 100
        precision mediump float;
        varying mediump vec2 uv;
        varying lowp vec4 tint;
        varying lowp float cutout;
        uniform sampler2D Texture;
        void main() {{
            vec4 color=texture2D(Texture,uv)*tint;
            if (cutout>0.5) {{
                if (color.a<{CUTOUT_THRESHOLD:.3}) discard;
                color.a=1.0;
            }}
            gl_FragColor=color;
        }}"#);
    load_material(ShaderSource::Glsl{vertex,fragment:&fragment},MaterialParams{
        pipeline_params:PipelineParams{
            depth_write:true,depth_test:Comparison::LessOrEqual,
            color_blend:Some(BlendState::new(Equation::Add,BlendFactor::Value(BlendValue::SourceAlpha),BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
            ..Default::default()
        },
        ..Default::default()
    })
}

fn native_window_config(title:&str)->Conf {
    Conf{
        window_title:title.into(),window_width:1280,window_height:720,
        platform:macroquad::miniquad::conf::Platform{swap_interval:Some(0),..Default::default()},
        ..Default::default()
    }
}
struct FrameRate { window_start:f64,count:u32,measured:Option<u32> }
impl FrameRate {
    fn new(now:f64)->Self {Self{window_start:now,count:0,measured:None}}
    fn presented(&mut self,now:f64) {
        self.count+=1;
        let elapsed=now-self.window_start;
        if elapsed>=1. {
            self.measured=Some((f64::from(self.count)/elapsed).round() as u32);
            self.count=0;
            self.window_start=now;
        }
    }
}
#[test]
fn actual_rate_counts_frames_above_and_below_refresh() {
    assert_eq!(native_window_config("test").platform.swap_interval,Some(0));
    let mut fps=FrameRate::new(0.);
    for n in 1..=144 {fps.presented(f64::from(n)/144.);}
    assert_eq!(fps.measured,Some(144));
    for n in 1..=17 {fps.presented(1.+f64::from(n)/17.);}
    assert_eq!(fps.measured,Some(17));
}

pub fn title_screen() {
    macroquad::Window::from_config(native_window_config("Minecraft Rust"),crate::title::run());
}
pub async fn play_flat(save:(PathBuf,crate::offline::Edits)) {run(vec![],false,None,Some(save),None).await;}
pub async fn play_live(link:crate::session::live::Link) {run(vec![],false,Some(client_level::Level::new(link)),None,None).await;}
pub async fn play_java(snapshot:crate::java_save::Snapshot) {run(vec![],false,None,None,Some(snapshot)).await;}
pub fn launch(cols:Vec<Column>,capture:bool){window(cols,capture,None)}
pub fn live(link:crate::session::live::Link){window(vec![],false,Some(client_level::Level::new(link)))}
fn window(cols: Vec<Column>, capture: bool,level:Option<client_level::Level>) {
    macroquad::Window::from_config(
        native_window_config("Minecraft for Rust 0.4 • 26.4.1"),
        run(cols, capture,level,None,None),
    );
}
async fn run(cols: Vec<Column>, capture: bool,mut level:Option<client_level::Level>,
    mut flat:Option<(PathBuf,crate::offline::Edits)>, mut java:Option<crate::java_save::Snapshot>) {
    let local = cols.is_empty() && level.is_none() && java.is_none();
    let models = jar_path().map(|p| BlockModels::from_jar(&p)).and_then(|result|match result {
        Ok(models) => Some(models),
        Err(e) => {eprintln!("Block models unavailable: {e}"); None}
    }).unwrap_or_default();
    if !models.quads.is_empty() {println!("Loaded {} block model states",models.quads.len());}
    let mut w = World::with_models(Arc::new(models));
    if let Some(db)=jar_path().and_then(|path|Colors::load(&path).ok()) {
        w.tint=Some(Arc::new(TintGrid::new(&db,java.as_mut())));
    }
    let mut loaded=[[false;8];8];
    if let Some(snapshot)=&java{
        for c in &snapshot.columns {
            let x=c.x*16-snapshot.origin[0];
            let z=c.z*16-snapshot.origin[1];
            loaded[(z/16) as usize][(x/16) as usize]=true;
            w.load_at(c,x,z);
        }
    } else if let Some((_,edits))=&flat {
        w.flat(edits);
    } else if local {
        w.demo()
    } else {
        w.load(&cols)
    }
    let t = atlas(&w.models);
    let material=terrain_material().map_err(|e|eprintln!("Terrain cutout unavailable: {e}")).ok();
    let mut meshes = w.meshes(&t);
    let start = if let Some(snapshot)=&java{
        let x=snapshot.spawn[0]-snapshot.origin[0];
        let z=snapshot.spawn[2]-snapshot.origin[1];
        let p=vec3(x as f32+0.5,snapshot.spawn[1] as f32+65.62,z as f32+0.5);
        if w.hits(p) {vec3(p.x,w.top(x,z) as f32+2.62,p.z)}else{p}
    } else if flat.is_some() {vec3(64.5,w.top(64,64) as f32 + 2.62,64.5)} else if local {
        vec3(51.5, 18.5, 65.5)
    } else {
        vec3(64.5, w.top(64, 64) as f32 + 12., 64.5)
    };
    let (mut eye, mut yaw, mut pitch) = (start, -0.25f32, if local { -0.24f32 } else { -1.15 });
    if let Some(snapshot)=&java{
        yaw=(snapshot.angle[0]+90.).to_radians();
        pitch=(-snapshot.angle[1]).to_radians().clamp(-1.54,1.54);
    }
    let in_snapshot=|pos:Vec3|{
        if java.is_none(){return true}
        [-0.31,0.31].into_iter().all(|dx|[-0.31,0.31].into_iter().all(|dz|{
            let x=((pos.x+dx).floor() as i32).div_euclid(16);
            let z=((pos.z+dz).floor() as i32).div_euclid(16);
            (0..8).contains(&x)&&(0..8).contains(&z)&&loaded[z as usize][x as usize]
        }))
    };
    let (mut fly, mut speed, mut grab) = (level.is_none()&&flat.is_none(), 0f32, true);
    let mut save_status=String::new();
    let slots = [1u8, 2, 3, 4, 5, 6, 8, 9, 10];
    let mut slot = 0;
    set_cursor_grab(true);
    show_mouse(false);
    let mut frame = 0;
    let timer=std::time::Instant::now();
    let mut fps=FrameRate::new(0.);
    loop {
        let dt = get_frame_time().min(0.045);
        let was_typing=level.as_ref().is_some_and(|l|l.chat.is_some());
        if let Some(l)=&mut level{l.poll(&mut w,&t,&mut eye,&mut yaw,&mut pitch,&mut slot,&mut speed);}
        let old_slot=slot;
        let active=grab && !was_typing && level.as_ref().is_none_or(|l|l.chat.is_none()&&l.ready(eye));
        if !was_typing && is_key_pressed(KeyCode::Escape) {
            grab = !grab;
            set_cursor_grab(grab);
            show_mouse(!grab)
        }
        if is_key_pressed(KeyCode::Q) && !grab {
            break;
        }
        if active && !capture && frame > 2 {
            let mouse = mouse_delta_position();
            yaw -= mouse.x * 2.2;
            pitch = (pitch + mouse.y * 1.6).clamp(-1.54, 1.54);
        }
        let forward = vec3(yaw.cos(), 0., yaw.sin());
        let right = forward.cross(Vec3::Y);
        let dir = forward * pitch.cos() + Vec3::Y * pitch.sin();
        let picked = w.pick_block(eye, eye + dir * 6.);
        let target = picked.map(|hit| (hit.pos, hit.neighbor()));
        if active {
            if level.is_none() && is_key_pressed(KeyCode::F) {
                fly = !fly;
                speed = 0.
            }
            if level.is_none() && (is_key_pressed(KeyCode::R) || eye.y < -8.) {
                eye = start;
                speed = 0.;
                fly = true
            }
            let key = |k| if is_key_down(k) { 1.0f32 } else { 0. };
            let walk = forward * (key(KeyCode::W) - key(KeyCode::S))
                + right * (key(KeyCode::D) - key(KeyCode::A));
            let mut step = walk.normalize_or_zero() * dt * if fly { 10. } else { 5. };
            if fly {
                step.y = (key(KeyCode::Space) - key(KeyCode::LeftShift)) * dt * 8.
            } else {
                if is_key_pressed(KeyCode::Space) && w.hits(eye - Vec3::Y * 0.04) {
                    speed = 8.
                }
                speed = (speed - dt * 23.).max(-18.);
                step.y = speed * dt;
            }
            for _ in 0..5 {
                for axis in [0, 2, 1] {
                    let mut next = eye;
                    next[axis] += step[axis] / 5.;
                    if !w.hits(next) && in_snapshot(next) && level.as_ref().is_none_or(|l| l.ready(next))
                        && (flat.is_none() || ((0.31..127.69).contains(&next.x)&&(0.31..127.69).contains(&next.z))) {
                        eye = next
                    } else if axis == 1 {
                        speed = 0.
                    }
                }
            }
            let wheel = mouse_wheel().1;
            if wheel != 0. {
                slot = (slot + if wheel > 0. { 8 } else { 1 }) % 9
            }
            for (i, key) in [
                KeyCode::Key1,
                KeyCode::Key2,
                KeyCode::Key3,
                KeyCode::Key4,
                KeyCode::Key5,
                KeyCode::Key6,
                KeyCode::Key7,
                KeyCode::Key8,
                KeyCode::Key9,
            ]
            .iter()
            .enumerate()
            {
                if is_key_pressed(*key) {
                    slot = i
                }
            }
            if local && let Some((hit, near)) = target {
                let edit=if is_mouse_button_pressed(MouseButton::Left) {Some((hit,0))}
                    else if is_mouse_button_pressed(MouseButton::Right) && index(near).is_some() && w.get(near)==0 {Some((near,slots[slot]))}
                    else {None};
                if let Some((pos,tile))=edit {
                    let old=w.get(pos);
                    if old!=tile {
                        w.set(pos,tile);
                        if tile!=0&&w.hits(eye) {w.set(pos,old);}
                        else if let Some((path,edits))=&mut flat {
                            let key=pos.to_array();
                            let previous=edits.get(&key).copied();
                            let base=crate::offline::FLAT_TILES.get(pos.y as usize).copied().unwrap_or(0);
                            if tile==base {edits.remove(&key);} else {edits.insert(key,tile);}
                            if edits.len()>crate::offline::LIMIT || crate::offline::store(path,edits).is_err(){
                                w.set(pos,old);
                                if let Some(value)=previous {edits.insert(key,value);} else {edits.remove(&key);}
                                save_status="Could not save this block change.".into();
                            } else {save_status.clear(); meshes=w.meshes(&t);}
                        } else {meshes=w.meshes(&t);}
                    }
                }
            }
        }
        if let Some(l)=&mut level{l.tick(&w,eye,yaw,pitch,slot,old_slot,picked,active);}
        let (sw, sh) = (screen_width(), screen_height());
        clear_background(Color::from_rgba(148, 205, 246, 255));
        set_camera(&Camera3D {
            position: eye,
            target: eye + dir,
            up: Vec3::Y,
            fovy: 1.15,
            z_near: 0.04,
            z_far: 400.,
            ..Default::default()
        });
        for i in 0..if java.is_some(){0}else{30} {
            let p = vec3(
                (i * 73 % 220) as f32 - 45.,
                41. + (i % 3) as f32 * 2.,
                (i * 47 % 210) as f32 - 40.,
            );
            draw_cube(p, vec3(14., 1.2, 6.), None, WHITE);
            draw_cube(p + vec3(5., 0., 4.), vec3(9., 1.2, 4.), None, WHITE);
        }
        if let Some(l)=&level{l.render(material.as_ref());}
        if let Some(shader)=&material{gl_use_material(shader);}
        for m in &meshes {
            draw_mesh(m)
        }
        if material.is_some(){gl_use_default_material();}
        if let Some((hit, _)) = target {
            for b in w.outline_boxes(hit) {
                let min = vec3(b[0], b[1], b[2]);
                let max = vec3(b[3], b[4], b[5]);
                draw_cube_wires(hit.as_vec3() + (min+max)*0.5, max-min + Vec3::splat(0.005), BLACK);
            }
        }
        set_default_camera();
        let dark = Color::from_rgba(13, 25, 34, 205);
        let label=if level.is_some(){"LIVE"}else if java.is_some(){"JAVA / READ-ONLY"}else if flat.is_some(){"LOCAL FLAT"}else if local{"LOCAL"}else{"SNAPSHOT"};
        let fps_value=fps.measured.map_or_else(||"--".to_owned(),|n|n.to_string());
        let hud=format!("{label}  /  {}  /  {fps_value} FPS",if fly{"FLY"}else{"WALK"});
        draw_rectangle(18.,18.,measure_text(&hud,None,21,1.).width+24.,36.,dark);
        if let Some(l)=&level{l.hud(slot);}
        draw_text(&hud,30.,42.,21.,WHITE);
        draw_rectangle(sw / 2. - 8., sh / 2. - 1., 16., 2., WHITE);
        draw_rectangle(sw / 2. - 1., sh / 2. - 8., 2., 16., WHITE);
        if local {
            for (i, b) in slots.iter().enumerate() {
                let x = sw / 2. - 207. + i as f32 * 46.;
                let y = sh - 68.;
                draw_rectangle(x, y, 44., 44., dark);
                if i == slot {
                    draw_rectangle_lines(x - 1., y - 1., 46., 46., 5., WHITE)
                }
                draw_texture_ex(
                    &t.texture,
                    x + 8.,
                    y + 8.,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(28., 28.)),
                        source: Some(t.layout.source((b-1) as usize)),
                        ..Default::default()
                    },
                );
            }
        }
        if !save_status.is_empty() {draw_text(&save_status,18.,sh-90.,20.,ORANGE);}
        if !grab {
            draw_rectangle(0., 0., sw, sh, dark);
            for (i, s) in [
                "ESC  Resume     Q  Back / Quit",
                "WASD  Move     F  Fly / Walk     R  Reset",
                "Space  Up / Jump     Shift  Down",
                if java.is_some() {"Java snapshot: read-only blocks"} else {"Local only:  1-9  Select     LMB  Break     RMB  Place"},
            ]
            .iter()
            .enumerate()
            {
                draw_text(
                    s,
                    (sw - measure_text(s, None, 24, 1.).width) / 2.,
                    sh * 0.4 + i as f32 * 36.,
                    24.,
                    WHITE,
                );
            }
        }
        if capture && frame == 4 {
            get_screen_data().export_png("preview.png");
            break;
        }
        frame += 1;
        next_frame().await;
        fps.presented(timer.elapsed().as_secs_f64());
    }
}

#[test]
fn terrain_collision_and_boundaries() {
    let mut w = World::new();
    w.demo();
    assert!(w.hits(vec3(60.5, 12.5, 61.5)));
    assert!(!w.hits(vec3(60.5, 14., 61.5)));
    assert_eq!(w.get(ivec3(-1, 0, 0)), 0);
}

#[test]
fn java_chunk_collision_fixture() {
    check_collision_rows(include_str!("../tests/fixtures/26.4.1-block-hits.txt"),106);
}

#[cfg(test)]
fn check_collision_rows(refs: &str, count: usize) {
    let mut ids = refs.lines().map(|line| line.split_whitespace().next().unwrap().parse::<u32>().unwrap()).collect::<Vec<_>>();
    ids.dedup();
    assert_eq!(ids.len(), count);
    let mut blocks = vec![0; 4096];
    for (n, &id) in ids.iter().enumerate() {
        let (x, z) = ((n % 8) * 2, (n / 8) * 2);
        // Space test blocks apart in the same column so adjacent shapes can't hide an error.
        blocks[(z % 16) * 16 + x + (z / 16) * 4 * 256] = id;
    }
    let mut section = vec![0, count as u8, 0, 16, 15];
    // Network-style direct palette. State IDs come from the Java oracle, not the tile table.
    for states in blocks.chunks(4) {
        let word = states.iter().enumerate().fold(0u64, |w, (i, id)| w | (u64::from(*id) << (15*i)));
        section.extend(word.to_be_bytes());
    }
    section.extend([0, 0]); // Single-value biome palette.
    let mut packet = vec![0; 9]; // Chunk coordinates and zero heightmaps.
    crate::write_varint(section.len() as u32, &mut packet);
    packet.extend(section);
    packet.extend([0; 7]); // Zero block entities, light masks, and light layers.
    let column = crate::chunk::decode(&packet).unwrap();
    let mut world = World::new();
    world.load_at(&column, 5, 5);
    let mut failures = Vec::new();
    for row in refs.lines() {
        let parts = row.split_whitespace().collect::<Vec<_>>();
        let id = parts[0].parse::<u32>().unwrap();
        let n = ids.binary_search(&id).unwrap();
        let (x, z) = ((n % 8) * 2, (n / 8) * 2);
        let x = 5. + x as f32 + parts[1].parse::<f32>().unwrap();
        let y = ((z / 16) * 4) as f32 + parts[2].parse::<f32>().unwrap() + 1.62;
        let z = 5. + (z % 16) as f32 + parts[3].parse::<f32>().unwrap();
        let expected = parts[4] == "1";
        if world.hits(vec3(x, y, z)) != expected { failures.push(row); }
    }
    assert!(failures.is_empty(), "{} Java/Rust differences; first five {:?}", failures.len(), &failures[..failures.len().min(5)]);

    assert!(!world.collision_overrides.is_empty());
    world.clear_column(5, 5);
    assert!(world.collision_overrides.is_empty());
    assert!(!world.hits(vec3(7.5, 1.8, 5.5))); // Old cell is gone.
    world.load_at(&column, 5, 5);
    if count==106 {assert!(world.hits(vec3(7.5, 1.8, 5.5)));} // Old stone reload.

}


#[test]
fn java_chunk_target_fixture() {
    check_target_rows(include_str!("../tests/fixtures/26.4.1-block-targets.txt"),1272);
}

#[cfg(test)]
fn check_target_rows(refs: &str, count: usize) {
    use crate::chunk::Section;
    let offset = ivec3(8, 8, 8);
    let offset_vec = offset.as_vec3();
    let mut world = World::new();
    let mut previous = None;
    let mut failures = Vec::new();
    assert_eq!(refs.lines().count(), count);
    for row in refs.lines() {
        let v = row.split_whitespace().map(|x| x.parse::<f64>().unwrap()).collect::<Vec<_>>();
        let id = v[0] as u32;
        if previous != Some(id) {
            world.clear_column(8, 8);
            let mut blocks = vec![0; 4096];
            blocks[8*256] = id;
            world.load_at(&Column {x: 0,z: 0,sections: vec![Section {blocks, biomes: vec![0;64], non_air: 1, fluids: 0}]}, 8, 8);
            previous = Some(id);
        }
        world.set(offset + IVec3::Z, if v[1] > 0. {3} else {0});
        let coords = |i: usize| vec3(v[i] as f32, v[i+1] as f32, v[i+2] as f32);
        let hit = world.pick_block(offset_vec + coords(2), offset_vec + coords(5));
        let correct = if v[8] < 0. {hit.is_none()} else {
            hit.is_some_and(|h| h.face == v[8] as u8 && h.pos == offset + coords(9).as_ivec3()
                && h.point.distance(offset_vec + coords(12)) < 0.00002)
        };
        if !correct {failures.push((row, hit));}
    }
    assert!(failures.is_empty(), "{} Java/Rust disagreements; first four {:?}", failures.len(), &failures[..failures.len().min(4)]);
}

#[test]
#[ignore = "requires original Java 26.4.1 assets"]
fn oak_model_vertices_survive_section_reload() {
    use crate::chunk::Section;
    let path=std::env::var_os("MC_JAR").unwrap();
    let mut w=World::with_models(std::sync::Arc::new(BlockModels::from_jar(PathBuf::from(path).as_path()).unwrap()));
    let mut blocks=vec![0;4096];
    blocks[0]=16005; // dry bottom slab, from the pinned Java registry
    let pos=ivec3(8,0,8);
    let col=Column{x:0,z:0,sections:vec![Section{blocks,biomes:vec![0;64],non_air:1,fluids:0}]};
    w.load_at(&col,8,8);
    let layout=AtlasLayout::new(w.models.textures.len());
    let model=w.model_vertices(pos,layout).unwrap();
    assert_eq!(model.len(),24);
    assert_eq!(model.iter().map(|x|x.position.y).fold(0.,f32::max),0.5);
    w.clear_column(8,8);
    assert!(w.model_vertices(pos,layout).is_none());
    w.load_at(&col,8,8);
    assert_eq!(w.model_vertices(pos,layout).unwrap().len(),24);
    let empty=w.reset_with_models();
    assert!(empty.model_vertices(pos,layout).is_none());
    assert!(Arc::ptr_eq(&empty.models,&w.models));
}

#[cfg(test)]
fn verify_native_cutout(material:&Material) {
    let patch=Texture2D::from_rgba8(2,1,&[0,255,0,127,0,255,0,128]);
    patch.set_filter(FilterMode::Nearest);
    let background=Texture2D::from_rgba8(1,1,&[255,0,0,255]);
    let card=|z,cutout,texture|{
        let vertices=[(-1.,-1.,0.,1.), (1.,-1.,1.,1.), (1.,1.,1.,0.), (-1.,1.,0.,0.)]
            .map(|(x,y,u,v)| {
                let mut out=Vertex::new(x,y,z,u,v,WHITE);
                out.normal.x=cutout;
                out
            }).to_vec();
        Mesh{vertices,indices:vec![0,1,2,0,2,3],texture:Some(texture)}
    };
    clear_background(BLACK);
    set_camera(&Camera3D{position:vec3(0.,0.,3.),target:Vec3::ZERO,up:Vec3::Y,..Default::default()});
    gl_use_material(material);
    draw_mesh(&card(0.,1.,patch));
    // Draw the far card second: if the cutout wrote depth the red half disappears.
    draw_mesh(&card(-0.2,0.,background));
    gl_use_default_material();
    set_default_camera();
    let img=get_screen_data();
    let pixel=|x:usize,y:usize|img.get_image_data()[y*img.width as usize+x];
    let x=img.width as usize/2;
    let y=img.height as usize/2;
    assert_eq!(pixel(x-30,y),[255,0,0,255]);
    assert_eq!(pixel(x+30,y),[0,255,0,255]);
}

#[test]
#[ignore = "requires an X11 display, original Java assets and MC_OAK_PREVIEW output path"]
fn oak_native_mesh_capture() {
    use crate::chunk::Section;
    let path=std::env::var_os("MC_OAK_PREVIEW").unwrap();
    let done=Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saved=done.clone();
    macroquad::Window::from_config(Conf {
        window_title: "Block model render test".into(), window_width: 900, window_height: 520,
        ..Default::default()
    }, async move {
        let path_jar = jar_path().unwrap();
        let models = Arc::new(BlockModels::from_jar(&path_jar).unwrap());
        let mut world = World::with_models(models);
        let mut blocks = vec![0;4096];
        for (x,id) in [16005, 16011, 200, 2, 17, 2413, 17854, 6864].into_iter().enumerate() {
            blocks[x*2+1+6*16+8*256]=id;
        }
        let col=Column{x:0,z:0,sections:vec![Section{blocks,biomes:vec![0;64],non_air:8,fluids:0}]};
        world.load_at(&col,0,0);
        let atlas = atlas(&world.models);
        let meshes = world.region(&atlas,0,0,16);
        assert!(meshes.iter().map(|m|m.indices.len()).sum::<usize>()>=8*36);
        for f in 0..5 {
            clear_background(Color::from_rgba(54,73,92,255));
            set_camera(&Camera3D{position:vec3(8.5,14.2,17.),target:vec3(8.5,8.4,6.5),up:Vec3::Y,
                fovy:60f32.to_radians(),..Default::default()});
            for m in &meshes {draw_mesh(m);}
            set_default_camera();
            if f==4 {
                let image=get_screen_data();
                let changed=image.bytes.chunks_exact(4).filter(|p|p[..3]!=[54,73,92]).count();
                assert!(changed>3000, "models not visible: {changed} pixels");
                image.export_png(&path.to_string_lossy());
                verify_native_cutout(&terrain_material().unwrap());
                saved.store(true,std::sync::atomic::Ordering::SeqCst);
                break;
            }
            next_frame().await;
        }
    });
    assert!(done.load(std::sync::atomic::Ordering::SeqCst));
}


#[test]
#[ignore = "requires spruce Java oracle output"]
fn java_spruce_collision_and_target_contract() {
    let hits=std::fs::read_to_string(std::env::var_os("MC_SPRUCE_HITS").unwrap()).unwrap();
    let rays=std::fs::read_to_string(std::env::var_os("MC_SPRUCE_RAYS").unwrap()).unwrap();
    check_collision_rows(&hits,86);
    check_target_rows(&rays,1032);
}

#[test]
#[ignore = "requires Java weight fixtures and original Java 26.4.1 assets"]
fn weighted_block_models_keep_their_variant_after_recenter() {
    use crate::chunk::Section;
    let jar = std::env::var_os("MC_JAR").unwrap();
    let mut world=World::with_models(Arc::new(BlockModels::from_jar(PathBuf::from(jar).as_path()).unwrap()));
    let rows=std::fs::read_to_string(std::env::var_os("MC_WEIGHTED_POS").unwrap()).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for row in rows.lines().take(64) {
        let v = row.split_whitespace().map(|n|n.parse::<i64>().unwrap()).collect::<Vec<_>>();
        let (id,x,y,z,expected)=(v[0] as u32,v[1] as i32,v[2] as i32,v[3] as i32,v[5] as usize);
        let empty=||Section{blocks:vec![0;4096],biomes:vec![0;64],non_air:0,fluids:0};
        let j=((y+64)&15)*256+(z&15)*16+(x&15);
        let mut sections=(0..=((y+64)>>4)).map(|_|empty()).collect::<Vec<_>>();
        let section=sections.last_mut().unwrap();
        section.non_air=1;
        section.blocks[j as usize]=id;
        let c=Column{x:x>>4,z:z>>4,sections};
        for (px,pz) in [(0,0),(32,64)] {
            world.load_at(&c,px,pz);
            let p=ivec3(px+(x&15),y+64,pz+(z&15));
            assert_eq!(world.model_cells[&index(p).unwrap()],(id,expected),"world pos {x}/{y}/{z}");
            world.clear_column(px,pz);
        }
        seen.insert(expected);
    }
    assert_eq!(seen.len(),4);
}

#[test]
#[ignore = "requires original Java 26.4.1 assets"]
fn all_static_atlas_sprites_use_their_own_pixels_and_uv() {
    let path=jar_path().unwrap();
    let models=BlockModels::from_jar(&path).unwrap();
    let mut jar=zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let (layout,pixels,base,extra)=atlas_pixels(&models);
    assert_eq!(base,BASE_TEXTURES.len());
    assert_eq!(extra,models.textures.len()-BASE_TEXTURES.len());
    assert!(layout.rows>1);
    let stride=layout.cols*16;
    for (i,key) in models.textures.iter().enumerate() {
        let mut png=Vec::new();
        jar.by_name(&format!("assets/minecraft/textures/{key}.png")).unwrap().read_to_end(&mut png).unwrap();
        let image=Image::from_file_with_format(&png,Some(ImageFormat::Png)).unwrap();
        let (ox,oy)=layout.texel(i);
        for y in 0..16 {
            let at=((oy+y)*stride+ox)*4;
            assert_eq!(pixels[at..at+64],image.bytes[y*64..(y+1)*64],"{key} row {y}");
        }
        let lo=layout.uv(i,0.,0.);
        let hi=layout.uv(i,1.,1.);
        assert_eq!((lo.x*stride as f32).floor() as usize,ox);
        assert_eq!((lo.y*(layout.rows*16) as f32).floor() as usize,oy);
        assert_eq!((hi.x*stride as f32).floor() as usize,ox+15);
        assert_eq!((hi.y*(layout.rows*16) as f32).floor() as usize,oy+15);
    }
}

#[test]
fn flat_preview_loads_local_layers_and_keeps_saved_placement(){
    let mut w=World::new();
    let edits=crate::offline::Edits::from([([64,4,64],8),([65,3,64],0)]);
    w.flat(&edits);
    for (y,tile) in crate::offline::FLAT_TILES.into_iter().enumerate() {
        assert_eq!(w.get(ivec3(5,y as i32,6)),tile);
    }
    assert_eq!(w.get(ivec3(64,4,64)),8);
    assert_eq!(w.get(ivec3(65,3,64)),0);
    let hit=w.pick_block(vec3(64.5,8.,64.5),vec3(64.5,1.,64.5)).unwrap();
    assert_eq!(hit.pos,ivec3(64,4,64));
    assert_eq!(hit.face,1);
    assert!(w.hits(vec3(64.5,6.1,64.5)));
}

#[test]
#[ignore = "requires Java save and original model/biome assets"]
fn tinted_grass_uses_saved_biomes_and_original_quad_flags(){
    let dir=PathBuf::from(std::env::var_os("MC_SAVE_FIXTURE").unwrap());
    let jar=jar_path().unwrap();
    let mut snapshot=crate::java_save::open(&dir).unwrap();
    let db=Colors::load(&jar).unwrap();
    let grid=Arc::new(TintGrid::new(&db,Some(&mut snapshot)));
    let mut w=World::with_models(Arc::new(BlockModels::from_jar(&jar).unwrap()));
    w.tint=Some(grid.clone());
    let c=&snapshot.columns[0];
    let x=c.x*16-snapshot.origin[0];
    let z=c.z*16-snapshot.origin[1];
    w.load_at(c,x,z);
    let quads=&w.models.quads[&9][0].quads;
    assert_eq!(quads.iter().filter(|q|q.tint==Some(0)).count(),5);
    assert_eq!(quads.iter().filter(|q|q.tint.is_none()).count(),5);
    let mut seen=std::collections::BTreeSet::new();
    for dx in [0,3,6,9,12,15]{
        let p=ivec3(x+dx,144,z+8);
        let vertices=w.model_vertices(p,AtlasLayout::new(w.models.textures.len())).unwrap();
        let top=vertices.chunks_exact(4).find(|v|v.iter().all(|v|v.position.y==145.)).unwrap();
        let color:[u8;4]=lit(grid.sample(p,false),1.).into();
        assert_eq!(top[0].color,color);
        seen.insert(color);
    }
    assert!(seen.len()>=4,"world grass should vary with original biome colors");
}

#[test]
#[ignore="uses original Java leaf tint registrations"]
fn java_leaf_tint_registrations() {
    let rows=std::fs::read_to_string(std::env::var_os("MC_LEAF_TINTS").unwrap()).unwrap();
    let mut lines=rows.lines();
    assert_eq!(lines.next().unwrap().parse::<f32>().unwrap(),CUTOUT_THRESHOLD);
    let mut count=0;
    for row in lines {
        let f=row.split_ascii_whitespace().collect::<Vec<_>>();
        let got=leaf_tint_rule(f[0].parse().unwrap());
        let want=if f[2]=="foliage"{LeafTint::Biome}else{LeafTint::Solid(u32::from_str_radix(f[2],16).unwrap())};
        assert_eq!(got,want,"{row}");
        count+=1;
    }
    assert_eq!(count,392);
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum LeafTint {Biome,Solid(u32)}
fn leaf_tint_rule(state:u32)->LeafTint {
    match state {
        267..=294|351..=406|435..=462|491..=518=>LeafTint::Biome,
        295..=322=>LeafTint::Solid(0x619961),
        323..=350=>LeafTint::Solid(0x80a755),
        _=>LeafTint::Solid(0xffffff),
    }
}
