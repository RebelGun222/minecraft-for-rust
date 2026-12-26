//! Cursor-driven ordinary Survival inventory: no preselected recipe or amount-only shortcut.
use crate::armor264::{ArmorSlots, BodySlot, compatible_slot};
use crate::catalog::{Item, Station, catalog};
use crate::rules::{GridStack, GridTransaction, RuleSet};
use crate::survival::{SLOT_COUNT, STORAGE_COUNT, Stack, Survival};
use std::{cell::Cell, sync::Arc};

type Grid = [[Option<Stack>; 3]; 3];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Slot {
    Hot(usize),
    Bag(usize),
    Armor(BodySlot),
    Ingredient(usize),
    Output,
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Mouse {
    Left,
    Right,
}

pub(crate) struct Crafting {
    station: Station,
    before_hot: [Option<Stack>; SLOT_COUNT],
    before_bag: [Option<Stack>; STORAGE_COUNT],
    pub hot: [Option<Stack>; SLOT_COUNT],
    pub bag: [Option<Stack>; STORAGE_COUNT],
    before_equipped: ArmorSlots,
    pub(crate) equipped: ArmorSlots,
    pub(crate) armor_active: bool,
    pub ingredients: Grid,
    carried: Option<Stack>,
    preferred: Option<Arc<RuleSet>>,
    preview_cache: Cell<Option<(Grid, Option<Stack>)>>,
}

pub(super) fn matches_stack(a: Stack, b: Stack) -> bool {
    a.item == b.item && a.wear == b.wear
}
pub(super) fn capacity(item: Item) -> u8 {
    catalog().item(item).stack_limit
}

pub(super) fn click_stack(held: &mut Option<Stack>, dest: &mut Option<Stack>, mouse: Mouse) {
    match (mouse, *held, *dest) {
        (Mouse::Left, Some(mut cursor), Some(mut slot)) if matches_stack(cursor, slot) => {
            let n = cursor
                .count
                .min(capacity(slot.item).saturating_sub(slot.count));
            cursor.count -= n;
            slot.count += n;
            *held = (cursor.count > 0).then_some(cursor);
            *dest = Some(slot);
        }
        (Mouse::Left, _, _) => std::mem::swap(held, dest),
        (Mouse::Right, None, Some(mut slot)) => {
            let n = slot.count.div_ceil(2);
            slot.count -= n;
            *held = Some(Stack { count: n, ..slot });
            *dest = (slot.count > 0).then_some(slot);
        }
        (Mouse::Right, Some(mut cursor), None) => {
            *dest = Some(Stack { count: 1, ..cursor });
            cursor.count -= 1;
            *held = (cursor.count > 0).then_some(cursor);
        }
        (Mouse::Right, Some(mut cursor), Some(mut slot))
            if matches_stack(cursor, slot) && slot.count < capacity(slot.item) =>
        {
            slot.count += 1;
            cursor.count -= 1;
            *held = (cursor.count > 0).then_some(cursor);
            *dest = Some(slot);
        }
        _ => {}
    }
}

// Two passes across all destinations: merge like stacks before taking an empty slot.
pub(crate) fn transfer<'a>(
    mut stack: Stack,
    slots: impl Iterator<Item = &'a mut Option<Stack>>,
) -> Option<Stack> {
    let mut empty = None;
    for slot in slots {
        match slot {
            Some(dest) if matches_stack(*dest, stack) => {
                let n = stack
                    .count
                    .min(capacity(stack.item).saturating_sub(dest.count));
                dest.count += n;
                stack.count -= n;
                if stack.count == 0 {
                    return None;
                }
            }
            None if empty.is_none() => empty = Some(slot),
            _ => {}
        }
    }
    if let Some(slot) = empty {
        *slot = Some(stack);
        None
    } else {
        Some(stack)
    }
}

pub(super) fn fit(
    hot: &mut [Option<Stack>; SLOT_COUNT],
    bag: &mut [Option<Stack>; STORAGE_COUNT],
    stack: Stack,
) -> bool {
    transfer(stack, hot.iter_mut().chain(bag)).is_none()
}

