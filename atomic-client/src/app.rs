use crate::{
    BlockAt, World,
    creative_palette::{
        self, Event as PaletteEvent, Input as PaletteInput, Layout as PaletteLayout, Palette,
        Selection,
    },
    hit,
    motion::{Action as MotionAction, Held, Input as MotionInput, Motion},
    hotbar::{self, BarLayout},
    read_texture,
    render_assets::{ArtInput, GpuArt, face_tint},
    shared_cubes::{Channel as SharedChannel, Face},
};
use macroquad::prelude::*;
use std::path::PathBuf;
use std::time::Instant;
#[path = "stream_mesh264.rs"]
mod stream_mesh264;
use stream_mesh264::{Column, ColumnMeshes, WIDTH, affected_columns};

/// Final 26.4 ordinary Creative block range: the admitted player base 4.5
/// plus the Creative mode's +0.5 additive attribute modifier. The separate
/// server packet validation buffer is not the client targeting distance.
pub(crate) const CREATIVE_BLOCK_REACH:f64=crate::player_profile264::BLOCK_REACH+0.5;
fn creative_target(world:&World,eye:[f32;3],look:[f32;3])->Option<crate::Target>{
    if !world.is_streaming(){return hit(world,eye,look,6.);}
    let target=crate::slab_practice::select(world,eye.map(f64::from),look.map(f64::from),CREATIVE_BLOCK_REACH)?;
    let neighbor=target.hit.face.and_then(|face|{
        let mut c=target.cell;c[face.axis]+=if face.positive{1}else{-1};
        world.resident_action_cell(c).then_some(c)
    });
    Some((target.cell,neighbor))
}

pub fn config() -> Conf {
    Conf {
        window_title: "Atomic Client".into(),
        window_width: 1000,
        window_height: 680,
        ..Default::default()
    }
}

fn vertical_span(world: &World, cell: crate::Cell, channel: SharedChannel) -> [f32; 2] {
    if let Some(BlockAt::Native(id,_))=world.block_at(cell){
        if channel==SharedChannel::Occlusion&&!atomic_voxelgen::block::is_opaque(id){return [0.,0.]}
        let h=if atomic_voxelgen::block::is_water(id){0.90}else if atomic_voxelgen::block::is_plant(id){0.55}else{1.};
        return [0.,h];
    }
    if let Some(BlockAt::Shared(cube)) = world.block_at(cell) {
        return cube.bounds(channel).map_or([0., 0.], |bounds| {
            let [lo, hi] = bounds.endpoints();
            [lo[1] as f32, hi[1] as f32]
        });
    }
    world.slab(cell).map_or([0., 1.], |kind| {
        let [lo, hi] = kind.shape().endpoints();
        [lo[1] as f32, hi[1] as f32]
    })
}

fn visible_face_spans(
    world: &World,
    cell: crate::Cell,
    normal: crate::Cell,
) -> [Option<[f32; 2]>; 2] {
    let own @ [low, high] = vertical_span(world, cell, SharedChannel::Visual);
    let next = std::array::from_fn(|i| cell[i] + normal[i]);
    // Water is passable, so the solidity early-return below used to emit
    // internal faces between neighboring water cells.
    if let (Some(BlockAt::Native(a,_)),Some(BlockAt::Native(b,_)))=(world.block_at(cell),world.block_at(next)){
        if atomic_voxelgen::block::is_water(a)&&atomic_voxelgen::block::is_water(b){return [None,None]}
    }
    if !world.solid(next) || world.gate(next).is_some() {
        return [Some(own), None];
    }
    if let (Some(BlockAt::Native(a,_)),Some(BlockAt::Native(b,_)))=(world.block_at(cell),world.block_at(next)){
        if atomic_voxelgen::block::occludes(a,b){return [None,None]}
    }
    let [a, b] = vertical_span(world, next, SharedChannel::Occlusion);
    if a == b { return [Some(own), None]; }
    match normal[1] {
        1 if high == 1. && a == 0. => [None, None],
        -1 if low == 0. && b == 1. => [None, None],
        0 => [
            (low < a.min(high)).then_some([low, a.min(high)]),
            (b.max(low) < high).then_some([b.max(low), high]),
        ],
        _ => [Some(own), None],
    }
}

pub(crate) fn draw_gates(world: &World, textures: &GpuArt) {
    let (_, tile, _) = textures.face(crate::Material::OakFenceGate, [0, 0, 1], crate::Axis::Y);
    for (cell, state) in world.gates() {
        for b in state.model() {
            let [lo, hi] = b
                .at(cell)
                .endpoints()
                .map(|p| Vec3::from_array(p.map(|x| x as f32)));
            draw_cube((lo + hi) * 0.5, hi - lo, Some(tile), WHITE);
        }
    }
}

pub(crate) fn draw_target_outline(world: &World, cell: crate::Cell) {
    if let Some(gate) = world.gate(cell) {
        for b in gate
            .shape()
            .boxes(crate::geometry::thin::Channel::Selection)
        {
            let [lo, hi] = b
                .at(cell)
                .endpoints()
                .map(|p| Vec3::from_array(p.map(|x| x as f32)));
            draw_cube_wires((lo + hi) * 0.5, (hi - lo) + Vec3::splat(0.005), BLACK);
        }
    } else if let Some(BlockAt::Shared(_)) = world.block_at(cell) {
        if let Some(shape) = world.shape(cell) {
            let [lo, hi] = shape
                .endpoints()
                .map(|pos| Vec3::from_array(pos.map(|n| n as f32)));
            draw_cube_wires((lo + hi) * 0.5, hi - lo + Vec3::splat(0.005), BLACK);
        }
    } else if let Some(shape) = world.slab(cell) {
        let [lo, hi] = shape
            .shape()
            .at(cell)
            .endpoints()
            .map(|pos| Vec3::from_array(pos.map(|n| n as f32)));
        draw_cube_wires((lo + hi) * 0.5, hi - lo + Vec3::splat(0.005), BLACK);
    } else {
        draw_cube_wires(
            Vec3::from_array(cell.map(|x| x as f32 + 0.5)),
            Vec3::splat(1.005),
            BLACK,
        );
    }
}

