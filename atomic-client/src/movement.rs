use crate::{Cell, World, geometry::Aabb};
use macroquad::prelude::{Vec3, vec3};

const EYE: f32 = 1.62;
const LOW: Vec3 = vec3(-0.3, 0., -0.3);
const HIGH: Vec3 = vec3(0.3, 1.8, 0.3);
const EPS: f32 = 0.00001;

#[path="../../third_party/horizon-vitals/dry_jump_scalar.rs"]
mod dry_jump_scalar;
#[cfg(feature="candidate-dry-jump264")]
#[derive(Default)]
struct DryJump {
    /// Blocks per logical tick (not legacy blocks per second).
    velocity:f64,
    remainder:f64,
    pending_jump:bool,
    active:bool,
    observed:bool,
    jumped:bool,
}

#[path="movement_v2_actions.rs"]
mod v2_actions;

pub(crate) struct Player {
    feet: Vec3,
    speed_y: f32,
    pub flying: bool,
    v2_actions:v2_actions::State,
    #[cfg(feature="candidate-dry-jump264")]
    dry_jump:DryJump,
}

impl Player {
    pub fn for_opened_world(world:&World)->Self{
        if let Some(p)=world.terrain.as_ref().and_then(|t|t.pose){
            Self{feet:Vec3::from_array(p.feet),speed_y:0.,flying:p.flying,v2_actions:v2_actions::State::default(),
                #[cfg(feature="candidate-dry-jump264")]
                dry_jump:DryJump::default()}
        }else{Self::spawn(world)}
    }
    pub(crate) fn for_opened_survival_world(world:&World)->Self{
        let mut p=Self::for_opened_world(world);
        if world.is_streaming(){p.flying=false;p.speed_y=0.;}
        p
    }
    pub(crate) fn spawn_survival(world:&World)->Self{
        let mut p=Self::spawn(world);
        if world.is_streaming(){p.flying=false;p.speed_y=0.;}
        p
    }
    pub fn remember(&self,world:&mut World,yaw:f32,pitch:f32){
        if let Some(t)=world.terrain.as_mut(){t.pose=Some(crate::exploration264::SavedPose{feet:self.feet.to_array(),yaw,pitch,flying:self.flying})}
    }
    pub fn spawn(world: &World) -> Self {
        // Prefer the original column, then the closest surviving platform.
        let floor = if world.terrain.is_some() { Self::dry_surface(world) } else { None }.or_else(||world
            .cells()
            .filter(|&cell| world.gate(cell).is_none_or(|gate| !gate.open) && (world.terrain.is_none() || world.collision_boxes(cell).into_iter().any(|s|s.is_some())))
            .min_by_key(|&[x, y, z]| (world.deep_geology && y<0, x * x + (z - 5).pow(2), -y)));
        let feet = match floor {
            Some(cell @ [x, y, z]) => {
                let top = if world.gate(cell).is_some() {
                    // A closed gate rises above its selection box. Spawn on
                    // collision support, not half a block inside its body.
                    world
                        .collision_boxes(cell)
                        .into_iter()
                        .flatten()
                        .map(|b| b.endpoints()[1][1])
                        .reduce(f64::max)
                        .expect("a closed gate has support")
                } else {
                    world
                        .shape(cell)
                        .map_or(f64::from(y + 1), |bounds| bounds.endpoints()[1][1])
                };
                vec3(x as f32 + 0.5, top as f32, z as f32 + 0.5)
            }
            None => vec3(0.5, 3.5 - EYE, 5.5),
        };
        Self {
            feet,
            speed_y: 0.,
            flying: floor.is_none(),
            v2_actions:v2_actions::State::default(),
            #[cfg(feature="candidate-dry-jump264")]
            dry_jump:DryJump::default(),
        }
    }

    // Search real sky-exposed columns by distance, not underwater floors, caves, or tree crowns.
    fn dry_surface(world:&World)->Option<Cell>{
        use crate::{BlockAt,Material};
        use atomic_voxelgen::{block as b,WORLD_HEIGHT,SEA_LEVEL};
        let r=crate::exploration264::R;
        let mut columns:Vec<_>=(-r+1..r-1).flat_map(|x|(-r+1..r-1).map(move|z|(x*x+(z-5).pow(2),x,z))).collect();
        columns.sort_unstable();
        for (_,x,z) in columns {
            for y in (0..WORLD_HEIGHT-SEA_LEVEL-2).rev() {
                match world.block_at([x,y,z]){
                    None=>continue,
                    Some(BlockAt::Native(id,_)) if b::is_plant(id)=>continue,
                    Some(BlockAt::Legacy(Material::Grass|Material::Dirt|Material::Stone))|
                    Some(BlockAt::Native(b::SAND|b::GRAVEL|b::SNOW,_)) => {
                        if [1,2].into_iter().all(|dy| world.collision_boxes([x,y+dy,z]).into_iter().all(|b|b.is_none())){
                            return Some([x,y,z])
                        }
                    },
                    _=>{}
                }
                break;
            }
        }
        None
    }
    pub(crate) fn at_world_spawn(world:&World,feet:Vec3)->Option<Self> {
        let player=Self {feet,speed_y:0.,flying:false,v2_actions:v2_actions::State::default(),
            #[cfg(feature="candidate-dry-jump264")]
            dry_jump:DryJump::default()};
        let body=player.body()?;
        let c=feet.floor().as_ivec3().to_array();
        if (c[1]-1..=c[1]+1).any(|y|world.collision_boxes([c[0],y,c[2]]).into_iter().flatten().any(|b|body.overlaps(b)))
            || !crate::survival_app::dry_grounded(&player,world) {None} else {Some(player)}
    }
    pub fn position(&self) -> Vec3 {
        self.feet
    }