impl Crafting {
    pub(crate) fn new(state: &Survival, station: Station) -> Self {
        Self {
            station,
            before_hot: state.slots,
            before_bag: state.storage,
            hot: state.slots,
            bag: state.storage,
            before_equipped: state.equipped,
            equipped: state.equipped,
            armor_active: station == Station::Hands && state.vitals().is_some() && !state.vitals_dead(),
            ingredients: [[None; 3]; 3],
            carried: None,
            preferred: None,
            preview_cache: Cell::new(None),
        }
    }
    #[cfg(test)]
    pub(crate) fn with_rules(
        state: &Survival,
        station: Station,
        preferred: Option<Arc<RuleSet>>,
    ) -> Self {
        let mut editor = Self::new(state, station);
        editor.preferred = preferred;
        editor
    }

    pub(crate) fn surrender(self,state:&mut Survival)->Vec<Stack>{
        // Our editor owns a staged copy until closed. Materialise the owned
        // slots (not the old snapshot), then return only grid + cursor.
        state.slots=self.hot;
        state.storage=self.bag;
        state.equipped=self.equipped;
        self.ingredients.into_iter().flatten().flatten().chain(self.carried).collect()
    }

    pub fn side(&self) -> usize {
        if self.station == Station::Hands { 2 } else { 3 }
    }
    pub fn cursor(&self) -> Option<Stack> {
        self.carried
    }

    fn product(&self) -> Result<Option<GridTransaction>, String> {
        if let Some(rules) = &self.preferred
            && let Some(result) = self.product_from(rules, false)?
        {
            return Ok(Some(result));
        }
        let result = self.product_from(RuleSet::recipes264(), true)?;
        Ok(result.filter(|tx| {
            catalog().item_from_java(&tx.output.item).is_some_and(|id| {
                !matches!(
                    id,
                    Item::Coal
                        | Item::RawIron
                        | Item::IronIngot
                        | Item::OakFenceGate
                        | Item::CoalBlock
                        | Item::IronBlock
                        | Item::RawIronBlock
                )
            })
        }))
    }

    fn product_from(
        &self,
        rules: &RuleSet,
        error_if_unverified: bool,
    ) -> Result<Option<GridTransaction>, String> {
        if self
            .ingredients
            .iter()
            .flatten()
            .flatten()
            .any(|s| s.wear != 0)
        {
            return Ok(None);
        }
        let bench = self.station == Station::Workbench;
        let grid = self.ingredients.map(|r| {
            r.map(|s| {
                s.map(|i| GridStack {
                    item: catalog().item(i.item).java_key.clone(),
                    count: u16::from(i.count),
                })
            })
        });
        let limits = |key: &str| {
            catalog()
                .item_from_java(key)
                .map(|i| u16::from(capacity(i)))
        };
        Ok(if error_if_unverified {
            rules.catalog_transaction(bench, &grid, limits)?
        } else {
            rules.catalog_transaction_if_proven(bench, &grid, limits)?
        }
        .map(|(_, plan)| plan))
    }

    fn concrete(item: &GridStack) -> Option<Stack> {
        let id = catalog().item_from_java(&item.item)?;
        let n = u8::try_from(item.count).ok()?;
        (n > 0 && n <= capacity(id)).then_some(Stack {
            item: id,
            count: n,
            wear: 0,
        })
    }
    pub fn preview(&self) -> Option<Stack> {
        if let Some((previous, result)) = self.preview_cache.get()
            && previous == self.ingredients
        {
            return result;
        }
        let result = self
            .product()
            .ok()
            .flatten()
            .and_then(|tx| Self::concrete(&tx.output));
        self.preview_cache.set(Some((self.ingredients, result)));
        result
    }
    #[cfg(test)]
    pub(crate) fn preview_from(&self, rules: &RuleSet) -> Result<Option<Stack>, String> {
        Ok(self
            .product_from(rules, true)?
            .and_then(|plan| Self::concrete(&plan.output)))
    }