// Local ambient occlusion sampled in the layer just outside the visible
// surface. Quarter-block offsets distinguish both sides of a slab seam.
fn casts_shadow(world: &World, sample: Vec3) -> bool {
    let base = sample.floor();
    let cell = base.as_ivec3().to_array();
    if !world.solid(cell) || world.gate(cell).is_some() {
        return false;
    }
    let [lo, hi] = vertical_span(world, cell, SharedChannel::Occlusion);
    (lo..hi).contains(&(sample.y - base.y))
}

fn corner_occlusion(world: &World, position: Vec3, normal: crate::Cell, corner: [f32; 3]) -> usize {
    let n = Vec3::from_array(normal.map(|v| v as f32));
    let p = position + n * 0.25;
    let (u, v) = match normal {
        [0, _, 0] => (Vec3::X, Vec3::Z),
        [0, 0, _] => (Vec3::X, Vec3::Y),
        _ => (Vec3::Y, Vec3::Z),
    };
    let side = Vec3::from_array(corner) * 0.5 - Vec3::splat(0.25);
    let (a, b) = (u * side, v * side);
    let left = casts_shadow(world, p + a - b);
    let right = casts_shadow(world, p - a + b);
    if left && right {
        3
    } else {
        usize::from(left || right) + usize::from(casts_shadow(world, p + a + b))
    }
}

// Choose the diagonal across the less occluded pair of vertices to avoid
// a hard dark crease across the face. Both orders keep the same winding.
fn face_indices(base: u16, occlusion: [usize; 4]) -> [u16; 6] {
    if occlusion[0] + occlusion[2] > occlusion[1] + occlusion[3] {
        [0, 1, 3, 1, 2, 3]
    } else {
        [0, 1, 2, 0, 2, 3]
    }
    .map(|i| base + i)
}

const AMBIENT: [[f32; 3]; 4] = [
    [1., 1., 1.],
    [0.89, 0.90, 0.93],
    [0.78, 0.80, 0.85],
    [0.65, 0.69, 0.76],
];

pub(crate) fn mesh(world: &World, textures: &GpuArt) -> Vec<Mesh> {
    let (meshes, cross_count)=mesh_cells(world, textures, world.cells());
    report_cross_plants(world,cross_count);
    meshes
}

fn report_cross_plants(world:&World,cross_count:usize) {
    if world.terrain.is_some() && std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1") {
        eprintln!("Atomic seeded cross-plants drawn: {cross_count}");
    }
}

fn mesh_cells(world: &World, textures: &GpuArt, cells:impl IntoIterator<Item=crate::Cell>) -> (Vec<Mesh>,usize) {
    let mut result = Vec::new();
    let mut cross_count=0;
    let new_mesh = |tex: &Texture2D| Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        texture: Some(tex.clone()),
    };
    let mut buckets: Vec<_> = textures.surfaces().map(&new_mesh).collect();
    let faces = [
        (
            [1, 0, 0],
            [[1., 1., 0.], [1., 1., 1.], [1., 0., 1.], [1., 0., 0.]],
            0.79,
        ),
        (
            [-1, 0, 0],
            [[0., 1., 1.], [0., 1., 0.], [0., 0., 0.], [0., 0., 1.]],
            0.79,
        ),
        (
            [0, 1, 0],
            [[0., 1., 0.], [1., 1., 0.], [1., 1., 1.], [0., 1., 1.]],
            1.00,
        ),
        (
            [0, -1, 0],
            [[1., 0., 0.], [0., 0., 0.], [0., 0., 1.], [1., 0., 1.]],
            0.60,
        ),
        (
            [0, 0, 1],
            [[1., 1., 1.], [0., 1., 1.], [0., 0., 1.], [1., 0., 1.]],
            0.89,
        ),
        (
            [0, 0, -1],
            [[0., 1., 0.], [1., 1., 0.], [1., 0., 0.], [0., 0., 0.]],
            0.89,
        ),
    ];
    for [x, y, z] in cells {
        let block = world.block_at([x, y, z]).expect("mesh cell is occupied");
        if matches!(block, BlockAt::Legacy(crate::Material::OakFenceGate)) {
            continue;
        }
        if let BlockAt::Native(id,state)=block{if atomic_voxelgen::block::is_plant(id){
            cross_count+=1;
            let (index,tex,_)=textures.native_face(id,state,[0,1,0]);
            let m=&mut buckets[index];if m.vertices.len()>=800{result.push(std::mem::replace(m,new_mesh(tex)));}
            for q in crate::seeded_visual264::cross([x,y,z]){
                let base=m.vertices.len() as u16;
                for (point,(u,v)) in q.into_iter().zip(crate::seeded_visual264::CROSS_UV){
                    m.vertices.push(Vertex::new2(point,vec2(u,v),WHITE));
                }m.indices.extend([base,base+1,base+2,base,base+2,base+3]);
            }continue;
        }}
        let axis = world.wood_axis([x, y, z]).unwrap_or_default();
        let along = axis.component();
        for (dir, corners, light) in faces {
            let spans = visible_face_spans(world, [x, y, z], dir);
            if spans == [None, None] {
                continue;
            }
            let (index, texture, [red, green, blue]) = match block {
                BlockAt::Native(id,state) => textures.native_face(id,state,dir),
                BlockAt::Legacy(kind) => {
                    let (i, tex, source) = textures.face(kind, dir, axis);
                    (i, tex, face_tint(kind, source))
                }
                BlockAt::Shared(cube) => {
                    let face = match dir {
                        [1, 0, 0] => Face::PositiveX,
                        [-1, 0, 0] => Face::NegativeX,
                        [0, 1, 0] => Face::PositiveY,
                        [0, -1, 0] => Face::NegativeY,
                        [0, 0, 1] => Face::PositiveZ,
                        [0, 0, -1] => Face::NegativeZ,
                        _ => unreachable!("voxel mesh faces"),
                    };
                    let (i, tex, _) = textures.shared_face(cube.texture(face)).expect(
                        "the shared Creative texture index is built from the same registry",
                    );
                    (i, tex, [1.; 3])
                }
            };
            let vary_grass=textures.vary_stock_grass && dir==[0,1,0] && matches!(block,BlockAt::Legacy(crate::Material::Grass));
            let turn_bark =
                axis != crate::Axis::Y && dir[along] == 0 && corners[0][along] != corners[1][along];
            for [low, high] in spans.into_iter().flatten() {
                let m = &mut buckets[index];
                if m.vertices.len() >= 800 {
                    result.push(std::mem::replace(m, new_mesh(texture)));
                }
                let base = m.vertices.len() as u16;
                let mut occlusion = [0; 4];
                for (i, (p, uv)) in corners
                    .into_iter()
                    .zip([(0., 0.), (1., 0.), (1., 1.), (0., 1.)])
                    .enumerate()
                {
                    let local_y = if p[1] == 0. { low } else { high };
                    let position = vec3(x as f32 + p[0], y as f32 + local_y, z as f32 + p[2]);
                    let v = if dir[1] == 0 { 1. - local_y } else { uv.1 };
                    let uv = if turn_bark { (v, uv.0) } else { (uv.0, v) };
                    let (uv, [r,g,b])=if vary_grass {
                        (crate::atelier264::grass_uv([x,y,z],uv),
                         crate::atelier264::grass_colour(x+p[0] as i32,z+p[2] as i32))
                    } else {(uv,[1.;3])};
                    occlusion[i] = corner_occlusion(world, position, dir, p);
                    let [ar, ag, ab] = if world.terrain.is_some(){ [[1.;3],[0.80;3],[0.62;3],[0.45;3]][occlusion[i]] }else{ AMBIENT[occlusion[i]] };
                    let mut vertex=Vertex::new2(
                        position,
                        vec2(uv.0, uv.1),
                        Color::new(light * red*r*ar, light * green*g*ag, light * blue*b*ab, 1.),
                    );
                    if matches!(block,BlockAt::Native(atomic_voxelgen::block::WATER,_)){vertex.normal=vec4(dir[0] as f32,dir[1] as f32,dir[2] as f32,1.);}
                    m.vertices.push(vertex);
                }
                m.indices.extend(face_indices(base, occlusion));
            }
        }
    }
    result.extend(buckets.into_iter().filter(|m| !m.vertices.is_empty()));
    (result,cross_count)
}

