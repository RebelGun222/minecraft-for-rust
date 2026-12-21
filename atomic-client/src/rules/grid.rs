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
    pub(super) fn checked_grid_limit(
        &self,
        id: &str,
        limit: &impl Fn(&str) -> Option<u16>,
    ) -> Check<u16> {
        require(self.items.iter().any(|key| key == id), || {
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
        require(
            (1..=cap).contains(&p.count) && p.potion.is_none() && p.remaining_fraction.is_none(),
            || format!("unavailable stack payload or count for {}", p.item),
        )?;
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