    pub fn eye(&self) -> Vec3 {
        self.feet + Vec3::Y * EYE
    }

    pub(crate) fn body(&self) -> Option<Aabb> {
        Aabb::new(
            (self.feet + LOW + EPS).to_array().map(f64::from),
            (self.feet + HIGH - EPS).to_array().map(f64::from),
        )
    }

    // The resident field, not the full world border, is the limit during a pending stream.
    // Never run into ungenerated air on slow hardware; retain V1's exact margins.
    fn clamp_to_resident(world:&World, position:&mut Vec3, margin:f32) {
        if let Some(t)=&world.terrain {
            let [xmin,zmin,xmax,zmax]=t.resident_bounds();
            position.x=position.x.clamp(xmin as f32+margin,xmax as f32-margin);
            position.z=position.z.clamp(zmin as f32+margin,zmax as f32-margin);
        }
    }
    pub fn can_place(&self, cell: Cell) -> bool {
        if self.flying {
            return cell != self.eye().floor().as_ivec3().to_array();
        }
        let block = Vec3::from_array(cell.map(|v| v as f32));
        !((self.feet + LOW).cmplt(block + Vec3::ONE - EPS).all()
            && (self.feet + HIGH).cmpgt(block + EPS).all())
    }

    pub fn toggle(&mut self, world: &World) {
        self.speed_y = 0.;
        #[cfg(feature="candidate-dry-jump264")]
        {self.dry_jump=DryJump::default();}
        self.flying = !self.flying;
        if !self.flying && self.contact(world, 1, true).is_some() {
            *self = Self::spawn(world);
        }
    }

    // Half-open body bounds. Return the nearest blocking face along the axis.
    fn contact(&self, world: &World, axis: usize, positive: bool) -> Option<f32> {
        let lo = (self.feet + LOW + EPS).floor().as_ivec3();
        let hi = (self.feet + HIGH - EPS).floor().as_ivec3();
        let body = self.body()?;
        let mut face: Option<f32> = None;
        // Candidate gates can protrude half a block into the layer above.
        let min_y = lo.y - i32::from(world.has_gates());
        for x in lo.x..=hi.x {
            for y in min_y..=hi.y {
                for z in lo.z..=hi.z {
                    let cell = [x, y, z];
                    if y < lo.y && world.gate(cell).is_none() {
                        continue;
                    }
                    for shape in world
                        .collision_boxes(cell)
                        .into_iter()
                        .flatten()
                        .filter(|s| body.overlaps(*s))
                    {
                        let v = shape.endpoints()[usize::from(!positive)][axis] as f32;
                        face = Some(if positive {
                            face.unwrap_or(v).min(v)
                        } else {
                            face.unwrap_or(v).max(v)
                        });
                    }
                }
            }
        }
        face
    }

    fn resolve(&mut self, world: &World, d: Vec3, step_height: f64) -> Vec3 {
        // Feet are rendered with f32 precision. Snap only the round-off of
        // exact sixteenth-grid contacts before the f64 continuous sweep.
        let exact = |n: f32| {
            let v = f64::from(n);
            let aligned = (v * 16.).round() / 16.;
            if (v - aligned).abs() <= f64::from(f32::EPSILON) * (1. + v.abs()) {
                aligned
            } else {
                v
            }
        };
        let Some(body) = Aabb::new(
            (self.feet + LOW).to_array().map(exact),
            (self.feet + HIGH).to_array().map(exact),
        ) else {
            return Vec3::ZERO;
        };
        let allowed = crate::geometry::resolve::resolve(
            world,
            &body,
            d.to_array().map(f64::from),
            self.speed_y == 0.,
            step_height,
        );
        let moved = Vec3::from_array(allowed.map(|n| n as f32));
        self.feet += moved;
        // The clipped face was resolved using the snapped box. Carry its exact
        // contact back to the feet, including zero movement at rest.
        if moved.y != d.y {
            self.feet.y = (body.endpoints()[0][1] + allowed[1]) as f32;
        }
        moved
    }

    fn slide(&mut self, world: &World, axis: usize, d: f32) -> bool {
        let mut delta = Vec3::ZERO;
        delta[axis] = d;
        self.resolve(world, delta, 0.)[axis] != d
    }

    pub fn tick(&mut self, world: &World, dir: Vec3, jump: bool, dt: f32) {
        self.tick_inner(world, dir, jump, dt, 0.)
    }

    pub fn tick_with_half_step(&mut self, world: &World, dir: Vec3, jump: bool, dt: f32) {
        self.tick_inner(world, dir, jump, dt, 0.5)
    }

    /// The unmodified ordinary player baseline from the exact 26.4 registry.
    /// Keep the isolated stairs exercise's historical half-step independent.
    pub(crate) fn tick_ordinary(&mut self, world: &World, dir: Vec3, jump: bool, dt: f32) {
        #[cfg(feature="candidate-dry-jump264")]
        {
            // Do not change walking, stepping or unpowered ledge falls.
            // Only an accepted dry grounded jump enters the candidate.
            if world.terrain.is_some() && !self.flying && !self.touches_liquid(world)
                && (self.dry_jump.active || (jump && crate::survival_app::dry_grounded(self,world))) {
                self.tick_dry_candidate(world,dir,jump,dt);
                return;
            }
            // Preserve current ordinary wet / legacy / flight path.
            self.dry_jump=DryJump::default();
        }
        // The survival frame clock allows 100 ms. Keep each physics slice
        // bounded by 50 ms and consume a jump press only once per frame.
        let dt = dt.clamp(0., 0.1);
        let step = crate::player_profile264::STEP_HEIGHT;
        self.tick_inner(world, dir, jump, dt.min(0.05), step);
        if dt > 0.05 {
            self.tick_inner(world, dir, false, dt - 0.05, step);
        }
    }