/// Native geometry is owned per active signed column. A window commit drops
/// only retired columns, retains untouched GPU input, and spreads new/remesh
/// work over subsequent presented frames. No whole-world traversal on V2 edits.
pub(crate) struct SceneMesh {
    legacy: Vec<Mesh>,
    columns: ColumnMeshes<Vec<Mesh>>,
    trace: bool,
    presented: Instant,
}

impl SceneMesh {
    pub(crate) fn new(world:&World,textures:&GpuArt)->Self {
        let mut this=Self{legacy:Vec::new(), columns:ColumnMeshes::default(),
            trace:world.is_streaming() && std::env::var("ATOMIC_TEST_STREAM").as_deref()==Ok("1"),
            presented:Instant::now()};
        if world.is_streaming() {
            // Receipt measures plants actually emitted by every initial
            // resident column, exactly once per plant (two crossed quads).
            let cross_count=world.stream_columns().into_iter().map(|col|
                this.build(world,textures,col)).sum();
            report_cross_plants(world,cross_count);
        } else {this.legacy=mesh(world,textures);}
        this.presented=Instant::now();
        this
    }
    fn build(&mut self,world:&World,textures:&GpuArt,col:Column)->usize {
        self.columns.pending.remove(&col);
        let (meshes,cross_count)=mesh_cells(world,textures,world.render_cells_in_column(col));
        self.columns.ready.insert(col,meshes);
        cross_count
    }
    fn near(feet:[f32;3])->Column {
        [(feet[0].floor() as i32).div_euclid(WIDTH),(feet[2].floor() as i32).div_euclid(WIDTH)]
    }
    pub(crate) fn poll(&mut self,world:&mut World,textures:&GpuArt,feet:[f32;3]) {
        if !world.is_streaming(){return}
        let started=Instant::now();
        let delta=world.poll_stream_window(feet);
        if let Some(ref d)=delta {self.columns.commit(&d.added,&d.removed,&d.remesh);}
        let built=self.columns.next(Self::near(feet));
        if let Some(col)=built {self.build(world,textures,col);}
        if self.trace && (delta.is_some() || built.is_some()) {
            eprintln!("Atomic stream mesh: {}",serde_json::json!({
                "added":delta.as_ref().map_or(&[][..],|d|d.added.as_slice()),
                "removed":delta.as_ref().map_or(&[][..],|d|d.removed.as_slice()),
                "remesh":delta.as_ref().map_or(&[][..],|d|d.remesh.as_slice()),
                "built":built,"ms":started.elapsed().as_secs_f64()*1000.,
            }));
        }
    }
    pub(crate) fn edit(&mut self,world:&World,textures:&GpuArt,cells:&[crate::Cell]) {
        if !world.is_streaming(){self.legacy=mesh(world,textures); return;}
        let active=world.stream_columns();
        let mut affected=std::collections::BTreeSet::new();
        for &cell in cells{affected.extend(affected_columns(cell).into_iter().filter(|c|active.contains(c)));}
        for &cell in cells {
            let col=[cell[0].div_euclid(WIDTH),cell[2].div_euclid(WIDTH)];
            if affected.remove(&col){self.build(world,textures,col);}
        }
        self.columns.pending.extend(affected);
        if self.trace {
            for cell in cells {
                eprintln!("Atomic stream edit: {}",serde_json::json!({"cell":cell,"columns":active}));
            }
        }
    }
    pub(crate) fn iter(&self)->impl Iterator<Item=&Mesh> {
        self.legacy.iter().chain(self.columns.ready.values().flat_map(|ms|ms.iter()))
    }
    pub(crate) fn len(&self)->usize { self.legacy.len()+self.columns.ready.values().map(Vec::len).sum::<usize>() }
    pub(crate) fn presented(&mut self,world:&World,feet:[f32;3],flying:bool) {
        if !self.trace{return}
        let now=Instant::now();
        let dt_ms=(now-self.presented).as_secs_f64()*1000.;
        self.presented=now;
        eprintln!("Atomic stream frame: {}",serde_json::json!({
            "feet":feet,"dt_ms":dt_ms,"columns":world.stream_columns(),
            "mesh_ready":self.columns.ready.keys().copied().collect::<Vec<_>>(),
            "mesh_queued":self.columns.pending.iter().copied().collect::<Vec<_>>(),"flying":flying,
        }));
    }
}

