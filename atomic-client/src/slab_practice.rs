//! An isolated slab exercise. Existing WorldDoc formats never receive slabs.
use crate::{
    Cell, Failure, World, allowed,
    geometry::{Aabb, Face, ShapeHit, SlabKind},
    read_existing_save, write_save,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

const LIMIT: u64 = 256 * 1024;
const NAME: &str = "atomic:slab_practice";
const INITIAL: [(Cell, SlabKind); 3] = [
    ([-2, 1, 2], SlabKind::Top),
    ([0, 1, 2], SlabKind::Bottom),
    ([2, 1, 2], SlabKind::Double),
];

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    version: u8,
    kind: String,
    slabs: Vec<(Cell, SlabKind)>,
}

pub(crate) struct Practice {
    path: PathBuf,
    previous: Option<Vec<u8>>,
    world: World,
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, Failure> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => read_existing_save(path, LIMIT),
        Ok(_) => Err("slab practice save is not a regular file".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Practice {
    pub fn open(path: &Path) -> Result<Self, Failure> {
        let previous = read(path)?;
        let rows = if let Some(raw) = &previous {
            let doc: Doc = serde_json::from_slice(raw)?;
            if doc.version != 1 || doc.kind != NAME {
                return Err("unsupported slab practice save; leaving the file intact".into());
            }
            doc.slabs
        } else {
            INITIAL.to_vec()
        };
        let mut world = World::starter();
        let mut seen = BTreeSet::new();
        for (c, form) in rows {
            if !seen.insert(c) || !world.put_slab(c, form) {
                return Err("duplicate or invalid slab in the practice save".into());
            }
        }
        Ok(Self {
            path: path.to_owned(),
            previous,
            world,
        })
    }

    pub const fn world(&self) -> &World {
        &self.world
    }

    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn save(&mut self) -> Result<(), Failure> {
        if read(&self.path)? != self.previous {
            return Err("the slab practice save changed; leaving the file intact".into());
        }
        let doc = Doc {
            version: 1,
            kind: NAME.to_owned(),
            slabs: self.world.slabs.iter().map(|(&c, &s)| (c, s)).collect(),
        };
        if serde_json::to_vec(&doc)?.len() as u64 > LIMIT {
            return Err("too many slabs to save safely".into());
        }
        write_save(&self.path, &doc)?;
        self.previous = read(&self.path)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Selected {
    pub cell: Cell,
    pub hit: ShapeHit,
}

/// Walk the intersected voxel cells, but test the shape itself before selecting.
pub(crate) fn select(
    world: &World,
    origin: [f64; 3],
    direction: [f64; 3],
    reach: f64,
) -> Option<Selected> {
    if !world.ray_origin_valid(origin) || !(0. ..=32.).contains(&reach) {
        return None;
    }
    let magnitude = direction[0].hypot(direction[1]).hypot(direction[2]);
    if magnitude <= 0. || !magnitude.is_finite() {
        return None;
    }
    let d = direction.map(|v| v / magnitude);
    let mut c = origin.map(|x| x.floor() as i32);
    let mut step = [0; 3];
    let mut at = [f64::INFINITY; 3];
    let mut dt = [f64::INFINITY; 3];
    for i in 0..3 {
        if d[i] != 0. {
            step[i] = if d[i] > 0. { 1 } else { -1 };
            let edge = c[i] + i32::from(step[i] > 0);
            at[i] = (f64::from(edge) - origin[i]) / d[i];
            dt[i] = d[i].abs().recip();
        }
    }
    for _ in 0..128 {
        if world.resident_action_cell(c) && let Some(hit) = world.shape(c).and_then(|b| b.clip(origin, d, reach)) {
            return Some(Selected { cell: c, hit });
        }
        let axis = (0..3).min_by(|&a, &b| at[a].total_cmp(&at[b]))?;
        if at[axis] > reach || !at[axis].is_finite() {
            return None;
        }
        c[axis] += step[axis];
        at[axis] += dt[axis];
    }
    None
}

pub(crate) fn plan(world: &World, select: Selected) -> Option<(Cell, SlabKind)> {
    let c = select.cell;
    if world.is_streaming() && (!world.resident_action_cell(c) || world.shape(c).is_none()) {return None;}
    let Face { axis, positive } = select.hit.face?;
    if axis == 1
        && matches!(
            (world.slab(c), positive),
            (Some(SlabKind::Bottom), true) | (Some(SlabKind::Top), false)
        )
    {
        return Some((c, SlabKind::Double));
    }
    let mut dest = c;
    dest[axis] += if positive { 1 } else { -1 };
    if if world.is_streaming() { !world.resident_action_cell(dest) } else { !allowed(dest) || dest[1] < 1 } {
        return None;
    }
    let above_midpoint = select.hit.point[1] - f64::from(c[1]) > 0.5;
    let place_top = if axis == 1 { !positive } else { above_midpoint };
    let requested = if place_top {
        SlabKind::Top
    } else {
        SlabKind::Bottom
    };
    match (world.slab(dest), requested) {
        (None, _) if !world.solid(dest) => Some((dest, requested)),
        (Some(SlabKind::Bottom), SlabKind::Top) | (Some(SlabKind::Top), SlabKind::Bottom) => {
            Some((dest, SlabKind::Double))
        }
        _ => None,
    }
}

pub(crate) fn place(
    world: &mut World,
    select: Selected,
    accepts: impl FnOnce(Aabb) -> bool,
) -> bool {
    let Some((c, kind)) = plan(world, select) else {
        return false;
    };
    accepts(kind.shape().at(c)) && world.put_slab(c, kind)
}

pub(crate) fn remove(world: &mut World, target: Cell) -> bool {
    world.slab(target).is_some() && world.set(target, false)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Material, movement::Player};
    use macroquad::prelude::*;

    #[test]
    fn trace_passes_the_empty_half_and_selects_the_inner_face() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Practice::open(&d.path().join("slabs.json")).unwrap();
        let a = [-1, 2, 0];
        let b = [-1, 2, -2];
        p.world_mut().put_slab(a, SlabKind::Bottom);
        p.world_mut().put_slab(b, SlabKind::Top);
        let picked = select(p.world(), [-0.5, 2.75, 2.0], [0., 0., -1.], 6.).unwrap();
        assert_eq!(picked.cell, b);
        assert_eq!(
            picked.hit.face,
            Some(Face {
                axis: 2,
                positive: true
            })
        );
        let close = select(p.world(), [-0.5, 3.2, 0.5], [0., -1., 0.], 0.6);
        assert!(close.is_none());
        let near = select(p.world(), [-0.5, 3.2, 0.5], [0., -1., 0.], 0.8).unwrap();
        assert_eq!(near.cell, a);
        assert_eq!(
            near.hit.face,
            Some(Face {
                axis: 1,
                positive: true
            })
        );
        assert_eq!(near.hit.point[1], 2.5);
    }

    #[test]
    fn clicks_place_bottom_or_top_and_merge_only_into_free_half() {
        let mut w = World::starter();
        let top_floor = select(&w, [-0.5, 4., 1.5], [0., -1., 0.], 6.).unwrap();
        assert_eq!(plan(&w, top_floor), Some(([-1, 1, 1], SlabKind::Bottom)));
        assert!(place(&mut w, top_floor, |_| true));
        let inner = select(&w, [-0.5, 4., 1.5], [0., -1., 0.], 6.).unwrap();
        assert_eq!(plan(&w, inner), Some(([-1, 1, 1], SlabKind::Double)));
        assert!(!place(&mut w, inner, |_| false));
        assert_eq!(w.slab([-1, 1, 1]), Some(SlabKind::Bottom));
        assert!(place(&mut w, inner, |_| true));
        assert_eq!(w.slab([-1, 1, 1]), Some(SlabKind::Double));
        assert!(w.place([0, 3, 0], Material::Stone));
        let under = select(&w, [0.5, 1.4, 0.5], [0., 1., 0.], 6.).unwrap();
        assert_eq!(plan(&w, under), Some(([0, 2, 0], SlabKind::Top)));
        assert!(w.place([0, 1, 0], Material::Stone));
        for (height, kind) in [
            (1.49, SlabKind::Bottom),
            (1.50, SlabKind::Bottom),
            (1.51, SlabKind::Top),
        ] {
            let side = select(&w, [-2., height, 0.5], [1., 0., 0.], 6.).unwrap();
            assert_eq!(plan(&w, side), Some(([-1, 1, 0], kind)));
        }
        let edge = select(&w, [-15.5, 4., 0.5], [0., -1., 0.], 6.).unwrap();
        assert_eq!(plan(&w, edge), Some(([-16, 1, 0], SlabKind::Bottom)));
    }

    #[test]
    fn standing_uses_the_real_height_of_the_lower_slab_in_the_sandbox() {
        let mut w = World::starter();
        w.put_slab([0, 1, 5], SlabKind::Bottom);
        let mut p = Player::spawn(&w);
        let initial = p.position().y;
        for _ in 0..60 {
            p.tick(&w, Vec3::ZERO, false, 1. / 60.);
        }
        assert!((p.position().y - 1.5).abs() < 0.00001);
        assert!((initial - 1.5).abs() < 0.00001);
        let b = p.body().unwrap();
        assert!(!b.overlaps(SlabKind::Bottom.shape().at([0, 1, 5])));
        assert!(b.overlaps(SlabKind::Double.shape().at([0, 1, 5])));
    }

    #[test]
    fn approach_then_jump_and_land_on_the_actual_half_height() {
        let p = tempfile::tempdir().unwrap();
        let practice = Practice::open(&p.path().join("slabs.json")).unwrap();
        let world = practice.world();
        let mut player = Player::spawn(world);
        let step = 1. / 60.;
        for _ in 0..50 {
            player.tick(world, Vec3::NEG_Z, false, step);
        }
        assert!((player.position().z - 3.3).abs() < 0.0001);
        assert_eq!(player.position().y, 1.);
        player.tick(world, Vec3::NEG_Z, true, step);
        for _ in 0..11 {
            player.tick(world, Vec3::NEG_Z, false, step);
        }
        for _ in 0..60 {
            player.tick(world, Vec3::ZERO, false, step);
        }
        // A brief part of the jump hits the side before the feet rise above it.
        // What matters is a stable landing inside the physical footprint.
        assert!(
            (2.0..3.0).contains(&player.position().z),
            "settled pose: {:?}",
            player.position()
        );
        assert_eq!(player.position().y, 1.5);
    }

    #[test]
    fn saved_slabs_round_trip_without_overwriting_other_formats_or_newer_edits() {
        let d = tempfile::tempdir().unwrap();
        let save = d.path().join("slabs.json");
        let orig = d.path().join("world.json");
        let plain = World::starter();
        plain.save(&orig).unwrap();
        let old = std::fs::read(&orig).unwrap();
        assert!(Practice::open(&orig).is_err());
        let mut p = Practice::open(&save).unwrap();
        p.world_mut().put_slab([-3, 2, 0], SlabKind::Bottom);
        p.world_mut().put_slab([-2, 2, 0], SlabKind::Top);
        p.world_mut().put_slab([-1, 2, 0], SlabKind::Double);
        assert!(p.world().save(&orig).is_err());
        p.save().unwrap();
        let mut other = Practice::open(&save).unwrap();
        assert_eq!(other.world().slab([-3, 2, 0]), Some(SlabKind::Bottom));
        assert_eq!(other.world().slab([-2, 2, 0]), Some(SlabKind::Top));
        assert_eq!(other.world().slab([-1, 2, 0]), Some(SlabKind::Double));
        assert!(other.world_mut().set([-1, 2, 0], false));
        other.save().unwrap();
        assert!(p.save().is_err());
        assert_eq!(std::fs::read(&orig).unwrap(), old);
        assert_eq!(
            Practice::open(&save).unwrap().world().slab([-1, 2, 0]),
            None
        );
        let broken = br#"{"version":1,"kind":"atomic:slab_practice","slabs":[[[0,1,4],"bottom"],[[0,1,4],"top"]]}"#;
        std::fs::write(&save, broken).unwrap();
        assert!(Practice::open(&save).is_err());
        assert_eq!(std::fs::read(&save).unwrap(), broken);
    }
}
