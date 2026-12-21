//! Small explicit metadata projections; there is no profile lookup, audio,
//! URL fetching, player authentication, or entity placement in these rules.
use super::{Check, ContextKind, LootContext, banner, key, require};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeeStay {
    pub ticks_in_hive: i32,
    pub min_ticks_in_hive: i32,
}

#[derive(Clone, Debug)]
pub enum HiveObservation {
    Absent,
    /// A known ordered set of bee-id-only records with timers. Rich bee
    /// entity fields must not be collapsed to this form by a caller.
    Simple(Vec<BeeStay>),
    Rich,
}

pub(super) fn hive(ctx: &LootContext, item: &str) -> Check<Option<Vec<BeeStay>>> {
    require(
        ctx.kind == ContextKind::Block
            && ctx.block.as_deref() == Some(item)
            && matches!(item, "minecraft:beehive" | "minecraft:bee_nest"),
        || "hive copy requires matching observed beehive/nest".into(),
    )?;
    match ctx
        .hive
        .as_ref()
        .ok_or("loot requires observed hive metadata")?
    {
        HiveObservation::Absent => Ok(None),
        HiveObservation::Rich => Err("unavailable rich hive entity metadata".into()),
        HiveObservation::Simple(bees) => {
            require(
                bees.len() <= 64
                    && bees
                        .iter()
                        .all(|b| b.ticks_in_hive >= 0 && b.min_ticks_in_hive >= 0),
                || "invalid observed hive timers or record count".into(),
            )?;
            Ok(Some(bees.clone()))
        }
    }
}

/// The two supported static identity shapes are inert metadata, never a
/// player account, ownership credential, avatar resolver or URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StaticHeadProfile {
    Anonymous,
    Literal { name: String, id: [u32; 4] },
}

#[derive(Clone, Debug)]
pub enum ObservedHeadProfile {
    Static(StaticHeadProfile),
    DynamicOrRich,
}

#[derive(Clone, Debug, Default)]
pub struct HeadObservation {
    pub profile: Option<ObservedHeadProfile>,
    pub note_sound: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadComponents {
    pub profile: Option<StaticHeadProfile>,
    pub note_sound: Option<String>,
}

pub(super) fn head(
    ctx: &LootContext,
    item: &str,
) -> Check<(Option<String>, Option<HeadComponents>)> {
    require(
        ctx.kind == ContextKind::Block
            && item == "minecraft:player_head"
            && matches!(
                ctx.block.as_deref(),
                Some("minecraft:player_head" | "minecraft:player_wall_head")
            ),
        || "head copy requires matching observed head block and item".into(),
    )?;
    let source = ctx
        .head
        .as_ref()
        .ok_or("loot requires observed head metadata")?;
    let custom = banner::observed_literal(&ctx.block_name)?.map(str::to_owned);
    require(
        source
            .note_sound
            .as_ref()
            .is_none_or(|id| id.len() <= 128 && key(id)),
        || "invalid observed note sound key".into(),
    )?;
    let profile = match &source.profile {
        None => None,
        Some(ObservedHeadProfile::DynamicOrRich) => {
            return Err("dynamic or rich head profile is not available".into());
        }
        Some(ObservedHeadProfile::Static(p)) => {
            if let StaticHeadProfile::Literal { name, .. } = p {
                require(
                    (1..=16).contains(&name.len())
                        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'),
                    || "invalid observed literal head name".into(),
                )?;
            }
            Some(p.clone())
        }
    };
    let other = (profile.is_some() || source.note_sound.is_some()).then(|| HeadComponents {
        profile,
        note_sound: source.note_sound.clone(),
    });
    Ok((custom, other))
}
