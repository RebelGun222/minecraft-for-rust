//! No artwork, styled text or world I/O: preserve the independent, declared
//! fields from one audited banner copy operation.
use super::{BlockName, Check, ContextKind, Fleece, LootContext, key, require};
use std::collections::BTreeSet;

pub(super) const DYES: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerLayer {
    pub pattern: String,
    pub dye: Fleece,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipPolicy {
    pub hide_tooltip: bool,
    pub hidden_components: BTreeSet<String>,
}

/// The `Option` fields in an explicitly observed object mean explicitly
/// absent if `None`; missing the whole object is an unobserved input.
#[derive(Clone, Debug, Default)]
pub struct BannerObservation {
    pub item_name: BlockName,
    pub tooltip: Option<TooltipPolicy>,
    pub patterns: Option<Vec<BannerLayer>>,
    pub rarity: Option<Rarity>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerComponents {
    pub item_name: Option<String>,
    pub tooltip: Option<TooltipPolicy>,
    pub patterns: Option<Vec<BannerLayer>>,
    pub rarity: Option<Rarity>,
}

pub(super) fn observed_literal(name: &BlockName) -> Check<Option<&str>> {
    match name {
        BlockName::Absent => Ok(None),
        BlockName::Unobserved => Err("loot requires an explicitly observed block name".into()),
        BlockName::Rich => Err("rich block name is not supported by this loot storage".into()),
        BlockName::Literal(s) => {
            require(s.len() <= 256 && !s.chars().any(char::is_control), || {
                "unknowable or too large literal block name".into()
            })?;
            Ok(Some(s))
        }
    }
}

fn matches_banner(block: &str, item: &str) -> bool {
    let Some(color) = item
        .strip_prefix("minecraft:")
        .and_then(|id| id.strip_suffix("_banner"))
    else {
        return false;
    };
    if !DYES.contains(&color) {
        return false;
    }
    block == item
        || block
            .strip_prefix("minecraft:")
            .and_then(|k| k.strip_suffix("_wall_banner"))
            == Some(color)
}

pub(super) fn capture(
    ctx: &LootContext,
    item: &str,
) -> Check<(Option<String>, Option<BannerComponents>)> {
    require(
        ctx.kind == ContextKind::Block
            && ctx.block.as_ref().is_some_and(|b| matches_banner(b, item)),
        || "banner copy requires an observed matching block and drop colour".into(),
    )?;
    let source = ctx
        .banner
        .as_ref()
        .ok_or("loot requires observed banner metadata")?;
    let custom = observed_literal(&ctx.block_name)?.map(str::to_owned);
    let item_name = observed_literal(&source.item_name)?.map(str::to_owned);
    require(
        source.tooltip.as_ref().is_none_or(|t| {
            t.hidden_components.len() <= 64
                && t.hidden_components
                    .iter()
                    .all(|id| id.len() <= 128 && key(id))
        }),
        || "invalid banner tooltip component keys".into(),
    )?;
    require(
        source.patterns.as_ref().is_none_or(|layers| {
            layers.len() <= 64
                && layers
                    .iter()
                    .all(|layer| layer.pattern.len() <= 128 && key(&layer.pattern))
        }),
        || "invalid or too many observed banner layers".into(),
    )?;
    let other = (item_name.is_some()
        || source.tooltip.is_some()
        || source.patterns.is_some()
        || source.rarity.is_some())
    .then(|| BannerComponents {
        item_name,
        tooltip: source.tooltip.clone(),
        patterns: source.patterns.clone(),
        rarity: source.rarity,
    });
    Ok((custom, other))
}