pub async fn error_screen(message: &str) {
    loop {
        clear_background(Color::from_rgba(24, 27, 38, 255));
        draw_text(
            "Atomic Client could not open the world",
            20.,
            46.,
            28.,
            WHITE,
        );
        draw_text(message, 20., 85., 18., LIGHTGRAY);
        draw_text("Esc: exit", 20., 120., 18., LIGHTGRAY);
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        next_frame().await;
    }
}

pub(crate) fn upload(pixels: &image::RgbaImage) -> Texture2D {
    let tex = Texture2D::from_rgba8(
        pixels.width() as u16,
        pixels.height() as u16,
        pixels.as_raw(),
    );
    tex.set_filter(FilterMode::Nearest);
    tex
}

pub async fn play(path: PathBuf, texture: Option<PathBuf>) {
    play_in_menu(path, texture, false).await
}

pub async fn play_in_menu(path: PathBuf, texture: Option<PathBuf>, return_to_client: bool) {
    play_with_view(
        path,
        texture,
        return_to_client,
        crate::ClientView::default(),
    )
    .await
}

pub async fn play_with_view(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    view: crate::ClientView,
) {
    play_with_art(path, texture, return_to_client, view, ArtInput::default()).await
}

fn save_creative_status(
    world: &World,
    path: &std::path::Path,
    feet: Vec3,
) -> Result<(), crate::Failure> {
    world.save_creative(path)?;
    eprintln!(
        "Atomic creative: saved feet {:.5},{:.5},{:.5}",
        feet.x, feet.y, feet.z
    );
    Ok(())
}

pub async fn play_with_art(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    view: crate::ClientView,
    art: ArtInput,
) {
    play_with_art_and_font(path, texture, return_to_client, view, art, None).await;
}

pub async fn play_with_art_and_font(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    view: crate::ClientView,
    art: ArtInput,
    ui_font: Option<&Font>,
) {
    play_with_profile(path, texture, return_to_client, view, art, ui_font, None).await
}

