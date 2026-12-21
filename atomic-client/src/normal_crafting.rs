//! Cursor-driven ordinary Survival inventory: no preselected recipe or amount-only shortcut.
use crate::catalog::{Item, Station, catalog};
use crate::rules::{GridStack, GridTransaction, RuleSet};
use crate::survival::{SLOT_COUNT, STORAGE_COUNT, Stack, Survival};
use std::{cell::Cell, sync::Arc};

type Grid = [[Option<Stack>; 3]; 3];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Slot {
    Hot(usize),
    Bag(usize),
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
    pub ingredients: Grid,
    carried: Option<Stack>,
    preferred: Option<Arc<RuleSet>>,
    preview_cache: Cell<Option<(Grid, Option<Stack>)>>,
}

fn matches_stack(a: Stack, b: Stack) -> bool {
    a.item == b.item && a.wear == b.wear
}
fn capacity(item: Item) -> u8 {
    catalog().item(item).stack_limit
}

fn click_stack(held: &mut Option<Stack>, dest: &mut Option<Stack>, mouse: Mouse) {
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

fn fit(
    hot: &mut [Option<Stack>; SLOT_COUNT],
    bag: &mut [Option<Stack>; STORAGE_COUNT],
    mut stack: Stack,
) -> bool {
    let max = capacity(stack.item);
    for dest in hot.iter_mut().chain(bag.iter_mut()).flatten() {
        if matches_stack(stack, *dest) {
            let n = stack.count.min(max.saturating_sub(dest.count));
            dest.count += n;
            stack.count -= n;
            if stack.count == 0 {
                return true;
            }
        }
    }
    if let Some(slot) = hot.iter_mut().chain(bag.iter_mut()).find(|s| s.is_none()) {
        // The carried grid/inventory stack is already a validated plain stack.
        *slot = Some(stack);
        true
    } else {
        false
    }
}

impl Crafting {
    pub(crate) fn new(state: &Survival, station: Station) -> Self {
        Self {
            station,
            before_hot: state.slots,
            before_bag: state.storage,
            hot: state.slots,
            bag: state.storage,
            ingredients: [[None; 3]; 3],
            carried: None,
            preferred: None,
            preview_cache: Cell::new(None),
        }
    }
    pub(crate) fn with_rules(
        state: &Survival,
        station: Station,
        preferred: Option<Arc<RuleSet>>,
    ) -> Self {
        let mut editor = Self::new(state, station);
        editor.preferred = preferred;
        editor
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
        self.product_from(RuleSet::embedded_normal_survival(), true)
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
                if !tx.overflow.is_empty() {
                    return Err("Unsupported recipe remainder".into());
                }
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
                let mut hot = self.hot;
                let mut bag = self.bag;
                if !remaining
                    .into_iter()
                    .flatten()
                    .flatten()
                    .chain(Some(next))
                    .all(|s| fit(&mut hot, &mut bag, s))
                {
                    return Err("The result and ingredients do not fit in the inventory".into());
                }
                self.ingredients = remaining;
                self.carried = Some(next);
            }
        }
        Ok(())
    }

    pub fn close(&self, state: &mut Survival) -> Result<(), String> {
        if state.slots != self.before_hot || state.storage != self.before_bag {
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
        Ok(())
    }
}
