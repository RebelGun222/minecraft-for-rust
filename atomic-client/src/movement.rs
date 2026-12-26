use crate::{Cell, World, geometry::Aabb};
use macroquad::prelude::{Vec3, vec3};

const EYE: f32 = 1.62;
const LOW: Vec3 = vec3(-0.3, 0., -0.3);
const HIGH: Vec3 = vec3(0.3, 1.8, 0.3);
const EPS: f32 = 0.00001;

pub(crate) struct Player {
    feet: Vec3,
    speed_y: f32,
    pub flying: bool,
}

impl Player {
    pub fn for_opened_world(world:&World)->Self{
        if let Some(p)=world.terrain.as_ref().and_then(|t|t.pose){
            Self{feet:Vec3::from_array(p.feet),speed_y:0.,flying:p.flying}
        }else{Self::spawn(world)}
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
        let player=Self {feet,speed_y:0.,flying:false};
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
        // The survival frame clock allows 100 ms. Keep each physics slice
        // bounded by 50 ms and consume a jump press only once per frame.
        let dt = dt.clamp(0., 0.1);
        let step = crate::player_profile264::STEP_HEIGHT;
        self.tick_inner(world, dir, jump, dt.min(0.05), step);
        if dt > 0.05 {
            self.tick_inner(world, dir, false, dt - 0.05, step);
        }
    }

    fn tick_inner(&mut self, world: &World, dir: Vec3, jump: bool, dt: f32, step_height: f64) {
        let dt = dt.clamp(0., 0.05);
        if self.flying {
            let eye = self.eye() + dir.normalize_or_zero() * 6. * dt;
            self.feet = if world.terrain.is_some(){eye.clamp(vec3(-63.6,-96.,-63.6),vec3(63.6,159.,63.6))}else{eye.clamp(vec3(-32., -15., -32.), vec3(32., 40., 32.))} - Vec3::Y * EYE;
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
                let edge=crate::exploration264::R as f32-0.301;
                self.feet.x=self.feet.x.clamp(-edge,edge);self.feet.z=self.feet.z.clamp(-edge,edge);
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
