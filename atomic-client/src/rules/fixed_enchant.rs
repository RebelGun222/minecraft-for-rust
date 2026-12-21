//! Strict one-item fixed enchantment metadata. This does not select or activate an effect.
use std::collections::BTreeMap;

pub(crate) type Definitions = BTreeMap<String, u8>;
pub(crate) type Levels = BTreeMap<String, u8>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnchantStorage {
    Active,
    Stored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub kind: EnchantStorage,
    pub entries: BTreeMap<String, u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FixedAward {
    pub item: String,
    pub component: Component,
}

fn namespace_key(s: &str) -> bool {
    s.strip_prefix("minecraft:").is_some_and(|k| {
        !k.is_empty()
            && k.len() <= 100
            && k.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'_' | b'.' | b'/' | b'-')
            })
    })
}

pub(super) fn valid_limits(limits: &Definitions) -> bool {
    limits.len() <= 256
        && limits
            .iter()
            .all(|(id, &level)| namespace_key(id) && level > 0)
}
pub(super) fn valid_patch(patch: &Levels, limits: &Definitions) -> bool {
    !patch.is_empty()
        && patch.len() <= 128
        && patch
            .iter()
            .all(|(id, &level)| limits.get(id).is_some_and(|&n| (1..=n).contains(&level)))
}

/// The admitted subset has one item, registered positive integer levels and no rich component.
/// Unmeasured dynamic providers and out-of-range transformations are rejected, without clamping.
pub(crate) fn fixed(
    host: &str,
    count: u16,
    before: Option<&Component>,
    changes: &Levels,
    relative: bool,
    registry: &Definitions,
) -> Result<FixedAward, &'static str> {
    if !namespace_key(host) || count != 1 || changes.is_empty() || changes.len() > 128 {
        return Err("unsupported fixed enchantment host/stack");
    }

    let kind = if matches!(host, "minecraft:book" | "minecraft:enchanted_book") {
        EnchantStorage::Stored
    } else {
        EnchantStorage::Active
    };
    let check = |key: &str, level: u8| {
        namespace_key(key) && registry.get(key).is_some_and(|&n| (1..=n).contains(&level))
    };
    if before.is_some_and(|m| {
        m.kind != kind
            || host == "minecraft:book"
            || m.entries.len() > 128
            || m.entries.iter().any(|(key, &lv)| !check(key, lv))
    }) {
        return Err("unobserved or incompatible preexisting enchantment component");
    }

    let mut entries = before.map(|m| m.entries.clone()).unwrap_or_default();
    for (key, &incoming) in changes {
        if !check(key, incoming) {
            return Err("fixed enchantment outside the observed positive level range");
        }
        let current = entries.get(key).copied().unwrap_or_default();
        let wanted = if relative {
            current
                .checked_add(incoming)
                .ok_or("fixed enchantment overflow")?
        } else {
            incoming
        };
        if !check(key, wanted) {
            return Err("unverified out-of-range enchantment result");
        }
        entries.insert(key.clone(), wanted);
    }
    if entries.len() > 128 {
        return Err("unverified number of fixed enchantments");
    }
    let item = if host == "minecraft:book" {
        "minecraft:enchanted_book"
    } else {
        host
    }
    .to_owned();
    Ok(FixedAward {
        item,
        component: Component { kind, entries },
    })
}
