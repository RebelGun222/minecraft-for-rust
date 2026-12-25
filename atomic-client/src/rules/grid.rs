//! Transactional positional recipes for the plain-stack subset. This dry
//! plan is not a GUI or mutation of the actual player inventory.

use super::{Check, Product, RuleSet, require};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridStack {
    pub item: String,
    pub count: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridTransaction {
    pub remaining: [[Option<GridStack>; 3]; 3],
    pub output: GridStack,
    /// The caller must commit every returned stack, output and slot together
    /// or reject the operation without changing the existing grid.
    pub overflow: Vec<GridStack>,
}

impl RuleSet {
    /// Select from the normalized grid recipe set, not a list of hard-wired buttons.
    pub(crate) fn matching_catalog_grids(
        &self,
        workbench: bool,
        grid: &[[Option<&str>; 3]; 3],
    ) -> Check<Vec<&str>> {
        let occupied = grid.iter().flatten().flatten().count();
        let mut matches = Vec::new();
        if occupied == 0 {
            return Ok(matches);
        }
        let candidates=self.occupancy_index.get_or_init(|| {
            let mut buckets:[Vec<String>;10]=std::array::from_fn(|_|Vec::new());
            for (id,r) in &self.recipes { if r.grid_allowed(true) { buckets[r.parts().len()].push(id.clone()); } }
            buckets
        });
        for id in &candidates[occupied] {
            let rule=&self.recipes[id];
            if rule.grid_allowed(workbench)
                && self.matches(id, workbench, grid)?.is_some()
            {
                matches.push(id.as_str());
            }
        }
        Ok(matches)
    }

    /// Dry transaction discovered from data. Ambiguous source priority is
    /// rejected, even when outputs agree: the recipe identity is observable.
    pub(crate) fn catalog_transaction(
        &self,
        workbench: bool,
        original: &[[Option<GridStack>; 3]; 3],
        limits: impl Fn(&str) -> Option<u16>,
    ) -> Check<Option<(&str, GridTransaction)>> {
        self.catalog_transaction_with_policy(workbench, original, limits, true)
    }

    /// The ordinary game may fall back to its independently proven embedded
    /// recipes when the larger catalogue only declares a recipe's shape.
    pub(crate) fn catalog_transaction_if_proven(
        &self,
        workbench: bool,
        original: &[[Option<GridStack>; 3]; 3],
        limits: impl Fn(&str) -> Option<u16>,
    ) -> Check<Option<(&str, GridTransaction)>> {
        self.catalog_transaction_with_policy(workbench, original, limits, false)
    }

    fn catalog_transaction_with_policy(
        &self,
        workbench: bool,
        original: &[[Option<GridStack>; 3]; 3],
        limits: impl Fn(&str) -> Option<u16>,
        error_if_unverified: bool,
    ) -> Check<Option<(&str, GridTransaction)>> {
        let grid = std::array::from_fn(|y| {
            std::array::from_fn(|x| original[y][x].as_ref().map(|s| s.item.as_str()))
        });
        let matches = self.matching_catalog_grids(workbench, &grid)?;
        let id = match matches.as_slice() {
            [] => return Ok(None),
            [id] => *id,
            _ => return Err("Unresolved competing craft recipes".into()),
        };
        if !error_if_unverified && self.recipes[id].remainders.is_none() {
            return Ok(None);
        }
        let result = self
            .grid_transaction(id, workbench, original, limits)?
            .ok_or("Recipe no longer matches the original slots")?;
        Ok(Some((id, result)))
    }

    pub(super) fn checked_grid_limit(
        &self,
        id: &str,
        limit: &impl Fn(&str) -> Option<u16>,
    ) -> Check<u16> {
        require(if self.target=="26.4" {crate::registry264::registry().item(id).is_some() && id!="minecraft:air"} else {self.items.iter().any(|key| key == id)}, || {
            format!("unknown grid item {id}")
        })?;
        limit(id)
            .filter(|n| (1..=99).contains(n))
            .ok_or_else(|| format!("no exact stack limit for {id}"))
    }

    fn plain_stack(
        &self,
        p: &Product,
        limit: &impl Fn(&str) -> Option<u16>,
    ) -> Check<(GridStack, u16)> {
        let cap = self.checked_grid_limit(&p.item, limit)?;
        require((1..=cap).contains(&p.count) && p.is_plain(), || {
            format!("unavailable stack payload or count for {}", p.item)
        })?;
        Ok((
            GridStack {
                item: p.item.clone(),
                count: p.count,
            },
            cap,
        ))
    }

    /// Check a concrete grid against one recipe. Declaring a shape in the
    /// reference does not imply a known remainder. Unknown residues and
    /// missing stack limits reject the entire dry transaction.
    pub fn grid_transaction(
        &self,
        id: &str,
        workbench: bool,
        original: &[[Option<GridStack>; 3]; 3],
        limits: impl Fn(&str) -> Option<u16>,
    ) -> Check<Option<GridTransaction>> {
        for stack in original.iter().flatten().flatten() {
            let cap = self.checked_grid_limit(&stack.item, &limits)?;
            require((1..=cap).contains(&stack.count), || {
                format!("invalid ingredient count for {}", stack.item)
            })?;
        }
        let ids = std::array::from_fn(|y| {
            std::array::from_fn(|x| original[y][x].as_ref().map(|s| s.item.as_str()))
        });
        let Some(p) = self.matches(id, workbench, &ids)? else {
            return Ok(None);
        };
        let (output, _) = self.plain_stack(p, &limits)?;
        let map = self.recipes[id]
            .remainders
            .as_ref()
            .ok_or("recipe remainders are not available in the reference")?;
        let mut remaining = original.clone();
        let mut overflow = Vec::new();
        for destination in remaining.iter_mut().flatten() {
            let Some(ingredient) = destination else {
                continue;
            };
            let residue = map.get(&ingredient.item);
            ingredient.count -= 1;
            if ingredient.count == 0 {
                *destination = None;
            }
            if let Some(residue) = residue {
                let (mut rem, cap) = self.plain_stack(residue, &limits)?;
                if let Some(s) = destination {
                    if s.item == rem.item {
                        let top = rem.count.min(cap.saturating_sub(s.count));
                        s.count += top;
                        rem.count -= top;
                    }
                    if rem.count != 0 {
                        overflow.push(rem);
                    }
                } else {
                    *destination = Some(rem);
                }
            }
        }
        Ok(Some(GridTransaction {
            remaining,
            output,
            overflow,
        }))
    }
}
