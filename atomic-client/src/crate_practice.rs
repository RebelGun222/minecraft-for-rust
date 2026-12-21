//! An isolated single-container exercise. No state is stored in any existing
//! creative, survival or Ore Practice file.
use crate::rules::{
    ContextKind, GridStack, LootContext, LootCrate,
    armorer::{TABLE, practice_rules, stack_limit},
};
use crate::{Failure, read_existing_save, write_save};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

const VERSION: u8 = 1;
const SEED: u64 = 0x41_54_4f_4d_49_43_0d_03;
const LIMIT: u64 = 16 * 1024;
const BAR: usize = 9;
const ROWS: usize = 27;

#[derive(Clone, Copy)]
pub enum Grab {
    One,
    Whole,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    version: u8,
    chest: LootCrate,
    hotbar: [Option<GridStack>; BAR],
}

pub struct Session {
    path: PathBuf,
    original: Option<Vec<u8>>,
    current: Save,
}

fn fresh() -> LootCrate {
    LootCrate::sealed(TABLE.to_owned(), SEED)
}
fn warm(chest: &mut LootCrate) -> Result<(), String> {
    chest.open(
        practice_rules(),
        &LootContext::empty(ContextKind::Container),
        stack_limit,
    )
}

fn storage_total<'a>(
    values: impl Iterator<Item = &'a GridStack>,
) -> Result<BTreeMap<&'a str, u16>, String> {
    let mut total = BTreeMap::new();
    for stack in values {
        if !stack_limit(&stack.item).is_some_and(|cap| (1..=cap).contains(&stack.count)) {
            return Err("invalid item or quantity in the practice room".into());
        }
        *total.entry(stack.item.as_str()).or_default() += stack.count;
    }
    Ok(total)
}

impl Save {
    fn valid(&self) -> Result<(), String> {
        if self.version != VERSION || !self.chest.is_from(TABLE, SEED) {
            return Err("unknown format or table for the practice room".into());
        }
        self.chest.valid(practice_rules(), stack_limit)?;
        let mut expected = fresh();
        if self.chest.generated() {
            warm(&mut expected)?;
        }
        let initial = storage_total(expected.slots().into_iter().flatten().flatten())?;
        let stored = storage_total(
            self.hotbar
                .iter()
                .flatten()
                .chain(self.chest.slots().into_iter().flatten().flatten()),
        )?;
        if initial != stored {
            return Err("invalid total loot across practice chest and hotbar".into());
        }
        Ok(())
    }
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, Failure> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => read_existing_save(path, LIMIT),
        Ok(_) => Err("practice save is not a regular file".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Session {
    pub fn open(path: &Path) -> Result<Self, Failure> {
        let original = read(path)?;
        let current = match original.as_deref() {
            Some(bytes) => serde_json::from_slice(bytes)?,
            None => Save {
                version: VERSION,
                chest: fresh(),
                hotbar: std::array::from_fn(|_| None),
            },
        };
        current.valid()?;
        Ok(Self {
            path: path.to_owned(),
            original,
            current,
        })
    }

    pub fn open_crate(&mut self) -> Result<(), String> {
        warm(&mut self.current.chest)
    }

    pub const fn contents(&self) -> Option<&[Option<GridStack>; ROWS]> {
        self.current.chest.slots()
    }

    pub const fn hotbar(&self) -> &[Option<GridStack>; BAR] {
        &self.current.hotbar
    }

    pub fn take(&mut self, slot: usize, grab: Grab) -> Result<Option<GridStack>, String> {
        let amount = match grab {
            Grab::One => 1,
            Grab::Whole => u16::MAX,
        };
        let mut hotbar = self.current.hotbar.clone();
        let moved = self
            .current
            .chest
            .take(slot, amount, |s| receive(&mut hotbar, s))?;
        if moved.is_some() {
            self.current.hotbar = hotbar;
        }
        Ok(moved)
    }

    pub fn save(&mut self) -> Result<(), Failure> {
        if read(&self.path)? != self.original {
            return Err("practice save has changed since opening; leaving it untouched".into());
        }
        self.current.valid()?;
        write_save(&self.path, &self.current)?;
        self.original = Some(serde_json::to_vec(&self.current)?);
        Ok(())
    }
}

fn receive(bar: &mut [Option<GridStack>; BAR], offered: &GridStack) -> bool {
    let Some(limit) = stack_limit(&offered.item) else {
        return false;
    };
    let capacity: u16 = bar
        .iter()
        .map(|cell| match cell {
            Some(existing) if existing.item == offered.item => limit.saturating_sub(existing.count),
            None => limit,
            _ => 0,
        })
        .sum();
    if !(1..=capacity).contains(&offered.count) {
        return false;
    }
    let mut left = offered.count;
    for existing in bar.iter_mut().flatten().filter(|s| s.item == offered.item) {
        let delta = left.min(limit.saturating_sub(existing.count));
        existing.count += delta;
        left -= delta;
    }
    for empty in bar.iter_mut().filter(|s| s.is_none()) {
        if left == 0 {
            break;
        }
        let n = left.min(limit);
        *empty = Some(GridStack {
            item: offered.item.clone(),
            count: n,
        });
        left -= n;
    }
    debug_assert_eq!(left, 0);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn over_capacity_leaves_even_an_existing_merge_target_untouched() {
        let mut bar = std::array::from_fn(|_| {
            Some(GridStack {
                item: "minecraft:bread".into(),
                count: 64,
            })
        });
        bar[0].as_mut().unwrap().count = 63;
        let before = bar.clone();
        let offered = GridStack {
            item: "minecraft:bread".into(),
            count: 2,
        };
        assert!(!receive(&mut bar, &offered));
        assert_eq!(bar, before);
        assert!(receive(
            &mut bar,
            &GridStack {
                count: 1,
                ..offered
            }
        ));
        assert_eq!(bar[0].as_ref().unwrap().count, 64);
    }
}