    pub fn click(&mut self, where_: Slot, mouse: Mouse) -> Result<(), String> {
        let side = self.side();
        match where_ {
            Slot::Armor(slot) => {
                if !self.armor_active {return Err("Equipment is unavailable here".into());}
                if self.carried.is_some_and(|s|compatible_slot(s)!=Some(slot)) {return Err("This item does not fit that equipment slot".into());}
                click_stack(&mut self.carried, &mut self.equipped[slot.index()], mouse);
            }
            Slot::Hot(i) => click_stack(
                &mut self.carried,
                self.hot.get_mut(i).ok_or("Invalid hotbar slot")?,
                mouse,
            ),
            Slot::Bag(i) => click_stack(
                &mut self.carried,
                self.bag.get_mut(i).ok_or("Invalid inventory slot")?,
                mouse,
            ),
            Slot::Ingredient(i) if i / 3 < side && i % 3 < side => click_stack(
                &mut self.carried,
                &mut self.ingredients[i / 3][i % 3],
                mouse,
            ),
            Slot::Ingredient(_) => return Err("Grid slot outside the current crafting area".into()),
            Slot::Output => {
                let tx = self.product()?.ok_or("No recipe matches this grid")?;
                let out = Self::concrete(&tx.output).ok_or("Unsupported recipe result")?;
                let next = match self.carried {
                    None => out,
                    Some(old) if matches_stack(old, out) => {
                        let sum = old
                            .count
                            .checked_add(out.count)
                            .ok_or("Craft output does not fit the cursor")?;
                        if sum > capacity(out.item) {
                            return Err("Craft output does not fit the cursor".into());
                        }
                        Stack { count: sum, ..old }
                    }
                    Some(_) => return Err("Place the held stack before taking the result".into()),
                };
                let mut remaining = [[None; 3]; 3];
                for (i, d) in tx.remaining.iter().flatten().enumerate() {
                    if let Some(s) = d {
                        remaining[i / 3][i % 3] = Some(Self::concrete(s).ok_or("Unknown residue")?);
                    }
                }
                // Stage residues in copied inventory slots before committing.
                // A failed fit (including a partial merge) must not spend any
                // ingredient or duplicate any residue in the real editor.
                let mut hot = self.hot;
                let mut bag = self.bag;
                for residue in &tx.overflow {
                    let residue = Self::concrete(residue).ok_or("Unsupported recipe remainder")?;
                    if !fit(&mut hot, &mut bag, residue) {
                        return Err("The recipe remainder does not fit in the inventory".into());
                    }
                }
                // Reserve return space for the remaining grid and cursor, but
                // do not actually merge them until the editor is closed.
                let (mut close_hot, mut close_bag) = (hot, bag);
                if !remaining
                    .into_iter()
                    .flatten()
                    .flatten()
                    .chain(Some(next))
                    .all(|s| fit(&mut close_hot, &mut close_bag, s))
                {
                    return Err("The result and ingredients do not fit in the inventory".into());
                }
                self.hot = hot;
                self.bag = bag;
                self.ingredients = remaining;
                self.carried = Some(next);
            }
        }
        Ok(())
    }

    pub fn close(&self, state: &mut Survival) -> Result<(), String> {
        if state.slots != self.before_hot || state.storage != self.before_bag || state.equipped != self.before_equipped {
            return Err(
                "Inventory changed while crafting; the open session was not applied".into(),
            );
        }
        let mut hot = self.hot;
        let mut bag = self.bag;
        for stack in self
            .ingredients
            .into_iter()
            .flatten()
            .flatten()
            .chain(self.carried)
        {
            if !fit(&mut hot, &mut bag, stack) {
                return Err("Free an inventory slot before closing".into());
            }
        }
        state.slots = hot;
        state.storage = bag;
        state.equipped = self.equipped;
        Ok(())
    }
}

