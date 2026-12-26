//! Shared block identity and tool advice, built from admitted facts. The
//! packaged game, F5 read-only ray probe and pre-edit witness use one identity.
use crate::{BlockAt, creative_palette::Selection, shapes264, shared_cubes::CubeEntry};
pub(crate) fn target_key(at: BlockAt) -> &'static str {
    match at {
        BlockAt::Native(id,_)=>atomic_voxelgen::block::display_name(id),
        BlockAt::Legacy(material) => material.catalog_id(),
        BlockAt::Shared(cube) => cube.atomic_key(),
    }
}
pub(crate) fn label(cube: &'static CubeEntry, russian: bool) -> String {
    if cube.family_name()=="natural_ore" {
        use crate::shared_cubes::MinimumTool;
        let local=cube.java_key().strip_prefix("minecraft:").unwrap_or(cube.java_key());
        let kind=local.trim_start_matches("deepslate_").trim_end_matches("_ore");
        let name=if russian {
            let mineral=match kind {"coal"=>"Угольная", "iron"=>"Железная", "gold"=>"Золотая", "diamond"=>"Алмазная", "emerald"=>"Изумрудная", "copper"=>"Медная", "lapis"=>"Лазуритовая", _=>kind};
            format!("{mineral} руда{}",if local.starts_with("deepslate_") {" в глубинном сланце"} else {""})
        } else {local.replace('_'," ")};
        let tier=match (russian,cube.minimum_tool()) {
            (true,MinimumTool::Wood)=>"деревянная кирка или лучше",
            (true,MinimumTool::Stone)=>"каменная кирка или лучше",
            (true,MinimumTool::Iron)=>"железная кирка или лучше",
            (false,MinimumTool::Wood)=>"wooden pickaxe or better",
            (false,MinimumTool::Stone)=>"stone pickaxe or better",
            (false,MinimumTool::Iron)=>"iron pickaxe or better",
            (_,MinimumTool::None)=>return name
        };
        return format!("{name} | {tier}");
    }
    let name = Selection::Shared(cube).label(russian);
    let Some(properties) = shapes264::shapes().properties(cube.java_key()) else {
        return name;
    };
    // Ordinary admission proved that each tool-required member of this
    // family drops its item with a wooden pick, and that bare hand fails.
    // Other members drop without any tool. No unimplemented shears promise.
    let hint = match (properties.requires_tool, russian) {
        (true, true) => "нужна кирка",
        (true, false) => "pickaxe required",
        (false, true) => "можно добыть рукой",
        (false, false) => "can harvest by hand",
    };
    format!("{name} | {hint}")
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Material, ordinary_shared264::cube, shared_cubes::CubeRegistry};
    #[test]
    fn every_displayed_shared_key_and_requirement_matches_actual_harvesting() {
        let reg = CubeRegistry::embedded();
        let mut counts = [0usize; 2];
        for e in reg.entries().filter(|v| cube(v.java_key()).is_some()) {
            assert_eq!(target_key(BlockAt::Shared(e)), e.atomic_key());
            let bare = crate::harvest264::dry_plan(e.java_key(), None, 0).unwrap();
            assert_eq!(
                label(e, false).ends_with("can harvest by hand"),
                bare.can_harvest
            );
            assert_eq!(
                label(e, true).ends_with("можно добыть рукой"),
                bare.can_harvest
            );
            assert_eq!(label(e, true).ends_with("нужна кирка"), !bare.can_harvest);
            counts[usize::from(bare.can_harvest)] += 1;
        }
        assert!(counts[0] > 0 && counts[1] > 0);
        assert_eq!(counts.iter().sum::<usize>(), 66);
        assert_eq!(target_key(BlockAt::Legacy(Material::Stone)), "atomic:stone");
        let g = cube("minecraft:granite").unwrap();
        assert_eq!(label(g, true), "Гранит | нужна кирка");
        assert_eq!(label(g, false), "granite | pickaxe required");
    }
}
