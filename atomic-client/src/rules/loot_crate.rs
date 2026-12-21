//! One-time, plain-stack container. A sealed crate has no items until its
//! explicit context and packet can be completely verified.

use super::{Check, ContextKind, GridStack, LootContext, RuleSet, require};

const SLOTS: usize = 27;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LootCrate {
    schema: u8,
    table: String,
    seed: u64,
    // None is ungenerated. Some(empty) was generated and must not reroll.
    slots: Option<[Option<GridStack>; SLOTS]>,
}

impl LootCrate {
    pub fn sealed(table: String, seed: u64) -> Self {
        Self {
            schema: 1,
            table,
            seed,
            slots: None,
        }
    }

    pub(crate) fn is_from(&self, table: &str, seed: u64) -> bool {
        self.table == table && self.seed == seed
    }

    pub const fn generated(&self) -> bool {
        self.slots.is_some()
    }

    pub const fn slots(&self) -> Option<&[Option<GridStack>; SLOTS]> {
        self.slots.as_ref()
    }

    pub fn valid(&self, rules: &RuleSet, limit: impl Fn(&str) -> Option<u16>) -> Check<()> {
        require(self.schema == 1, || "unsupported loot crate schema".into())?;
        require(
            rules
                .loot
                .get(&self.table)
                .is_some_and(|p| p.context == ContextKind::Container),
            || "cannot identify the crate's container table".into(),
        )?;
        if let Some(slots) = self.slots.as_ref() {
            for s in slots.iter().flatten() {
                let cap = rules.checked_grid_limit(&s.item, &limit)?;
                require((1..=cap).contains(&s.count), || {
                    "invalid saved crate stack".into()
                })?;
            }
        }
        Ok(())
    }

    pub fn open(
        &mut self,
        rules: &RuleSet,
        context: &LootContext,
        limit: impl Fn(&str) -> Option<u16>,
    ) -> Check<()> {
        require(context.kind == ContextKind::Container, || {
            "wrong context to open a crate".into()
        })?;
        self.valid(rules, &limit)?;
        if self.generated() {
            return Ok(());
        }
        let mut pending: [Option<GridStack>; SLOTS] = std::array::from_fn(|_| None);
        for p in rules.roll(&self.table, context, self.seed)? {
            require(p.potion.is_none() && p.remaining_fraction.is_none(), || {
                "cannot store a component-bearing result in this crate".into()
            })?;
            let cap = rules.checked_grid_limit(&p.item, &limit)?;
            let mut left = p.count;
            for old in pending.iter_mut().flatten().filter(|s| s.item == p.item) {
                let delta = left.min(cap.saturating_sub(old.count));
                old.count += delta;
                left -= delta;
            }
            while left != 0 {
                let dest = pending
                    .iter_mut()
                    .find(|x| x.is_none())
                    .ok_or("crate output does not fit")?;
                let count = left.min(cap);
                *dest = Some(GridStack {
                    item: p.item.clone(),
                    count,
                });
                left -= count;
            }
        }
        self.slots = Some(pending);
        Ok(())
    }

    /// The caller checks capacity on the complete offered stack before letting
    /// the crate mutate. A caller that writes a receiving inventory should
    /// stage that change locally and only commit when this method succeeds.
    pub fn take(
        &mut self,
        slot: usize,
        amount: u16,
        accepted: impl FnOnce(&GridStack) -> bool,
    ) -> Check<Option<GridStack>> {
        require(amount > 0, || "crate transfer must be positive".into())?;
        let slots = self.slots.as_mut().ok_or("crate has not been opened")?;
        let at = slots.get_mut(slot).ok_or("crate slot is out of range")?;
        let Some(stack) = at else {
            return Ok(None);
        };
        let give = GridStack {
            item: stack.item.clone(),
            count: amount.min(stack.count),
        };
        require(accepted(&give), || {
            "receiving inventory is full or cannot store the item".into()
        })?;
        stack.count -= give.count;
        if stack.count == 0 {
            *at = None;
        }
        Ok(Some(give))
    }
}