    // This opt-in controller changes no collision geometry or input bindings.
    // The donor is used only for vertical motion in a dry ordinary world.
    fn touches_liquid(&self,world:&World)->bool {
        use atomic_voxelgen::block as b;
        use crate::BlockAt;
        let lo=(self.feet+LOW+EPS).floor().as_ivec3();
        let hi=(self.feet+HIGH-EPS).floor().as_ivec3();
        (lo.x..=hi.x).any(|x|(lo.y..=hi.y).any(|y|(lo.z..=hi.z).any(|z|
            matches!(world.block_at([x,y,z]),Some(BlockAt::Native(b::WATER|b::LAVA,_))))))
    }

    #[cfg(feature="candidate-dry-jump264")]
    pub(crate) fn dry_candidate_jump_started(&self)->Option<bool>{
        self.dry_jump.observed.then_some(self.dry_jump.jumped)
    }

    #[cfg(feature="candidate-dry-jump264")]
    pub(crate) fn publish_dry_candidate_presented(&self) {
        if std::env::var_os("ATOMIC_TEST_DRY_JUMP").is_some() {
            let (active,jumped)=self.v2_actions.dry_receipt().unwrap_or((self.dry_jump.active,self.dry_jump.jumped));
            eprintln!("Atomic dry jump presented: {}",serde_json::json!({
                "feet":self.feet.to_array(),"active":active,"jumped":jumped
            }));
        }
    }

    #[cfg(feature="candidate-dry-jump264")]
    fn tick_dry_candidate(&mut self,world:&World,dir:Vec3,jump:bool,dt:f32){
        use dry_jump_scalar::{TICK_SECONDS,jump_from_ground,post_move_velocity};
        let mut remaining=f64::from(dt.clamp(0.,0.1));
        if !self.dry_jump.active {
            self.dry_jump.active=true;
            self.dry_jump.velocity=f64::from(self.speed_y)*TICK_SECONDS;
        }
        self.dry_jump.observed=true;
        self.dry_jump.jumped=false;
        self.dry_jump.pending_jump|=jump;
        let velocity=vec3(dir.x,0.,dir.z).normalize_or_zero()*4.5;
        while remaining>0. {
            // Fixed vertical tick, but consume the actual fractional frame
            // duration for x/z using the existing sweep. The former whole
            // tick x/z bursts overshot short movement pulses in the earned
            // armor replay (0.1 remaining vs a 0.225-block burst).
            let slice=remaining.min(TICK_SECONDS-self.dry_jump.remainder);
            remaining=(remaining-slice).max(0.);
            self.dry_jump.remainder+=slice;
            let logical_tick=self.dry_jump.remainder+1e-8>=TICK_SECONDS;
            let mut delta=velocity*slice as f32;
            let grounded=crate::survival_app::dry_grounded(self,world);
            let started=logical_tick && std::mem::take(&mut self.dry_jump.pending_jump) && grounded;
            if logical_tick {
                self.dry_jump.remainder=(self.dry_jump.remainder-TICK_SECONDS).max(0.);
                if started {self.dry_jump.velocity=jump_from_ground(self.dry_jump.velocity);}
                delta.y=self.dry_jump.velocity as f32;
            }
            // Keep candidate horizontal input continuous; do not step while
            // the powered jump is in progress or awaiting its first tick.
            let step=if logical_tick && grounded && !started {crate::player_profile264::STEP_HEIGHT} else {0.};
            self.speed_y=if step>0. {0.} else {self.dry_jump.velocity as f32/TICK_SECONDS as f32};
            let before=self.feet;
            let v_in=self.dry_jump.velocity;
            let moved=self.resolve(world,delta,step);
            if logical_tick {
                self.dry_jump.jumped|=started && moved.y>0.001;
                let actual_v=if moved.y!=delta.y {0.} else {self.dry_jump.velocity};
                self.dry_jump.velocity=post_move_velocity(actual_v);
                self.speed_y=self.dry_jump.velocity as f32/TICK_SECONDS as f32;
            }
            Self::clamp_to_resident(world,&mut self.feet,0.301);
            if self.feet.y<world.void_y(){*self=Self::spawn(world);break;}
            // Leave the candidate if the powered jump lands or reaches
            // liquid, handing actual unconsumed frame time to the old path.
            let landed=logical_tick && moved.y<=0. && crate::survival_app::dry_grounded(self,world);
            let liquid=self.touches_liquid(world);
            if logical_tick && std::env::var_os("ATOMIC_TEST_DRY_JUMP").is_some() {
                eprintln!("Atomic dry jump tick: {}",serde_json::json!({
                    "before":before.to_array(),"after":self.feet.to_array(),
                    "requested":delta.to_array(),"moved":moved.to_array(),
                    "velocity_in":v_in,"velocity_out":self.dry_jump.velocity,
                    "grounded_before":grounded,"started":started,"landed":landed,
                    "liquid":liquid
                }));
            }
            if landed || liquid {
                self.dry_jump.remainder=0.;
                self.dry_jump.active=false;
                self.dry_jump.pending_jump=false;
                self.dry_jump.velocity=0.;
                if landed {self.speed_y=0.;}
                let remaining=remaining as f32;
                if remaining>0. {
                    let step=crate::player_profile264::STEP_HEIGHT;
                    self.tick_inner(world,dir,false,remaining.min(0.05),step);
                    if remaining>0.05 {self.tick_inner(world,dir,false,remaining-0.05,step);}
                }
                break;
            }
        }
    }