pub async fn play_with_profile(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    mut view: crate::ClientView,
    art: ArtInput,
    ui_font: Option<&Font>,
    skin: Option<&image::RgbaImage>,
) {
    // Legacy standalone callers without the installed UI face use the
    // English fallback instead of drawing unsupported glyphs as boxes.
    let mut russian = view.russian && ui_font.is_some();
    let mut world = match World::open_creative(&path) {
        Ok(world) => world,
        Err(e) => {
            eprintln!("Atomic creative: world rejected: {e}");
            error_screen(&e.to_string()).await;
            return;
        }
    };
    let mut status = String::new();
    let legacy = texture.and_then(|path| match read_texture(&path) {
        Ok(pixels) => Some(pixels),
        Err(_) => {
            status = "ground.png could not be loaded; using bundled texture".into();
            None
        }
    });
    let mut textures = GpuArt::new_with_shared(&art, legacy.as_ref());
    let mut palette = Palette::new();
    let restored=world.restored_creative_hotbar();
    let mut selected=0;
    let has_restored=restored.is_some();
    if let Some((slots,index))=restored {
        palette.slots=slots;selected=index;
    }
    let mut icon = hotbar::icon_mesh();
    // Scope the native timed button subscription to this ordinary Creative
    // world. Every return/error/save path drops it before another menu/world.
    struct TimedJumpGuard;
    impl Drop for TimedJumpGuard {fn drop(&mut self){macroquad::miniquad::timed_button::disarm();}}
    let _timed_jump_guard=TimedJumpGuard;
    let mut player = crate::movement::Player::for_opened_world(&world);
    let (mut yaw,mut pitch)=crate::exploration264::opening_angles(&world,player.eye());
    let mut avatar = crate::motion::Avatar::new(skin);
    let mut motion = Motion::new(player.position(), yaw, pitch, palette.slots[selected].map(Held::from));
    motion.apply_view(view);
    use crate::controls264::Action as Bind;
    let mut tick_carry = 0_f64;
    let mut captured = return_to_client && view.pause_menu.is_some();
    let mut gameplay_pointer=crate::gameplay_pointer::GameplayPointer::new(true,captured);
    let mut debug_overlay=false;
    if world.terrain.is_some(){textures.load_native_tiles();}
    let hud=world.terrain.is_some().then(crate::hud_hybrid264::Hud::load);
    let mut notice=crate::hud_hybrid264::Notice::default();
    let terrain_shader=world.terrain.is_some().then(crate::seeded_visual264::terrain_material);
    let mut geometry = SceneMesh::new(&world, &textures);
    // Initial restored label begins after potentially slow geometry upload.
    let mut last_selection=has_restored.then(get_time);
    let mut probe=crate::exploration264::FrameProbe::new(&world);
    let view_probe=std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1");
    let mut previous_view=None;
    let mut previous_container=None;
    let hotbar_probe=view_probe&&std::env::var("ATOMIC_TEST_HOTBAR").as_deref()==Ok("1");
    let mut previous_hotbar=None;
    let stream_sight=world.is_streaming() && std::env::var("ATOMIC_TEST_SIGHT").as_deref()==Ok("1");
    let mut last_trace=-1f64;
    loop {
        let window = vec2(screen_width(), screen_height());
        let layout = PaletteLayout::new(window);
        let pointer = Vec2::from(mouse_position());
        let left_pressed = is_mouse_button_pressed(MouseButton::Left);
        let binds = crate::controls264::active();
        let focus_move = i32::from(is_key_pressed(KeyCode::Right))
            - i32::from(is_key_pressed(KeyCode::Left))
            + 6 * (i32::from(is_key_pressed(KeyCode::Down))
                - i32::from(is_key_pressed(KeyCode::Up)));
        let wheel_page=if palette.is_open() && layout.contains(pointer) {
            let wheel=mouse_wheel().1;
            i32::from(wheel<0.)-i32::from(wheel>0.)
        }else{0};
        let page_delta=i32::from(is_key_pressed(KeyCode::PageDown))-i32::from(is_key_pressed(KeyCode::PageUp))+wheel_page;
        let event = palette.frame(
            &layout,
            PaletteInput {
                toggle: binds.pressed(Bind::Inventory),
                escape: is_key_pressed(KeyCode::Escape),
                clicked: left_pressed.then_some(pointer),
                move_focus: focus_move,
                accept: is_key_pressed(KeyCode::Enter),
                page_delta,
            },
            selected,
        );
        let world_input = event == PaletteEvent::World;
        match event {
            PaletteEvent::Opened => {
                gameplay_pointer.set(false);
                let label = if russian {
                    "ru / bundled UI font"
                } else {
                    "en"
                };
                eprintln!("Atomic creative: palette open ({label})");
            }
            PaletteEvent::Closed => {
                gameplay_pointer.set(captured);
            }
            PaletteEvent::Chosen(slot) => {
                selected = slot;
                last_selection = Some(get_time());
                if let Some(cube) = palette.slots[slot].and_then(Selection::shared) {
                    eprintln!(
                        "Atomic creative: selected {} in slot {}",
                        cube.atomic_key(),
                        slot + 1
                    );
                }
            }
            _ => {}
        }
        let pause_requested = world_input && view.pause_menu.is_some() && is_key_pressed(KeyCode::Escape);
        let world_input = world_input && !pause_requested;
        if world_input && !captured && is_key_pressed(KeyCode::Escape) {
            macroquad::miniquad::timed_button::disarm();
            player.suspend_v2_input();
            gameplay_pointer.set(false);
            match crate::client_nav::ask_return(view).await {
                crate::client_nav::ReturnChoice::Stay => {}
                crate::client_nav::ReturnChoice::Leave => return,
                crate::client_nav::ReturnChoice::Save => {
                    player.remember(&mut world,yaw,pitch);
                    match world.remember_creative_hotbar(&palette.slots,selected)
                        .and_then(|()|save_creative_status(&world, &path, player.position())) {
                        Ok(()) => return,
                        Err(e) => status = format!("Save failed: {e}"),
                    }
                }
            }
            if view.pause_menu.is_some(){
                view=view.resumed(); motion.apply_view(view); russian=view.russian && ui_font.is_some();
                gameplay_pointer.set(captured);
                motion.reset(player.position(),yaw,pitch,palette.slots[selected].map(Held::from));
                continue;
            }
        }
        let mut just_grabbed = false;
        if world_input && is_key_pressed(KeyCode::Escape) && captured {
            captured = false;
            gameplay_pointer.set(false);
        } else if world_input && is_key_pressed(KeyCode::Enter) && !captured {
            captured = true;
            just_grabbed = true;
            gameplay_pointer.set(true);
        }
        if world_input && captured && !just_grabbed {
            let delta = mouse_delta_position();
            yaw = (yaw - delta.x * screen_width() * 0.0016).rem_euclid(std::f32::consts::TAU);
            pitch = (pitch + delta.y * screen_height() * 0.0016).clamp(-1.54, 1.54);
        }
        let hotbar = BarLayout::new(window);
        if world_input && !just_grabbed {
            let next = hotbar.select(
                selected,
                captured,
                |k| binds.slot_pressed(k),
                mouse_wheel().1,
                left_pressed.then_some(pointer),
            );
            if next != selected {
                selected = next;
                last_selection = Some(get_time());
            }
        }
        let planar = vec3(yaw.sin(), 0., -yaw.cos());
        let forward = planar * pitch.cos() + Vec3::Y * pitch.sin();
        if world_input && captured {
            let right = planar.cross(Vec3::Y);
            let dir = planar * binds.axis(Bind::Forward, Bind::Back)
                + right * binds.axis(Bind::Right, Bind::Left);
            if world.is_streaming(){
                if !just_grabbed{
                    use crate::controls264::Button;
                    use macroquad::miniquad::timed_button::{self,Button as NativeButton};
                    let watched=match binds.get(Bind::Jump){
                        Button::Key(k)=>Some(NativeButton::Key(k)),
                        Button::Mouse(k)=>Some(NativeButton::Mouse(k)),
                        Button::None=>None,
                    };
                    let jump=binds.sample(Bind::Jump);
                    if let Some(batch)=timed_button::take(watched) {
                        #[cfg(feature="candidate-flight-time264")]
                        {
                            let down=match binds.get(Bind::Sneak) {
                                Button::Key(k)=>Some(NativeButton::Key(k)),Button::Mouse(k)=>Some(NativeButton::Mouse(k)),Button::None=>None,
                            };
                            let spans=macroquad::miniquad::timed_vertical::take(watched,down);
                            player.tick_creative_timed_vertical(&world,dir,jump,binds.down(Bind::Sneak),get_frame_time(),batch,spans);
                        }
                        #[cfg(not(feature="candidate-flight-time264"))]
                        player.tick_creative_native_actions(&world,dir,jump,binds.down(Bind::Sneak),get_frame_time(),batch);
                    } else {
                        // Backends without compatible timestamp source retain
                        // their existing frame-sampled path; no parity claim.
                        player.tick_creative_actions(&world,dir,jump,binds.down(Bind::Sneak),get_frame_time());
                    }
                } else {
                    macroquad::miniquad::timed_button::disarm();
                    player.suspend_v2_input();
                }
            }else{
                macroquad::miniquad::timed_button::disarm();
                // V1 and isolated historical Creative retain their existing
                // behavior, including the old recovery/flight key.
                let dir=dir+Vec3::Y*(i32::from(binds.down(Bind::Jump))-i32::from(is_key_down(KeyCode::LeftShift)))as f32;
                if is_key_pressed(KeyCode::F){player.toggle(&world);}
                player.tick(&world,dir,binds.pressed(Bind::Jump),get_frame_time());
            }
        }else if world.is_streaming(){
            macroquad::miniquad::timed_button::disarm();
            player.suspend_v2_input();
        }
        geometry.poll(&mut world,&textures,player.position().to_array());
        let pos = player.eye();
        let active = world_input && captured && !just_grabbed;
        if active {
            avatar.controls(binds);
            if is_key_pressed(KeyCode::F3){debug_overlay=!debug_overlay;}
        }
        if active && view.legacy_bobbing_shortcut(!return_to_client && world.terrain.is_none(),binds) && is_key_pressed(KeyCode::F7) {
            motion.bobbing = !motion.bobbing;
            status = if motion.bobbing { "View bobbing on" } else { "View bobbing off" }.into();
        }
        let target = creative_target(&world, pos.to_array(), forward.to_array());
        if stream_sight && last_trace+0.24<get_time() && captured {
            last_trace=get_time();
            let foot=player.position();let cell=target.map(|(c,_)|c).unwrap_or([i32::MIN;3]);
            eprintln!("Atomic sight: {:.4} {:.4} {:.4} {:.5} {:.5} {} {} {}",foot.x,foot.y,foot.z,yaw,pitch,cell[0],cell[1],cell[2]);
        }
        let mut action = if active && binds.pressed(Bind::Attack) && target.is_none() {
            MotionAction::Miss
        } else {
            MotionAction::Idle
        };
        if world_input
            && captured
            && !just_grabbed
            && let Some((cell, previous)) = target
        {
            let edited = if binds.pressed(Bind::Attack) {
                world.set(cell, false)
            } else if binds.pressed(Bind::Use)
                && let Some(p) = previous
                && player.can_place_in_world(&world,p)
            {
                match palette.slots[selected] {
                    Some(Selection::Legacy(kind)) => world.place_against(p, cell, kind),
                    Some(Selection::Shared(cube)) => world.place_shared_against(p, cell, cube),
                    None => false,
                }
            } else {
                false
            };
            if edited {
                action = if binds.pressed(Bind::Attack) { MotionAction::Broken } else { MotionAction::Placed };
                let changed=if binds.pressed(Bind::Attack){cell}else{previous.unwrap_or(cell)};
                geometry.edit(&world,&textures,&[changed]);
                status = "Edited; save from pause menu".into();
            }
        }

        clear_background(Color::from_rgba(110, 150, 178, 255));
        tick_carry += if pause_requested {0.} else {f64::from(get_frame_time().clamp(0., 0.1)) * 20.};
        let ticks = tick_carry as u16;
        tick_carry -= f64::from(ticks);
        let pose = motion.advance(MotionInput {
            feet: player.position(), yaw, pitch, flying: player.flying,
            grounded: active && crate::survival_app::dry_grounded(&player, &world),
            active, held: palette.slots[selected].map(Held::from), action, ticks, alpha: tick_carry,
        });
        let (camera, first_person) = avatar.camera(&world, pose, view, pos, forward);
        crate::seeded_visual264::between(&camera,geometry.iter(),terrain_shader.as_ref());
        draw_gates(&world, &textures);
        if terrain_shader.is_some() && !first_person {avatar.draw(pose, &textures, false);}
        crate::seeded_visual264::water_after_entities(&camera,geometry.iter(),terrain_shader.as_ref());
        if let Some((cell, _)) = target {
            draw_target_outline(&world, cell);
        }
        if terrain_shader.is_none() || first_person {avatar.draw(pose, &textures, first_person);}
        set_default_camera();
        let (x, y) = (screen_width() / 2., screen_height() / 2.);
        if first_person {
            if let Some(h)=&hud{h.crosshair(vec2(x,y),hotbar.ui_scale())}else{
            draw_line(x - 6., y, x + 6., y, 2., WHITE);
            draw_line(x, y - 6., x, y + 6., 2., WHITE);}
        }
        let normal_note=crate::client_nav::debug::notice(&status,russian);
        notice.draw(normal_note,ui_font);
        if debug_overlay && world_input {
            crate::client_nav::debug::draw(view,ui_font,&world,player.position(),target.map(|(c,_)|c),true,&status);
        }
        let alpha = last_selection.map_or(0., |time| {
            ((1.65 - (get_time() - time)) / 0.25).clamp(0., 1.) as f32
        });
        let tooltip = palette.slots[selected].map(|s| s.label(russian));
        hotbar.draw_contents(
            selected,
            (!captured && !palette.is_open()).then_some(pointer),
            tooltip.as_deref(),
            ui_font,
            alpha,
            hud.as_ref().map(|h|(h,None)),
            |i, p, size| match palette.slots[i] {
                Some(Selection::Legacy(kind)) => {
                    hotbar::draw_icon(&mut icon, &textures, kind, p, size)
                }
                Some(Selection::Shared(cube)) => {
                    creative_palette::draw_texture(cube, &textures, p, size * 0.78)
                }
                None => {}
            },
        );
        let container_frame=palette.draw(&layout, pointer, &textures, russian, ui_font,view_probe);
        if pause_requested {
            gameplay_pointer.set(false);
            match crate::client_nav::ask_return(view).await {
                crate::client_nav::ReturnChoice::Stay => {}
                crate::client_nav::ReturnChoice::Leave => return,
                crate::client_nav::ReturnChoice::Save => {
                    player.remember(&mut world,yaw,pitch);
                    match world.remember_creative_hotbar(&palette.slots,selected)
                        .and_then(|()|save_creative_status(&world, &path, player.position())) {
                        Ok(()) => return,
                        Err(e) => status = format!("Save failed: {e}"),
                    }
                }
            }
            if view.pause_menu.is_some(){
                view=view.resumed(); motion.apply_view(view); russian=view.russian && ui_font.is_some();
                gameplay_pointer.set(captured);
                motion.reset(player.position(),yaw,pitch,palette.slots[selected].map(Held::from));
                continue;
            }
        }
        let hotbar_frame=hotbar_probe.then(||serde_json::json!({
            "mode":"creative","selected":selected,"slots":palette.slots.map(|s|s.and_then(crate::hotbar_save264::selection_id)),
            "held":palette.slots[selected].and_then(crate::hotbar_save264::selection_id),
            "label":tooltip,"tooltip_visible":tooltip.is_some()&&alpha>0.,
            "language":if russian{"ru"}else{"en"}
        }));
        next_frame().await;
        if let Some(f)=hotbar_frame {crate::hotbar_save264::publish(&mut previous_hotbar,f);}
        geometry.presented(&world,player.position().to_array(),player.flying);
        if view_probe {
            crate::container_probe264::publish(&mut previous_container,container_frame);
            view.presented("creative",&camera,russian,motion.bobbing,&mut previous_view); }
        probe.observe(player.position().to_array());
    }
}