#[cfg(test)]
#[path = "quick_move_tests.rs"]
mod quick_move_tests;

impl Crafting {
    pub(crate) fn quick_move(&mut self, slot: Slot) -> Result<(), String> {
        // Donor player inventory priority: wear in its one free matching slot,
        // otherwise exchange hotbar and bag; unequip into bag, then hotbar.
        if self.armor_active {
            let src = match slot {Slot::Hot(i)=>self.hot.get_mut(i),Slot::Bag(i)=>self.bag.get_mut(i),_=>None};
            if let Some(src)=src && let Some(slot)=src.and_then(compatible_slot)
                && self.equipped[slot.index()].is_none() {
                self.equipped[slot.index()]=src.take();
                return Ok(());
            }
        }
        match slot {
            Slot::Armor(slot) => {
                if !self.armor_active {return Err("Equipment is unavailable here".into());}
                let src=&mut self.equipped[slot.index()];
                if let Some(stack)=*src {*src=transfer(stack,self.bag.iter_mut().chain(&mut self.hot));}
            }
            Slot::Hot(i) => {
                let src = self.hot.get_mut(i).ok_or("Invalid hotbar slot")?;
                if let Some(stack) = *src {
                    *src = transfer(stack, self.bag.iter_mut());
                }
            }
            Slot::Bag(i) => {
                let src = self.bag.get_mut(i).ok_or("Invalid inventory slot")?;
                if let Some(stack) = *src {
                    *src = transfer(stack, self.hot.iter_mut());
                }
            }
            Slot::Ingredient(i) if i / 3 < self.side() && i % 3 < self.side() => {
                let src = &mut self.ingredients[i / 3][i % 3];
                if let Some(stack) = *src {
                    *src = transfer(stack, self.bag.iter_mut().chain(&mut self.hot));
                }
            }
            Slot::Ingredient(_) => return Err("Grid slot outside the current crafting area".into()),
            Slot::Output => {
                let mut first = None;
                // A plain recipe consumes one from each participating stack. A new pattern
                // revealed below the original must not be crafted by the same click.
                let limit = self
                    .ingredients
                    .iter()
                    .flatten()
                    .flatten()
                    .map(|s| s.count)
                    .min()
                    .unwrap_or(0);
                for _ in 0..limit {
                    let Some(tx) = self.product()? else { break };
                    let out = Self::concrete(&tx.output).ok_or("Unsupported recipe result")?;
                    if first.is_some_and(|s| s != out) {
                        break;
                    }
                    first = Some(out);
                    let mut remaining = [[None; 3]; 3];
                    for (dst, src) in remaining
                        .iter_mut()
                        .flatten()
                        .zip(tx.remaining.iter().flatten())
                    {
                        *dst = src
                            .as_ref()
                            .map(|r| Self::concrete(r).ok_or("Unsupported recipe remainder"))
                            .transpose()?;
                    }
                    // Stage every effect. If a batch cannot fit in full, keep the exact grid.
                    let (mut h, mut b) = (self.hot, self.bag);
                    if transfer(out, h.iter_mut().rev().chain(b.iter_mut().rev())).is_some() {
                        break;
                    }
                    let mut fits = true;
                    for rem in &tx.overflow {
                        let rem = Self::concrete(rem).ok_or("Unsupported recipe remainder")?;
                        if !fit(&mut h, &mut b, rem) {
                            fits = false;
                            break;
                        }
                    }
                    if !fits {
                        break;
                    }
                    // The editor doesn't drop leftovers into the world when closed. Reserve
                    // space for unconsumed ingredients and the held cursor before committing.
                    let (mut close_h, mut close_b) = (h, b);
                    if !remaining
                        .iter()
                        .flatten()
                        .copied()
                        .flatten()
                        .chain(self.carried)
                        .all(|s| fit(&mut close_h, &mut close_b, s))
                    {
                        break;
                    }
                    self.hot = h;
                    self.bag = b;
                    self.ingredients = remaining;
                }
            }
        }
        Ok(())
    }
}