    fn tick_inner(&mut self, world: &World, dir: Vec3, jump: bool, dt: f32, step_height: f64) {
        let dt = dt.clamp(0., 0.05);
        if self.flying {
            let eye = self.eye() + dir.normalize_or_zero() * 6. * dt;
            self.feet = if world.terrain.is_some(){let mut p=eye; Self::clamp_to_resident(world,&mut p,0.4);p.y=p.y.clamp(-96.,159.);p}else{eye.clamp(vec3(-32., -15., -32.), vec3(32., 40., 32.))} - Vec3::Y * EYE;
            return;
        }
        if jump && self.speed_y == 0. {
            let old = self.feet;
            let grounded = self.slide(world, 1, -0.001);
            self.feet = old;
            if grounded {
                self.speed_y = 8.;
            }
        }
        let velocity = vec3(dir.x, 0., dir.z).normalize_or_zero() * 4.5;
        // At terminal velocity each step travels at most 0.2 blocks.
        let steps = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.speed_y = (self.speed_y - 24. * h).max(-24.);
            let delta = vec3(velocity.x, self.speed_y, velocity.z) * h;
            if self.resolve(world, delta, step_height).y != delta.y {
                self.speed_y = 0.;
            }
            if world.terrain.is_some() {
                Self::clamp_to_resident(world,&mut self.feet,0.301);
            }
            if self.feet.y < world.void_y() {
                *self = Self::spawn(world);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(p: &mut Player, w: &World, dir: Vec3, n: usize) {
        for _ in 0..n {
            p.tick(w, dir, false, 0.05);
        }
    }
    #[test]
    fn temporary_geology_player_falls_below_old_void_and_respawns_only_at_new_void() {
        let (mut w,_)=crate::survival::Survival::new_ordinary_v14().unwrap();
        let mut p=Player::spawn(&w);
        assert_eq!(p.feet,vec3(0.5,1.0,5.5));
        for y in -20..=0 { assert!(w.set([0,y,5],false)); }
        run(&mut p,&w,Vec3::ZERO,70);
        assert!(p.feet.y< -12. && p.feet.y>=-20.);
        assert!(!p.flying);
        for y in -32..-20 { assert!(w.set([0,y,5],false)); }
        run(&mut p,&w,Vec3::ZERO,80);
        assert_eq!(p.feet,Player::spawn(&w).feet);
        assert!(p.feet.y>=1.);
        assert!(!p.flying);
        assert_ne!([p.feet.x,p.feet.z],[0.5,5.5]);
    }
    #[test]
    fn walk_has_constant_diagonal_speed_and_ignores_vertical_input() {
        let w = World::starter();
        let mut p = Player::spawn(&w);
        let start = p.feet;
        run(&mut p, &w, Vec3::ONE, 20);
        assert_eq!(p.feet.y, 1.);
        assert!(((p.feet - start).length() - 4.5).abs() < 0.001);
    }
    #[test]
    fn wall_stops_horizontal_motion_but_allows_sliding() {
        let mut w = World::starter();
        let mut p = Player::spawn(&w);
        for z in 0..10 {
            w.set([-1, 1, z], true);
        }
        run(&mut p, &w, vec3(-1., 0., -1.), 20);
        assert!((p.feet.x - 0.3).abs() < EPS && p.feet.z < 2.5);
    }
    #[test]
    fn jump_clears_one_block_and_lands_without_air_jump() {
        let mut w = World::starter();
        let mut p = Player::spawn(&w);
        w.set([1, 1, 5], true);
        p.tick(&w, Vec3::X, true, 0.05);
        let speed = p.speed_y;
        p.tick(&w, Vec3::X, true, 0.05);
        assert!(p.speed_y < speed);
        run(&mut p, &w, Vec3::X, 7);
        run(&mut p, &w, Vec3::ZERO, 12);
        assert_eq!(p.feet.y, 2.);
    }
    #[test]
    fn head_hits_ceiling_and_falls() {
        let mut w = World::starter();
        let mut p = Player::spawn(&w);
        w.set([0, 3, 5], true);
        p.tick(&w, Vec3::ZERO, true, 0.05);
        assert!(p.feet.y > 1. && p.feet.y <= 1.2);
        run(&mut p, &w, Vec3::ZERO, 10);
        assert_eq!(p.feet.y, 1.);
    }
    #[test]
    fn placement_respects_body_and_adjacent_cells() {
        let mut p = Player::spawn(&World::starter());
        assert!(!p.can_place([0, 1, 5]) && !p.can_place([0, 2, 5]));
        assert!(p.can_place([1, 1, 5]) && p.can_place([0, 3, 5]));
        p.feet.x = 0.8;
        assert!(!p.can_place([1, 1, 5]));
    }
    #[test]
    fn removed_floor_prevents_jump_and_void_respawns() {
        let mut w = World::starter();
        let mut p = Player::spawn(&w);
        w.set([0, 0, 5], false);
        p.tick(&w, Vec3::ZERO, true, 0.05);
        assert!(p.feet.y < 1.);
        run(&mut p, &w, Vec3::ZERO, 35);
        assert_eq!(p.feet.y, 1.);
        assert!(w.solid((p.feet - Vec3::Y).floor().as_ivec3().to_array()));
    }
    #[test]
    fn flight_preserves_speed_clamp_and_recovers_from_solid() {
        let w = World::starter();
        let mut p = Player::spawn(&w);
        p.toggle(&w);
        let eye = p.eye();
        p.tick(&w, Vec3::ONE, false, 1.);
        assert!((p.eye() - eye - Vec3::ONE.normalize() * 0.3).length() < EPS);
        run(&mut p, &w, -Vec3::Y, 7);
        assert!(w.solid(p.eye().floor().as_ivec3().to_array()));
        p.toggle(&w);
        assert!(!p.flying && p.feet.y == 1.);
        p.toggle(&w);
        run(&mut p, &w, Vec3::Y, 140);
        assert_eq!(p.eye().y, 40.);
    }
    #[test]
    fn high_fall_lands_on_single_layer() {
        let w = World::starter();
        let mut p = Player::spawn(&w);
        p.feet.y = 38.;
        run(&mut p, &w, Vec3::ZERO, 60);
        assert_eq!(p.feet.y, 1.);
    }
    #[test]
    fn empty_world_falls_back_to_flight() {
        let mut w = World::starter();
        w.blocks.clear();
        assert!(Player::spawn(&w).flying);
    }
}

#[cfg(test)]
mod gate_movement_tests {
    use super::*;
    use crate::{Material, gate::Gate, geometry::stairs::Facing};

    #[test]
    fn gate_blocks_from_one_cell_below_until_opened() {
        let mut w = World::starter();
        let c = [0, 1, 3];
        assert!(w.put_gate(c, Gate::closed(Facing::North)));
        let mut p = Player {
            feet: vec3(0.5, 2.1, 4.2),
            speed_y: 0.,
            flying: false,
            v2_actions:v2_actions::State::default(),
            #[cfg(feature="candidate-dry-jump264")]
            dry_jump:DryJump::default(),
        };
        assert!(p.slide(&w, 2, -0.5));
        assert!((p.feet.z - 3.925).abs() < 2. * EPS);
        assert_eq!(w.use_gate(c, None), Some(true));
        assert!(!p.slide(&w, 2, -0.5));
        assert!(p.feet.z < 3.6);
    }

    #[test]
    fn closed_gate_stops_walk_in_native_test_corridor_and_open_gate_allows_passage() {
        let mut w = World::starter();
        let c = [0, 1, 3];
        assert!(w.put_gate(c, Gate::closed(Facing::North)));
        assert!(w.place([0, 1, 2], Material::CraftingTable));
        let traverse = |w: &World| {
            let mut p = Player::spawn(w);
            for _ in 0..60 {
                p.tick(w, Vec3::NEG_Z, false, 1. / 60.);
            }
            p.feet.z
        };
        assert!((traverse(&w) - 3.925).abs() < 2. * EPS);
        assert_eq!(w.use_gate(c, None), Some(true));
        assert!((traverse(&w) - 3.3).abs() < 2. * EPS);
    }
}

#[cfg(test)]
mod gate_spawn_migration_tests {
    use super::*;
    use crate::{gate::Gate, geometry::stairs::Facing};

    #[test]
    fn gate_at_saved_spawn_never_embeds_or_provides_phantom_support() {
        let c = [0, 1, 5];
        for (open, expected) in [(false, 2.5), (true, 1.)] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("gate-spawn.json");
            let mut w = World::starter();
            assert!(w.put_gate(
                c,
                Gate {
                    facing: Facing::North,
                    open
                }
            ));
            w.save(&path).unwrap();
            let restored = World::open(&path).unwrap();
            let player = Player::spawn(&restored);
            assert_eq!(player.feet, vec3(0.5, expected, 5.5));
            assert_eq!(player.contact(&restored, 1, false), None);
        }
    }
}

#[cfg(all(test, feature="candidate-dry-jump264"))]
mod dry_jump_candidate_tests {
    use super::*;
    // Seeded world, using the actual production collision controller.
    fn flat_seeded() -> (World, Player) {
        let (w,_) = crate::survival::Survival::for_exploration(2).unwrap();
        let p=Player::spawn(&w);
        (w,p)
    }
    fn reference_free_step(y:f64,v:f64)->(f64,f64) {
        // Pinned final 26.4 Horizon: relative_friction_movement moves;
        // subtract effective gravity; multiply by modified_friction(0.98,1).
        (y+v,(v-0.08) * f64::from(0.98f32))
    }
    #[test]
    fn candidate_first_tick_and_free_jump_trace() {
        let (w,mut p)=flat_seeded();
        let base=f64::from(p.position().y);
        let (mut expected_y,mut velocity)=(base,f64::from(0.42f32));
        for tick in 0..10 {
            p.tick_ordinary(&w,Vec3::ZERO,tick==0,0.05);
            (expected_y,velocity)=reference_free_step(expected_y,velocity);
            assert!((f64::from(p.position().y)-expected_y).abs()<2e-5,
                "tick {tick}: actual {} expected {expected_y}",p.position().y);
        }
        // Complete the same actual controller arc so the optional trace has
        // a real contact row, not a synthesized landing for parser tests.
        for _ in 0..8 {
            if crate::survival_app::dry_grounded(&p,&w) {break;}
            p.tick_ordinary(&w,Vec3::ZERO,false,0.05);
        }
        assert!(crate::survival_app::dry_grounded(&p,&w));
        assert!((f64::from(p.position().y)-base).abs()<2e-5);
    }
    #[test]
    fn candidate_frame_partitions_latch_a_press_once_and_finish_grounded() {
        let (w,mut full)=flat_seeded();
        let mut split=Player::spawn(&w);
        let base=full.position();
        // One actual press event per jump. Existing binding layer produces
        // press edges, not Java's held-jump repeat schedule.
        for tick in 0..35 {
            full.tick_ordinary(&w,Vec3::ZERO,tick==0,0.05);
            for (index,dt) in [0.011,0.017,0.022].into_iter().enumerate() {
                split.tick_ordinary(&w,Vec3::ZERO,tick==0&&index==0,dt);
            }
            assert!((full.position()-split.position()).length()<2e-5,"partition tick {tick}");
            assert!((full.dry_jump.velocity-split.dry_jump.velocity).abs()<1e-12);
        }
        assert_eq!(full.position(),base);
        assert!(crate::survival_app::dry_grounded(&full,&w));
        assert!(crate::survival_app::dry_grounded(&split,&w));
    }