#[test]
fn hotbar_edit_save_and_reopen() {
    use crate::Material as BlockKind;
    let bar = BarLayout::new(vec2(1000., 680.));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("default.json");
    let mut world = World::starter();
    let player = crate::movement::Player::spawn(&world);
    let forward = vec3(0., -0.55_f32.sin(), -0.55_f32.cos()).to_array();
    for (key, kind) in [
        (KeyCode::Key1, BlockKind::Grass),
        (KeyCode::Key2, BlockKind::Dirt),
        (KeyCode::Key3, BlockKind::Stone),
        (KeyCode::Key4, BlockKind::Wood),
    ] {
        let selected = bar.select(2, true, |k| k == key, 0., None);
        assert_eq!(hotbar::material_at(selected), Some(kind));
        let (_, Some(cell)) = hit(&world, player.eye().to_array(), forward, 6.).unwrap() else {
            panic!()
        };
        assert!(player.can_place(cell) && hotbar::place_selected(&mut world, cell, selected));
        assert_eq!(
            hit(&world, player.eye().to_array(), forward, 6.).unwrap().0,
            cell
        );
        world.save(&path).unwrap();
        world = World::open(&path).unwrap();
        assert_eq!(world.material(cell), Some(kind));
        assert!(world.set(cell, false));
        world.save(&path).unwrap();
        world = World::open(&path).unwrap();
        assert!(!world.solid(cell));
    }
}

