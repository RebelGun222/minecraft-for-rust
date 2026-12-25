//! Typed ordinary-world aliases, not an extension of the 99 Creative choices.
//! Physical facts/tiers are read from the pinned 26.4 tables. The Java block
//! item identity (Silk Touch) is deliberately NOT the ordinary mining result.
use super::{BTreeMap, CubeEntry, Family, MinimumTool, OnceLock};
use crate::{geometry::Aabb, harvest264, registry264, shapes264};
use shapes264::{Channel, Evidence};

fn build(families: &[&str]) -> Result<BTreeMap<String, CubeEntry>, String> {
    let registry = registry264::registry();
    let shapes = shapes264::shapes();
    let mut out = BTreeMap::new();
    for &family in families {
        let tag = format!("minecraft:{family}_ores");
        for prefix in ["", "deepslate_"] {
            if prefix.is_empty() && matches!(family, "coal" | "iron") {
                continue;
            } // two established Material IDs
            let local = format!("{prefix}{family}_ore");
            let java = format!("minecraft:{local}");
            let atomic = format!("atomic:{local}");
            let state = registry
                .state_id(&java, &[])
                .ok_or("stateful or missing natural ore")?;
            let props = shapes.properties(&java).ok_or("missing ore physics")?;
            let item = registry.item(&java).ok_or("missing natural ore item")?;
            if !props.requires_tool
                || props.item != Some(java.as_str())
                || props.position_offset
                || props.friction != 0.6
                || item.stack_size != 64
                || item.max_damage != 0
                || item.crafting_remainder.is_some()
                || registry.default_state(&java) != Some(state)
                || registry.in_block_tag(&tag, &java) != Some(true)
                || registry.in_block_tag("minecraft:mineable/pickaxe", &java) != Some(true)
            {
                return Err(format!("unverified ore identity/components: {java}"));
            }
            for (channel, evidence) in [
                (Channel::Outline, Evidence::TwoStaticTables),
                (Channel::Collision, Evidence::TwoStaticTables),
                (Channel::Occlusion, Evidence::OneStaticTable),
            ] {
                let v = shapes.sample(state, channel).ok_or("missing ore shape")?;
                if v.evidence != evidence || v.boxes != [Aabb::FULL] {
                    return Err(format!("non-cube ore {java}"));
                }
            }
            if !shapes
                .sample(state, Channel::Interaction)
                .ok_or("missing ore interaction")?
                .boxes
                .is_empty()
                || harvest264::dry_plan(&java, None, 0)?.can_harvest
            {
                return Err(format!("unverified ore motion/harvest: {java}"));
            }
            let mut min = None;
            for (pick, tier) in [
                ("wooden", MinimumTool::Wood),
                ("stone", MinimumTool::Stone),
                ("iron", MinimumTool::Iron),
            ] {
                let tool = format!("minecraft:{pick}_pickaxe");
                let rule = harvest264::dry_plan(&java, Some(&tool), 0)?;
                if rule.hardness != props.hardness as f32 {
                    return Err(format!("conflicting hardness: {java}"));
                }
                if rule.can_harvest && min.is_none() {
                    min = Some(tier);
                } else if !rule.can_harvest && min.is_some() {
                    return Err(format!("nonmonotonic tier: {java}"));
                }
            }
            let entry = CubeEntry {
                state264: OnceLock::from(state),
                masonry: None,
                block_key: atomic.clone(),
                java_key: java.clone(),
                item_key: atomic,
                texture: format!("block/{local}.png"),
                family: Family::NaturalOre,
                hardness: props.hardness as f32,
                blast_resistance: props.blast_resistance as f32,
                minimum_tool: min.ok_or("no verified tier through iron")?,
                stack: u16::from(item.stack_size),
                // These entries are opaque unlit receivers in the Atomic renderer; not a simulated Java light engine.
                blocked_light: 15,
                emitted_light: 0,
                break_ticks: serde_json::Value::Null,
            };
            if out.insert(java, entry).is_some() {
                return Err("duplicate natural ore".into());
            }
        }
    }
    Ok(out)
}

pub(crate) fn natural_ore_cubes() -> &'static BTreeMap<String, CubeEntry> {
    static ORES: OnceLock<BTreeMap<String, CubeEntry>> = OnceLock::new();
    ORES.get_or_init(|| {
        build(&["coal", "iron", "gold", "diamond", "emerald"])
            .expect("pinned ordinary-only ore geometry")
    })
}

pub(crate) fn stochastic_ore_cubes() -> &'static BTreeMap<String, CubeEntry> {
    static ORES: OnceLock<BTreeMap<String, CubeEntry>> = OnceLock::new();
    ORES.get_or_init(|| build(&["copper", "lapis"]).expect("pinned stochastic dry ore geometry"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eight_ordinary_ores_do_not_widen_creative_or_alias_legacy_materials() {
        let rows = natural_ore_cubes();
        assert_eq!(rows.len(), 8);
        let creative = super::super::CubeRegistry::embedded();
        assert_eq!(creative.entries().count(), 99);
        for (k, c) in rows {
            assert!(creative.by_atomic(c.atomic_key()).is_none() && creative.by_java(k).is_none());
            assert_eq!(c.java_key(), k);
            assert_eq!(c.family_name(), "natural_ore");
            assert_eq!(c.creative_version(), 12);
            assert_eq!(c.stack_capacity(), 64);
            assert_eq!(
                c.texture(super::super::Face::PositiveY),
                format!("block/{}.png", &k[10..])
            );
        }
        assert_eq!(
            rows["minecraft:deepslate_coal_ore"].minimum_tool(),
            MinimumTool::Wood
        );
        assert_eq!(
            rows["minecraft:deepslate_iron_ore"].minimum_tool(),
            MinimumTool::Stone
        );
        for k in [
            "gold_ore",
            "diamond_ore",
            "emerald_ore",
            "deepslate_gold_ore",
            "deepslate_diamond_ore",
            "deepslate_emerald_ore",
        ] {
            assert_eq!(
                rows[&format!("minecraft:{k}")].minimum_tool(),
                MinimumTool::Iron
            );
        }
        for k in [
            "iron_ore",
            "coal_ore",
            "copper_ore",
            "redstone_ore",
            "nether_gold_ore",
            "ancient_debris",
        ] {
            assert!(!rows.contains_key(&format!("minecraft:{k}")));
        }
    }
}
