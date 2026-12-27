//! Atomic block identities over Rustcraft's packed 16³ sections.
//! Zero is empty. The implicit old ground block has its own code so an
//! explicitly serialized grass material can still round-trip unchanged.
//! Codes never leave memory. Only the original names enter a save.
use crate::{BlockAt, Cell, Material};
use rc_world::{SECTION_BLOCKS, Section, block_index};
use std::collections::BTreeMap;

const AIR: u32 = 0;
const GROUND: u32 = 1;
const FIRST_NAMED: u32 = 2;

pub(crate) fn address(cell: Cell) -> (Cell, u16) {
    let section = cell.map(|c| c.div_euclid(16));
    let [x, y, z] = cell.map(|c| c.rem_euclid(16) as usize);
    (section, block_index(x, y, z) as u16)
}

fn cell_at(key: Cell, index: usize) -> Cell {
    let local = [index & 15, index >> 8, (index >> 4) & 15];
    std::array::from_fn(|i| key[i] * 16 + local[i] as i32)
}

#[derive(Default)]
pub(crate) struct Sections {
    chunks: BTreeMap<Cell, Section>,
    names: Vec<BlockAt>,
    shared: usize,
    minerals: usize,
    encoded_charge:usize,
}

impl Sections {
    fn code(&self, cell: Cell) -> u32 {
        let (key, index) = address(cell);
        self.chunks
            .get(&key)
            .map_or(AIR, |s| s.blocks.get(index.into()))
    }

    fn named(&self, id: u32) -> BlockAt {
        self.names[(id - FIRST_NAMED) as usize]
    }

    pub(crate) fn get(&self, cell: Cell) -> Option<BlockAt> {
        match self.code(cell) {
            AIR => None,
            GROUND => Some(BlockAt::Legacy(Material::Grass)),
            id => Some(self.named(id)),
        }
    }

    pub(crate) fn occupied(&self, cell: Cell) -> bool {
        self.code(cell) != AIR
    }

    /// Conservative v15 compact world JSON charge. Coordinate array plus
    /// comma at most 14 bytes; reserve full companion worst case for
    /// wood axis/cobble slab even when not yet used, and enough for names.
    pub(crate) fn charge_for(cell:Cell,block:Option<BlockAt>)->usize{
        14+match block {
            None if cell[1]>=0=>0,
            Some(BlockAt::Legacy(Material::Stone)) if cell[1]<0=>0,
            Some(BlockAt::Legacy(Material::Wood|Material::Cobblestone))=>64,
            Some(BlockAt::Shared(c))=>24+c.atomic_key().len(),
            _=>40,
        }
    }
    pub(crate) fn encoded_charge(&self)->usize{self.encoded_charge}
    pub(crate) fn shared_count(&self) -> usize {
        self.shared
    }

    pub(crate) fn has_minerals(&self) -> bool {
        self.minerals != 0
    }

    fn intern(&mut self, value: BlockAt) -> u32 {
        let index = self
            .names
            .iter()
            .position(|v| match (*v, value) {
                (BlockAt::Legacy(a), BlockAt::Legacy(b)) => a == b,
                (BlockAt::Shared(a), BlockAt::Shared(b)) => a.atomic_key() == b.atomic_key(),
                _ => false,
            })
            .unwrap_or_else(|| {
                self.names.push(value);
                self.names.len() - 1
            });
        FIRST_NAMED + index as u32
    }

    /// None means the implicit material of a v1 world, never air.
    pub(crate) fn insert(&mut self, cell: Cell, block: Option<BlockAt>) -> bool {
        if self.occupied(cell) {
            return false;
        }
        self.encoded_charge+=Self::charge_for(cell,block);
        let code = match block {
            None => GROUND,
            Some(value) => {
                match value {
                    BlockAt::Native(..)=>unreachable!("generated cells are not overlay items"),
                    BlockAt::Shared(_) => self.shared += 1,
                    BlockAt::Legacy(m) if m.is_mineral_cube() => self.minerals += 1,
                    _ => {}
                }
                self.intern(value)
            }
        };
        let (key, index) = address(cell);
        let section = self
            .chunks
            .entry(key)
            .or_insert_with(|| Section::empty(AIR, 0));
        section.set_blocks(&[(index, code)], 16, |c| c == AIR);
        true
    }