#[test]
fn slab_faces_draw_only_the_exposed_span() {
    use crate::{Material, geometry::SlabKind};
    let mut w = World::starter();
    let a = [0, 1, 0];
    let b = [1, 1, 0];
    assert!(w.put_slab(a, SlabKind::Bottom));
    assert!(w.put_slab(b, SlabKind::Top));
    assert_eq!(
        visible_face_spans(&w, a, [1, 0, 0]),
        [Some([0., 0.5]), None]
    );
    assert_eq!(
        visible_face_spans(&w, b, [-1, 0, 0]),
        [None, Some([0.5, 1.])]
    );
    assert!(w.set(b, false) && w.place(b, Material::Stone));
    assert_eq!(
        visible_face_spans(&w, b, [-1, 0, 0]),
        [None, Some([0.5, 1.])]
    );
    assert_eq!(visible_face_spans(&w, a, [1, 0, 0]), [None, None]);
    assert!(w.place([0, 2, 0], Material::Stone));
    assert_eq!(
        visible_face_spans(&w, a, [0, 1, 0]),
        [Some([0., 0.5]), None]
    );
    assert_eq!(visible_face_spans(&w, a, [0, -1, 0]), [None, None]);
}

#[test]
fn nature_water_real_seeds_have_exposed_surfaces_no_internal_faces_and_visible_bed() {
    use atomic_voxelgen::block::WATER;
    let normals=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
    let mut totals=[0;3];
    for seed in [42,43,-2026] {
        let w=World::for_exploration(seed).unwrap();
        for cell in w.cells() {
            if !matches!(w.block_at(cell),Some(BlockAt::Native(WATER,_))) {continue}
            for n in normals{
                let neighbor=std::array::from_fn(|i|cell[i]+n[i]);
                let spans=visible_face_spans(&w,cell,n);
                match w.block_at(neighbor){
                    Some(BlockAt::Native(WATER,_))=>{
                        assert_eq!(spans,[None,None],"seed {seed:?}, cell {cell:?}");
                        totals[0]+=1;
                    }
                    None=>{
                        assert!(spans[0].is_some());
                        totals[1]+=1;
                    }
                    Some(BlockAt::Legacy(_)) if n[1]==-1=>{
                        assert!(visible_face_spans(&w,neighbor,[0,1,0])[0].is_some(),"water bed is hidden");
                        totals[2]+=1;
                    }
                    _=>{}
                }
            }
        }
    }
    assert!(totals.iter().all(|n|*n>0),"{totals:?}");
}
#[test]
fn temporary_geology_mesh_uses_exposed_faces_not_buried_cubes() {
    let (mut w,_)=crate::survival::Survival::new_ordinary_v14().unwrap();
    // Exactly the production mesher's face-visibility decisions, without GPU
    // allocations/context. Timings are local CPU traversal only.
    let normals=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
    let count=|w:&World| {
        let t=std::time::Instant::now();
        let mut cells=0;
        let mut faces=0;
        for cell in w.cells() {
            cells+=1;
            for n in normals {faces+=visible_face_spans(w,cell,n).into_iter().flatten().count();}
        }
        eprintln!("Atomic geology mesh traversal {cells} cells {faces} exposed faces {:?}",t.elapsed());
        (cells,faces)
    };
    let (cells,faces)=count(&w);
    assert_eq!(cells,33802);
    assert!(faces < 7000);
    // Actual edit exposes each of six hidden neighbour faces plus the floor.
    assert!(w.set([0,-20,0],false));
    assert_eq!(count(&w),(cells-1,faces+6));
}