    #[test]
    fn candidate_ceiling_clips_then_lands_and_midair_press_cannot_reset() {
        let (mut w,mut p)=flat_seeded();
        let base=p.position();
        let cell=(base+Vec3::Y*2.).floor().as_ivec3().to_array();
        assert!(w.set(cell,true));
        p.tick_ordinary(&w,Vec3::ZERO,true,0.05);
        assert!((p.position().y-base.y-0.2).abs()<2e-5);
        let ceiling=p.position().y;
        p.tick_ordinary(&w,Vec3::ZERO,true,0.05);
        assert!(p.position().y<ceiling);
        for _ in 0..18 {p.tick_ordinary(&w,Vec3::ZERO,false,0.05);}
        assert_eq!(p.position(),base);
        assert!(crate::survival_app::dry_grounded(&p,&w));
    }

    #[test]
    fn candidate_move_mine_vitals_and_reopen_seeded_contact_fixture() {
        use crate::survival::{Survival,Mining};
        let (mut w,mut state)=Survival::for_exploration(2).unwrap();
        let mut p=Player::spawn(&w);
        let base=p.position();
        // Edge arrives before a full dry tick, but the accepted jump still
        // accrues the single ordinary vitals cost when it really occurs.
        state.advance_vitals_player(&mut p,&w,Vec3::X,true,0.02);
        assert_eq!(state.vitals().unwrap().exhaustion,0.);
        assert!((p.position().x-base.x-0.09).abs()<2e-5);
        assert_eq!(p.position().y,base.y);
        state.advance_vitals_player(&mut p,&w,Vec3::X,false,0.03);
        assert!((p.position().x-base.x-0.225).abs()<2e-5);
        assert!((p.position().y-base.y-0.42).abs()<2e-5);
        assert_eq!(state.vitals().unwrap().exhaustion,0.05);
        // Diagnostic obstacle fixture in real generated seed 2, not a
        // claim of a natural mining route. Native sand/plant cells here
        // have no shared ordinary dry mining plan. Place one supported dirt
        // target outside the player body, then use the ordinary camera ray
        // and one mining tick per movement tick until the exact target breaks.
        let origin=p.position().floor().as_ivec3().to_array();
        let ray=|w:&World,p:&Player,cell:Cell|{
            let target=Vec3::from_array(cell.map(|x|x as f32))+Vec3::splat(0.5);
            let dir=(target-p.eye()).normalize();
            crate::survival_app::ordinary_target(w,p.eye().to_array().map(f64::from),dir.to_array().map(f64::from)).map(|s|s.cell)
        };
        let cell=[[-2,0],[2,0],[0,-2],[0,2],[-2,-1],[2,1]].into_iter()
            .map(|[x,z]|[origin[0]+x,base.y.floor() as i32+1,origin[2]+z])
            .find(|&c| {
                if w.block_at(c).is_some() || !p.can_place(c) {return false;}
                if !w.place(c,crate::Material::Dirt){return false;}
                if ray(&w,&p,c)==Some(c){return true;}
                assert!(w.set(c,false));
                false
            }).expect("reachable diagnostic dirt target");
        let mut airborne_progress=false;
        let mut broken=false;
        for _ in 0..300 {
            let grounded=crate::survival_app::dry_grounded(&p,&w);
            let actual=ray(&w,&p,cell);
            assert_eq!(actual,Some(cell));
            let result=state.mine_with_grounded(&mut w,actual,true,0,1,grounded);
            if !grounded && matches!(result,Mining::Progress(..)){airborne_progress=true;}
            if result==Mining::Broken {broken=true;break;}
            assert!(matches!(result,Mining::Progress(..)), "{result:?}");
            state.advance_vitals_player(&mut p,&w,Vec3::ZERO,false,0.05);
        }
        assert!(airborne_progress && broken);
        assert!(w.material(cell).is_none());
        assert!((state.vitals().unwrap().exhaustion-0.055).abs()<1e-6);
        for _ in 0..45 {state.advance_vitals_player(&mut p,&w,Vec3::ZERO,false,0.05);}
        let feet=p.position();
        assert!(crate::survival_app::dry_grounded(&p,&w));
        assert_eq!(state.vitals().unwrap().health,20.);
        assert!((state.vitals().unwrap().exhaustion-0.055).abs()<1e-6);
        p.remember(&mut w,0.,0.);
        let temp=tempfile::tempdir().unwrap();let path=temp.path().join("candidate-seed2.json");
        state.save(&w,&path).unwrap();
        let original=std::fs::read(&path).unwrap();
        let (opened,mut reopened)=Survival::open(&path).unwrap();
        let mut q=Player::for_opened_world(&opened);
        assert_eq!(q.position(),feet);
        assert!(opened.material(cell).is_none());
        reopened.save(&opened,&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(),original);
        let baseline=reopened.vitals().unwrap().exhaustion;
        reopened.advance_vitals_player(&mut q,&opened,Vec3::ZERO,true,0.05);
        assert!((q.position().y-feet.y-0.42).abs()<2e-5);
        assert!((reopened.vitals().unwrap().exhaustion-baseline-0.05).abs()<1e-6);
    }

