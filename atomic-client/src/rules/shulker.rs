//! Carry a bounded, known subset of shulker item data without opening a lock,
//! evaluating a random-seed reference, or flattening non-plain inventory.
use super::{Check, ContextKind, GridStack, LootContext, RuleSet, banner, key, require};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShulkerSlot {
    pub slot: u8,
    pub stack: GridStack,
}

#[derive(Clone, Debug)]
pub struct ObservedShulkerSlot {
    pub value: ShulkerSlot,
    /// A caller must supply independently verified limits, not the contents'
    /// quantity as a substitute for proof of capacity.
    pub verified_limit: u16,
}

#[derive(Clone, Debug)]
pub enum ShulkerContents {
    Plain(Vec<ObservedShulkerSlot>),
    Rich,
}

#[derive(Clone, Debug)]
pub enum ShulkerLock {
    Items(Vec<String>),
    Rich,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedLoot {
    pub table: String,
    pub seed: Option<i64>,
}

/// The observation as a whole is `None` when unknown; a present snapshot
/// with fields absent is an explicit observation of absent components.
#[derive(Clone, Debug, Default)]
pub struct ShulkerObservation {
    pub contents: Option<ShulkerContents>,
    pub lock: Option<ShulkerLock>,
    pub unresolved_loot: Option<UnresolvedLoot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShulkerComponents {
    pub slots: Option<Vec<ShulkerSlot>>,
    pub lock_items: Option<Vec<String>>,
    pub unresolved_loot: Option<UnresolvedLoot>,
}

fn known_shulker(id: &str) -> bool {
    id.strip_prefix("minecraft:").is_some_and(|id| {
        id == "shulker_box"
            || id
                .strip_suffix("_shulker_box")
                .is_some_and(|color| banner::DYES.contains(&color))
    })
}

pub(super) fn capture(
    rules: &RuleSet,
    ctx: &LootContext,
    item: &str,
) -> Check<(Option<String>, Option<ShulkerComponents>)> {
    require(
        ctx.kind == ContextKind::Block && ctx.block.as_deref() == Some(item) && known_shulker(item),
        || "shulker copy requires matching observed block and item".into(),
    )?;
    let source = ctx
        .shulker
        .as_ref()
        .ok_or("loot requires observed shulker metadata")?;
    let custom = banner::observed_literal(&ctx.block_name)?.map(str::to_owned);
    let mut lifted = None;
    if let Some(contents) = &source.contents {
        let ShulkerContents::Plain(input) = contents else {
            return Err("non-plain shulker contents are not supported".into());
        };
        let mut occupied = [false; 27];
        let mut limits = BTreeMap::new();
        require(input.len() <= occupied.len(), || {
            "too many shulker slots".into()
        })?;
        for entry in input {
            let index = usize::from(entry.value.slot);
            let item = &entry.value.stack.item;
            let count = entry.value.stack.count;
            require(index < occupied.len() && !occupied[index], || {
                "invalid or duplicate shulker slot".into()
            })?;
            require(!known_shulker(item) && rules.items.contains(item), || {
                "unavailable or nested shulker item".into()
            })?;
            let cap = entry.verified_limit;
            require(
                (1..=99).contains(&cap)
                    && (1..=cap).contains(&count)
                    && limits.insert(item, cap).is_none_or(|old| old == cap),
                || "invalid or conflicting observed shulker stack limit".into(),
            )?;
            occupied[index] = true;
        }
        lifted = Some(input.iter().map(|s| s.value.clone()).collect());
    }
    let mut lock_items = None;
    if let Some(lock) = &source.lock {
        let ShulkerLock::Items(choices) = lock else {
            return Err("rich shulker lock is not supported".into());
        };
        let unique = choices.iter().collect::<BTreeSet<_>>();
        require(
            !choices.is_empty()
                && choices.len() <= 128
                && unique.len() == choices.len()
                && choices.iter().all(|id| {
                    id.strip_prefix('#').map_or_else(
                        || rules.items.contains(id),
                        |tag| rules.item_tags.contains_key(tag),
                    )
                }),
            || "unknown or invalid item keys in shulker lock".into(),
        )?;
        lock_items = Some(choices.clone());
    }
    require(
        source.unresolved_loot.as_ref().is_none_or(|l| {
            l.table.len() <= 256
                && key(&l.table)
                && l.table.split_once(':').is_some_and(|(_, path)| {
                    path.split('/')
                        .all(|segment| !matches!(segment, "" | "." | ".."))
                })
        }),
        || "invalid unresolved shulker loot reference".into(),
    )?;
    let payload = (lifted.is_some() || lock_items.is_some() || source.unresolved_loot.is_some())
        .then(|| ShulkerComponents {
            slots: lifted,
            lock_items,
            unresolved_loot: source.unresolved_loot.clone(),
        });
    Ok((custom, payload))
}
