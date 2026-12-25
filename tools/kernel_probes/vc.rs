use super::*;
use glam::{DVec3, IVec3};
use voxelcraft::{
    physics::{self, BlockSource, Shape},
    world::block::Block,
};

struct View<'a>(&'a World);
impl BlockSource for View<'_> {
    fn block(&self, p: IVec3) -> Option<Block> {
        Some(match self.0.material(p.to_array()) {
            Some(Material::Wood) => Block::LOG,
            Some(_) => Block::STONE,
            None => Block::AIR,
        })
    }
}

pub(super) fn walk(w: &World, p: [f64; 3], d: [f64; 3]) -> [f64; 3] {
    // Follow player/travel.rs. The generic move_box path deliberately pads
    // the body by 1e-5 and therefore disagrees on exact face contact.
    let pos = DVec3::from_array(p);
    let delta = DVec3::from_array(d);
    let (min, max) = Shape::new(0.3, 1.8).aabb(pos);
    let mut boxes = Vec::new();
    physics::colliders(
        &View(w),
        min + delta.min(DVec3::ZERO),
        max + delta.max(DVec3::ZERO),
        &mut boxes,
    );
    (pos + physics::collide_with(&boxes, min, max, delta)).to_array()
}

pub(super) fn roundtrip(count: u8) {
    let mut inv = voxelcraft::inventory::Inventory::default();
    let mut grid = voxelcraft::crafting::Grid::new(2);
    grid.cells[3] = Some(voxelcraft::inventory::Stack::new(Block::LOG, 2));
    while let Some(out) = grid.result() {
        assert_eq!(out.item, Block::PLANKS.into());
        assert_eq!(inv.add_stack(out), 0);
        grid.consume();
    }
    assert!(grid.cells.iter().all(Option::is_none));
    assert_eq!(inv.get(0).unwrap().count, count);
    assert_eq!(inv.take_one(0), Some(Block::PLANKS.into()));
    assert_eq!(inv.add(Block::PLANKS, 1), 0);
    assert_eq!(inv.get(0).unwrap().count, count);
}