    #[test]
    fn scalar_tick_drag_matches_final_donor_samples_and_terminal() {
        let mut v=0.;
        let mut y=0.;
        for i in 0..2000 {
            let (yn,vn)=reference_free_step(y,v);
            assert_eq!(dry_jump_scalar::post_move_velocity(v),vn,"tick {i}");
            y=yn;v=vn;
        }
        let terminal=-0.08*f64::from(0.98f32)/(1.-f64::from(0.98f32));
        assert!((v-terminal).abs()<1e-10);
        assert!((terminal+3.9200038).abs()<1e-6);
    }

    #[test]
    fn candidate_unpowered_ground_and_cliff_movement_preserve_baseline() {
        let (w,mut p)=crate::survival::Survival::for_exploration(42).map(|(w,_)|{
            let p=Player::spawn(&w);(w,p)
        }).unwrap();
        let mut legacy=Player::spawn(&w);
        let (yaw,_)=crate::exploration264::opening_angles(&w,p.eye());
        let direction=vec3(yaw.sin(),0.,-yaw.cos()).cross(Vec3::Y);
        for i in 0..150 {
            let dt=if i%2==0{1./60.}else{1./30.};
            let d=if i<74{direction}else{Vec3::ZERO};
            p.tick_ordinary(&w,d,false,dt);
            legacy.tick_inner(&w,d,false,dt,crate::player_profile264::STEP_HEIGHT);
            assert_eq!(p.position(),legacy.position());
            assert_eq!(p.speed_y,legacy.speed_y);
            assert!(!p.dry_jump.active);
        }
    }

}

#[cfg(all(test,feature="candidate-dry-jump264"))]
mod controls_flight264_contract {
    use super::*;
    use crate::{Material,controls264::ActionSample};
    fn flat()->(World,Player){
        let mut w=World::for_exploration(42).unwrap();
        // Explicit controlled collision fixture in a real V2 resident window.
        // No claim that this platform is naturally generated.
        for x in -3..=3{for z in -3..=3{assert!(w.place([x,100,z],Material::Stone));}}
        let p=Player::at_world_spawn(&w,vec3(0.5,101.,0.5)).unwrap();(w,p)
    }
    #[test]
    fn held_jump_action_repeats_on_normal_dry_surface(){
        let (w,mut p)=flat();let mut starts=Vec::new();
        // Real V2 action controller with a single front-edge and sustained
        // held input, not an injected repeated press.
        for tick in 0..52 {
            let grounded=crate::survival_app::dry_grounded(&p,&w);let y=p.position().y;
            p.tick_survival_actions(&w,Vec3::ZERO,ActionSample{pressed:tick==0,down:true},0.05);
            if grounded&&p.position().y>y+0.001{starts.push(tick);}
        }
        println!("2.6s held Jump actual takeoffs {starts:?}");
        assert!(starts.len()>=2&&starts.windows(2).all(|v|v[1]-v[0]>=10),"2.6s of held Jump produced {starts:?}");
    }
    #[test]
    fn held_ceiling_jump_has_ten_tick_takeoff_cooldown(){
        let (mut w,mut p)=flat();assert!(w.place([0,103,0],Material::Stone));let mut starts=Vec::new();
        for tick in 0..30 {
            let grounded=crate::survival_app::dry_grounded(&p,&w);let y=p.position().y;
            p.tick_survival_actions(&w,Vec3::ZERO,ActionSample{pressed:tick==0,down:true},0.05);
            if grounded&&p.position().y>y+0.001{starts.push(tick);}
        }
        assert_eq!(starts,vec![0,10,20],"ceiling takeoffs");
        println!("ceiling clipped held takeoffs {starts:?}");
    }
    #[test]
    fn creative_double_jump_is_an_action_not_the_legacy_f_key(){
        let (w,mut p)=flat();assert!(!p.flying);
        for tick in 0..4{let edge=tick==0||tick==3;p.tick_creative_actions(&w,Vec3::ZERO,ActionSample{pressed:edge,down:edge},false,0.05);}
        assert!(p.flying,"two actual Jump press edges did not toggle flight");
    }
    #[test]
    fn creative_flight_respects_solid_wall(){
        let (mut w,mut p)=flat();for y in 101..=105{for z in -1..=1{assert!(w.place([2,y,z],Material::Stone));}}
        // Use actual remappable action double edge to lift clear of the ground.
        for tick in 0..4{let edge=tick==0||tick==3;p.tick_creative_actions(&w,Vec3::ZERO,ActionSample{pressed:edge,down:edge},false,0.05);}
        assert!(p.flying);
        for _ in 0..15{p.tick_creative_actions(&w,Vec3::X,ActionSample::default(),false,0.05);}
        assert!(p.position().x<=1.7001,"flight penetrated wall: {:?}",p.position());
    }
    #[test]
    fn release_resets_cooldown_and_remapped_f_is_a_normal_action(){
        use crate::controls264::{Action,Bindings,Button};use macroquad::prelude::KeyCode;
        let (mut w,mut p)=flat();assert!(w.place([0,103,0],Material::Stone));
        let mut binds=Bindings::default();binds.set(Action::Jump,Button::Key(KeyCode::F));
        let physical=|edge,down|binds.sample_with(Action::Jump,|k|if k==Button::Key(KeyCode::F){ActionSample{pressed:edge,down}}else{ActionSample::default()});
        let mut starts=Vec::new();
        for tick in 0..10 {
            let input=physical(tick==0||tick==5,tick<4||tick>=5);
            if p.tick_survival_actions(&w,Vec3::ZERO,input,0.05)>0{starts.push(tick);}
        }
        assert_eq!(starts,vec![0,5],"release clears cooldown before new pressed/held action");
        assert!(!p.flying);
        let dir=tempfile::tempdir().unwrap();let path=dir.path().join("bindings.json");
        binds.set(Action::Sneak,Button::Key(KeyCode::G));crate::controls264::write(&path,binds).unwrap();
        let b=crate::controls264::read(&path).unwrap();assert_eq!(b.get(Action::Jump),Button::Key(KeyCode::F));assert_eq!(b.get(Action::Sneak),Button::Key(KeyCode::G));
    }
    #[test]
    fn seven_logical_tick_window_and_held_only_never_toggle(){
        let (w,_)=flat();
        for partition in [[0.05,0.,0.],[0.017,0.033,0.],[0.013,0.017,0.02]] {
            for (second,expect) in [(6,true),(7,false)] {
                let mut p=Player::at_world_spawn(&w,vec3(0.5,101.,0.5)).unwrap();
                for tick in 0..=second {
                    for (i,dt) in partition.into_iter().enumerate().filter(|(_,dt)|*dt>0.) {
                        let held=tick==0||tick==second;
                        p.tick_creative_actions(&w,Vec3::ZERO,ActionSample{pressed:held&&i==0,down:held},false,dt);
                    }
                }
                assert_eq!(p.flying,expect,"partition {partition:?} second={second}");
            }
        }
        let mut p=Player::at_world_spawn(&w,vec3(0.5,101.,0.5)).unwrap();
        for tick in 0..52{p.tick_creative_actions(&w,Vec3::ZERO,ActionSample{pressed:tick==0,down:true},false,0.05);}
        assert!(!p.flying,"held Jump alone cannot be a second edge");
    }
    #[test]
    fn remapped_creative_flight_clips_ceiling_and_lands_in_place_without_spawn(){
        use crate::controls264::{Action,Bindings,Button};use macroquad::prelude::KeyCode;
        let (mut w,mut p)=flat();for x in -1..=1 {for z in -1..=1{assert!(w.place([x,105,z],Material::Stone));}}
        let mut binds=Bindings::default();
        // F with default bindings maps to neither Jump nor Sneak; no magic
        // hard-coded flight key. Then F is deliberately remapped as Jump.
        let f=|b:Bindings,edge,down|b.sample_with(Action::Jump,|key|if key==Button::Key(KeyCode::F){ActionSample{pressed:edge,down}}else{ActionSample::default()});
        for t in 0..5 {let e=t==0||t==3;p.tick_creative_actions(&w,Vec3::ZERO,f(binds,e,e),false,0.05);}
        assert!(!p.flying);binds.set(Action::Jump,Button::Key(KeyCode::F));binds.set(Action::Sneak,Button::Key(KeyCode::G));
        for t in 0..4 {let e=t==0||t==3;p.tick_creative_actions(&w,Vec3::ZERO,f(binds,e,e),false,0.05);}
        assert!(p.flying);
        for _ in 0..25{p.tick_creative_actions(&w,Vec3::ZERO,f(binds,false,true),false,0.05);}
        assert!(p.flying&&p.position().y<=103.2001&&p.position().y>103.19,"ceiling {:?}",p.position());
        let xy=p.position();assert!(!p.can_place_in_world(&w,p.position().floor().as_ivec3().to_array()));
        let sneak=binds.sample_with(Action::Sneak,|k|ActionSample{pressed:false,down:k==Button::Key(KeyCode::G)}).down;
        assert!(sneak);
        for _ in 0..30{p.tick_creative_actions(&w,Vec3::ZERO,ActionSample::default(),sneak,0.05);}
        assert!(!p.flying&&crate::survival_app::dry_grounded(&p,&w));assert!((p.position().y-101.).abs()<1e-4);
        assert_eq!((p.position().x,p.position().z),(xy.x,xy.z));
        assert_ne!(p.position(),Player::spawn(&w).position());
    }
    #[test]
    fn survival_saved_flying_flag_is_mode_normalized_without_write_and_vitals_count_real_jumps(){
        let (mut w,s)=crate::survival::Survival::for_exploration(42).unwrap();
        for x in -3..=3{for z in -3..=3{assert!(w.place([x,100,z],Material::Stone));}}
        let mut p=Player::at_world_spawn(&w,vec3(0.5,101.,0.5)).unwrap();p.flying=true;p.remember(&mut w,0.,0.);
        let temp=tempfile::tempdir().unwrap();let file=temp.path().join("survival.json");s.save(&w,&file).unwrap();let bytes=std::fs::read(&file).unwrap();
        let (w,mut s2)=crate::survival::Survival::open(&file).unwrap();
        assert!(Player::for_opened_world(&w).flying,"Creative loader preserves a saved flight pose");
        let mut p=Player::for_opened_survival_world(&w);assert!(!p.flying&&p.position()==vec3(0.5,101.,0.5));
        let mut starts=0;
        for t in 0..52 {
            let was=crate::survival_app::dry_grounded(&p,&w);let y=p.position().y;
            s2.advance_vitals_player_actions(&mut p,&w,Vec3::ZERO,ActionSample{pressed:t==0,down:true},0.05);
            if was&&p.position().y>y+0.001{starts+=1;}
            assert!(!p.flying);
        }
        assert!(starts>=2);assert!((s2.vitals().unwrap().exhaustion-starts as f32*0.05).abs()<1e-5);
        assert_eq!(std::fs::read(&file).unwrap(),bytes,"mode normalization must not rewrite the user save on open");
        let (mut creative,mut q)=flat();q.flying=true;q.remember(&mut creative,0.,0.);
        let file=temp.path().join("creative.json");creative.save_creative(&file).unwrap();let loaded=World::open_creative(&file).unwrap();assert!(Player::for_opened_world(&loaded).flying);
    }
}
