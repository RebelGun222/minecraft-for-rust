//! Separate practice state for compound stone steps; regular worlds never contain these states.
use crate::{
    Cell, Failure, Material, World, allowed,
    geometry::{
        Aabb, Face,
        micro::MicroTarget,
        stairs::{self, Corner, Facing, Half},
    },
    read_existing_save, write_save,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const LIMIT: u64 = 256 * 1024;
const NAME: &str = "atomic:stair_practice";
const INITIAL: [(Cell, State); 3] = [
    (
        [0, 1, 3],
        State {
            facing: Facing::North,
            half: Half::Bottom,
            corner: Corner::Straight,
        },
    ),
    (
        [-1, 1, 2],
        State {
            facing: Facing::North,
            half: Half::Bottom,
            corner: Corner::InnerLeft,
        },
    ),
    (
        [1, 1, 2],
        State {
            facing: Facing::East,
            half: Half::Top,
            corner: Corner::OuterRight,
        },
    ),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct State {
    pub facing: Facing,
    pub half: Half,
    pub corner: Corner,
}
impl State {
    pub fn mask(self) -> u8 {
        stairs::mask(self.facing, self.half, self.corner)
    }
    pub fn pieces(self) -> impl Iterator<Item = Aabb> {
        stairs::boxes(self.facing, self.half, self.corner)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    version: u8,
    kind: String,
    stairs: Vec<(Cell, State)>,
}

pub(crate) struct Practice {
    path: PathBuf,
    previous: Option<Vec<u8>>,
    world: World,
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, Failure> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => read_existing_save(path, LIMIT),
        Ok(_) => Err("stair practice save is not a regular file".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Practice {
    pub fn open(path: &Path) -> Result<Self, Failure> {
        let previous = read(path)?;
        let rows = if let Some(b) = &previous {
            let d: Doc = serde_json::from_slice(b)?;
            if d.version != 1 || d.kind != NAME {
                return Err("unsupported stair practice save".into());
            }
            d.stairs
        } else {
            INITIAL.to_vec()
        };
        let mut world = World::starter();
        for c in [[0, 1, 2], [0, 1, 1]] {
            world.place(c, Material::Stone);
        }
        let mut seen = BTreeSet::new();
        for (c, state) in rows {
            if !seen.insert(c) || !world.put_stair(c, state) {
                return Err("duplicate or invalid stair in the practice save".into());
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
            return Err("stair practice changed since opening; leaving the file intact".into());
        }
        let doc = Doc {
            version: 1,
            kind: NAME.to_owned(),
            stairs: self.world.stairs.iter().map(|(&c, &s)| (c, s)).collect(),
        };
        if serde_json::to_vec(&doc)?.len() as u64 > LIMIT {
            return Err("too many stairs to save safely".into());
        }
        write_save(&self.path, &doc)?;
        self.previous = read(&self.path)?;
        Ok(())
    }
}

fn heading(camera: [f64; 3]) -> Option<Facing> {
    let [x, _, z] = camera;
    if !x.is_finite() || !z.is_finite() || (x == 0. && z == 0.) {
        return None;
    }
    Some(if x.abs() > z.abs() {
        if x > 0. { Facing::East } else { Facing::West }
    } else if z > 0. {
        Facing::South
    } else {
        Facing::North
    })
}

pub(crate) fn plan(world: &World, target: MicroTarget, camera: [f64; 3]) -> Option<(Cell, State)> {
    let Face { axis, positive } = target.hit.face?;
    let mut c = target.cell;
    c[axis] += if positive { 1 } else { -1 };
    if !allowed(c) || c[1] < 1 || world.solid(c) {
        return None;
    }
    let top = if axis == 1 {
        !positive
    } else {
        target.hit.point[1] - f64::from(target.cell[1]) > 0.5
    };
    Some((
        c,
        State {
            facing: heading(camera)?,
            half: if top { Half::Top } else { Half::Bottom },
            corner: Corner::Straight,
        },
    ))
}
pub(crate) fn place(
    world: &mut World,
    target: MicroTarget,
    camera: [f64; 3],
    accepts: impl Fn(Aabb) -> bool,
) -> bool {
    let Some((c, state)) = plan(world, target, camera) else {
        return false;
    };
    state.pieces().all(|b| accepts(b.at(c))) && world.put_stair(c, state)
}
pub(crate) fn remove(world: &mut World, cell: Cell) -> bool {
    world.stair(cell).is_some() && world.set(cell, false)
}

#[cfg(test)]
mod tests;
