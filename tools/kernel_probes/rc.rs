use super::*;
use rc_physics::{Aabb, collide};
use rc_world::{Section, block_index};

// A read-only palette projection, rebuilt after each Atomic action.
struct View(std::collections::BTreeMap<[i32; 3], Section>);
impl View {
    fn new(world: &World) -> Self {
        let mut sections = std::collections::BTreeMap::new();
        for cell in world.cells() {
            let at = cell.map(|c| c.div_euclid(16));
            let [x, y, z] = cell.map(|c| c.rem_euclid(16) as usize);
            let section = sections.entry(at).or_insert_with(|| Section::empty(0, 0));
            section.set_blocks(&[(block_index(x, y, z) as u16, 1)], 16, |i| i == 0);
        }
        Self(sections)
    }
}
impl rc_physics::World for View {
    fn state(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        let key = [x, y, z].map(|c| c.div_euclid(16));
        let [a, b, c] = [x, y, z].map(|i| i.rem_euclid(16) as usize);
        Some(
            self.0
                .get(&key)
                .map_or(0, |s| s.blocks.get(block_index(a, b, c))),
        )
    }
    fn collision(&self, x: i32, y: i32, z: i32, out: &mut Vec<Aabb>) -> bool {
        if self.state(x, y, z) == Some(1) {
            out.push(Aabb::UNIT);
        }
        false
    }
}

pub(super) fn walk(w: &World, p: [f64; 3], d: [f64; 3]) -> [f64; 3] {
    let body = Aabb {
        min: [-0.3, 0., -0.3],
        max: [0.3, 1.8, 0.3],
    }
    .offset(p[0], p[1], p[2]);
    let delta = collide::resolve(&View::new(w), &body, d, true, 0.6);
    std::array::from_fn(|i| p[i] + delta[i])
}

pub(super) fn roundtrip(count: u8) {
    use rc_proto::nbt::Nbt;
    use rc_sim::{
        containers::{read_items, write_items},
        player::Stack,
    };
    let slots = [
        None,
        Some(Stack {
            id: "atomic:planks".into(),
            count: count.into(),
            components: None,
        }),
    ];
    assert_eq!(rc_sim::recipes::trim(&slots, 2), Some((1, 1, 1, 0)));
    let mut tag = Nbt::Compound(Vec::new());
    write_items(&mut tag, &slots);
    assert_eq!(read_items(&tag, 2), slots);
}