#[test]
fn v15_ore_geology_mesh_uses_exposed_faces_and_preserves_internal_occlusion(){
    let (mut w,_)=crate::survival::Survival::new_ordinary_v15().unwrap();
    let normals=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
    let count=|w:&World|{
        let t=std::time::Instant::now();
        let mut cells=0;let mut faces=0;
        for cell in w.cells(){cells+=1;for n in normals{faces+=visible_face_spans(w,cell,n).into_iter().flatten().count();}}
        eprintln!("Atomic v15 mesh visibility {cells} cells {faces} exposed spans {:?}",t.elapsed());(cells,faces)
    };
    let (cells,faces)=count(&w);
    assert_eq!(cells,74762);
    assert!(faces<15000);
    assert!(w.set([-5,-70,-7],false));
    assert_eq!(count(&w),(cells-1,faces+6));
}

#[test]
fn corner_light_distinguishes_open_sides_diagonals_and_slab_halves() {
    use crate::geometry::SlabKind;
    let mut world = World::starter();
    let top = |w: &World| corner_occlusion(w, vec3(1., 1., 1.), [0, 1, 0], [1., 1., 1.]);
    assert_eq!(top(&world), 0);
    assert!(world.put_slab([1, 1, 1], SlabKind::Top));
    assert_eq!(top(&world), 0);
    assert!(world.set([1, 1, 1], false));
    assert!(world.put_slab([1, 1, 1], SlabKind::Bottom));
    assert_eq!(top(&world), 1);
    assert!(world.set([0, 1, 1], true));
    assert_eq!(top(&world), 2);
    assert!(world.set([1, 1, 0], true));
    assert_eq!(top(&world), 3);
    assert!(world.set([1, 1, 1], false));
    assert_eq!(top(&world), 3);
    assert_eq!(face_indices(8, [3, 0, 1, 0]), [8, 9, 11, 9, 10, 11]);
    assert_eq!(face_indices(8, [0, 3, 0, 1]), [8, 9, 10, 8, 10, 11]);
}

#[cfg(test)]
mod v2_creative_reach_contract {
    use super::*;
    use crate::{Material,geometry::SlabKind};
    #[test]
    fn creative_real_outline_boundary_five_blocks_both_signs(){
        let mut w=World::for_exploration(42).unwrap();
        for (cell,sign) in [([7,150,2],1.),([-8,150,-2],-1.)] {
            assert!(w.place(cell,Material::Stone));
            let face=cell[0] as f32+if sign<0.{1.}else{0.};
            for distance in [4.99f32,5.,5.01] {
                let eye=[face-sign*distance,150.5,cell[2] as f32+0.5];
                let actual=creative_target(&w,eye,[sign,0.,0.]);
                assert_eq!(actual.map(|v|v.0),(distance<=5.).then_some(cell),"signed {cell:?} distance {distance}");
            }
        }
    }
    #[test]
    fn creative_ray_uses_partial_outline_not_occupied_voxel(){
        let mut w=World::for_exploration(42).unwrap();
        let slab=[2,150,0];let back=[4,150,0];
        assert!(w.put_cobblestone_slab(slab,SlabKind::Bottom));assert!(w.place(back,Material::Stone));
        assert_eq!(creative_target(&w,[0.5,150.25,0.5],[1.,0.,0.]).unwrap().0,slab);
        assert_eq!(creative_target(&w,[0.5,150.75,0.5],[1.,0.,0.]).unwrap().0,back,"empty upper half must not intercept the actual ray");
    }
    #[test]
    fn creative_signed_far_slab_top_uses_five_to_geometric_face_and_resident_neighbor(){
        let mut w=World::for_exploration(42).unwrap();
        for (x,z) in [(2049,-2049),(-2049,2049)] {
            w.terrain.as_mut().unwrap().recenter_for_teleport([x as f32,150.,z as f32]).unwrap();
            let cell=[x,150,z];assert!(w.put_cobblestone_slab(cell,SlabKind::Bottom));
            for distance in [4.99f32,5.,5.01] {
                let eye=[x as f32+0.5,150.5+distance,z as f32+0.5];
                assert_eq!(creative_target(&w,eye,[0.,-1.,0.]),(distance<=5.).then_some((cell,Some([x,151,z]))));
            }
        }
    }
    #[test]
    fn legacy_creative_keeps_prior_six_block_voxel_target(){
        let mut w=World::starter();assert!(w.place([7,3,0],Material::Stone));
        assert_eq!(creative_target(&w,[1.5,3.5,0.5],[1.,0.,0.]),hit(&w,[1.5,3.5,0.5],[1.,0.,0.],6.));
        assert_eq!(creative_target(&w,[1.5,3.5,0.5],[1.,0.,0.]).unwrap().0,[7,3,0]);
    }
}