    pub(crate) fn remove(&mut self, cell: Cell) -> bool {
        let Some(old)=self.get(cell) else{return false;};
        self.encoded_charge-=Self::charge_for(cell,if self.code(cell)==GROUND{None}else{Some(old)});
        match Some(old) {
            None => unreachable!(),
            Some(BlockAt::Shared(_)) => self.shared -= 1,
            Some(BlockAt::Legacy(m)) if m.is_mineral_cube() => self.minerals -= 1,
            _ => {}
        }
        let (key, index) = address(cell);
        let section = self
            .chunks
            .get_mut(&key)
            .expect("occupied cell has a section");
        section.set_blocks(&[(index, AIR)], 16, |c| c == AIR);
        if section.is_empty() {
            self.chunks.remove(&key);
        }
        true
    }

    /// Unpack at most the 2×2 horizontal sections for one 32-wide donor tile column.
    /// Never traverse or allocate snapshots for edits left behind on previous visits.
    pub(crate) fn append_column(&self, [cx,cz]:[i32;2], out:&mut Vec<Cell>) {
        use atomic_voxelgen::{SEA_LEVEL,WORLD_HEIGHT};
        let mut scratch=[0;SECTION_BLOCKS];
        for sx in cx*2..cx*2+2 {
            for sy in (-SEA_LEVEL).div_euclid(16)..=(WORLD_HEIGHT-SEA_LEVEL-1).div_euclid(16) {
                for sz in cz*2..cz*2+2 {
                    let key=[sx,sy,sz];
                    if let Some(section)=self.chunks.get(&key) {
                        section.blocks.unpack_into(&mut scratch);
                        out.extend(scratch.iter().enumerate()
                            .filter(|(_,id)|**id!=AIR)
                            .map(|(i,_)|cell_at(key,i)));
                    }
                }
            }
        }
    }

    // Sort only when taking a snapshot. Preserve the deterministic x/y/z
    // order of the pre-section saves and the tie-break in spawn selection.
    pub(crate) fn snapshot(&self) -> Vec<(Cell, Option<BlockAt>)> {
        let mut rows = Vec::with_capacity(self.chunks.values().map(|s| s.non_empty as usize).sum());
        let mut ids = [0; SECTION_BLOCKS];
        for (&key, section) in &self.chunks {
            section.blocks.unpack_into(&mut ids);
            for (index, &id) in ids.iter().enumerate() {
                if id != AIR {
                    rows.push((cell_at(key, index), (id != GROUND).then(|| self.named(id))));
                }
            }
        }
        rows.sort_unstable_by_key(|r| r.0);
        rows
    }

    #[cfg(test)]
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared_cubes::CubeRegistry;

    #[test]
    fn address_is_bijective_across_negative_section_seams() {
        for x in [-32769, -17, -16, -1, 0, 15, 16, i32::MIN, i32::MAX] {
            for y in -17..=17 {
                for z in -17..=17 {
                    let p = [x, y, z];
                    let (key, i) = address(p);
                    assert!(usize::from(i) < SECTION_BLOCKS);
                    assert_eq!(cell_at(key, i.into()), p);
                }
            }
        }
    }

    #[test]
    fn all_admitted_materials_and_shared_cubes_survive_palette_growth_and_clear() {
        let mut sections = Sections::default();
        for (i, kind) in Material::CATALOG.into_iter().enumerate() {
            assert!(sections.insert([(i % 16) as i32, 0, 0], Some(BlockAt::Legacy(kind))));
        }
        let registry = CubeRegistry::embedded();
        for (i, cube) in registry.entries().enumerate() {
            let at = [(i % 16) as i32, 1 + (i / 16) as i32, 0];
            assert!(sections.insert(at, Some(BlockAt::Shared(cube))));
            assert!(!sections.insert(at, None));
        }
        assert_eq!(sections.chunks.len(), 1);
        assert!(sections.has_minerals());
        assert_eq!(sections.shared_count(), registry.len());
        let rows = sections.snapshot();
        assert_eq!(rows.len(), Material::CATALOG.len() + registry.len());
        for (i, kind) in Material::CATALOG.into_iter().enumerate() {
            assert!(matches!(sections.get([i as i32,0,0]), Some(BlockAt::Legacy(m)) if m == kind));
        }
        for (i, cube) in registry.entries().enumerate() {
            let at = [(i % 16) as i32, 1 + (i / 16) as i32, 0];
            assert!(
                matches!(sections.get(at), Some(BlockAt::Shared(c)) if c.atomic_key() == cube.atomic_key())
            );
        }
        for (pos, _) in rows {
            assert!(sections.remove(pos));
            assert!(!sections.remove(pos));
        }
        assert!(sections.chunks.is_empty());
        assert!(!sections.has_minerals());
        assert_eq!(sections.shared_count(), 0);
    }
}
