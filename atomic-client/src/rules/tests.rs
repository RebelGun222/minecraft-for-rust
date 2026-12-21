use super::*;

fn fixture() -> String {
    serde_json::json!({"schema":1,"target":"26.3","provenance":"synthetic_test",
        "items":["minecraft:stick","minecraft:cobblestone","minecraft:stone_pickaxe","minecraft:cod","minecraft:coal"],
        "item_tags":{"minecraft:stone_tool_materials":["minecraft:cobblestone"]},"enchantment_tags":{},
        "recipes":{"minecraft:stone_pickaxe":{"kind":"shaped","station":"workbench","mirror":true,
            "shape":[[["#minecraft:stone_tool_materials"],null],[null,["minecraft:stick"]]],
            "result":{"item":"minecraft:stone_pickaxe","count":1}}},
        "loot":{"minecraft:gameplay/fishing":{"context":"fishing","pools":[{
            "rolls":{"op":"constant","value":1},"bonus_rolls":{"op":"constant","value":0},"conditions":[],"functions":[],"entries":[
                {"kind":"item","item":"minecraft:cod","weight":85,"quality":0,"conditions":[],"functions":[]},
                {"kind":"item","item":"minecraft:coal","weight":15,"quality":2,"conditions":[{"op":"open_water","required":true}],"functions":[]}
            ]}],"functions":[],"random_sequence":null}}
    }).to_string()
}

#[test]
fn recipe_keeps_position_mirror_station_and_empty_outside_pattern() {
    let r = RuleSet::parse(fixture().as_bytes()).unwrap();
    let mut grid = [[None; 3]; 3];
    grid[1][2] = Some("minecraft:cobblestone");
    grid[2][1] = Some("minecraft:stick");
    assert!(
        r.matches("minecraft:stone_pickaxe", false, &grid)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        r.matches("minecraft:stone_pickaxe", true, &grid)
            .unwrap()
            .unwrap()
            .item,
        "minecraft:stone_pickaxe"
    );
    grid[0][1] = Some("minecraft:stick");
    assert!(
        r.matches("minecraft:stone_pickaxe", true, &grid)
            .unwrap()
            .is_none()
    );
}

#[test]
fn fishing_context_and_weight_win_without_replacing_with_equal_chance() {
    let r = RuleSet::parse(fixture().as_bytes()).unwrap();
    let name = "minecraft:gameplay/fishing";
    assert!(
        r.roll(name, &LootContext::block("minecraft:coal_ore"), 8)
            .is_err()
    );
    let mut ctx = LootContext::empty(ContextKind::Fishing);
    ctx.open_water = Some(false);
    for i in 0..500 {
        assert_eq!(r.roll(name, &ctx, i).unwrap()[0].item, "minecraft:cod");
    }
    ctx.open_water = Some(true);
    let rolled = |ctx: &LootContext| {
        (0..4000)
            .filter(|i| r.roll(name, ctx, *i).unwrap()[0].item == "minecraft:coal")
            .count()
    };
    let count = rolled(&ctx);
    assert!((500..700).contains(&count), "{count}");
    assert_eq!(rolled(&ctx), count);
    ctx.luck = 5.0;
    assert!(rolled(&ctx) > count);
}

#[test]
fn invalid_versions_missing_nested_targets_and_cycles_are_rejected() {
    let raw = fixture();
    assert!(
        RuleSet::parse(raw.replace("26.3", "26.4").as_bytes())
            .unwrap_err()
            .contains("version")
    );
    let mut j: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let tab = "minecraft:gameplay/fishing";
    let q = &mut j["loot"][tab]["pools"][0]["entries"][0];
    *q = serde_json::json!({"kind":"table","table":"minecraft:gameplay/missing","weight":85,"quality":0,"conditions":[],"functions":[]});
    assert!(
        RuleSet::parse(j.to_string().as_bytes())
            .unwrap_err()
            .contains("missing table")
    );
    j["loot"][tab]["pools"][0]["entries"][0]["table"] = serde_json::Value::String(tab.into());
    assert!(
        RuleSet::parse(j.to_string().as_bytes())
            .unwrap_err()
            .contains("cycle")
    );
    let mut j: serde_json::Value = serde_json::from_str(&raw).unwrap();
    j["item_tags"]["minecraft:stone_tool_materials"][0] = "minecraft:missing".into();
    assert!(
        RuleSet::parse(j.to_string().as_bytes())
            .unwrap_err()
            .contains("item")
    );
}

#[test]
fn syntactically_valid_missing_context_has_explicit_error() {
    let r = RuleSet::parse(fixture().as_bytes()).unwrap();
    let ctx = LootContext::empty(ContextKind::Fishing);
    assert!(
        r.roll("minecraft:gameplay/fishing", &ctx, 7)
            .unwrap_err()
            .contains("open water")
    );
}

#[test]
fn explicit_local_packet_regression() {
    let Some(path) = std::env::var_os("ATOMIC_TEST_RULES") else {
        return;
    };
    let p = RuleSet::load_path(std::path::Path::new(&path)).unwrap();
    assert!(p.counts().0 > 1500);
    assert!(p.counts().1 > 1200);
    let mut a = LootContext::block("minecraft:coal_ore");
    assert_eq!(
        p.roll("minecraft:blocks/coal_ore", &a, 0).unwrap()[0].item,
        "minecraft:coal"
    );
    a.enchantments.insert("minecraft:silk_touch".into(), 1);
    assert_eq!(
        p.roll("minecraft:blocks/coal_ore", &a, 0).unwrap()[0].item,
        "minecraft:coal_ore"
    );
    let a = LootContext::block("minecraft:iron_ore");
    assert_eq!(
        p.roll("minecraft:blocks/iron_ore", &a, 0).unwrap()[0].item,
        "minecraft:raw_iron"
    );
}

#[test]
fn residuals_are_explicit_and_never_treated_as_guessed_empty() {
    let mut json: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let id = "minecraft:stone_pickaxe";
    let chosen = [
        "minecraft:stick".to_owned(),
        "minecraft:cobblestone".to_owned(),
    ];
    let missing = RuleSet::parse(json.to_string().as_bytes()).unwrap();
    assert!(
        missing
            .remainders(id, &chosen)
            .unwrap_err()
            .contains("remainder")
    );
    // Synthetic example: consumed sticks leave a second kind of item.
    json["recipes"][id]["remainders"] =
        serde_json::json!({"minecraft:stick":{"item":"minecraft:coal","count":1}});
    let filled = RuleSet::parse(json.to_string().as_bytes()).unwrap();
    assert_eq!(
        filled.remainders(id, &chosen).unwrap(),
        vec![Product::one("minecraft:coal")]
    );
}

#[test]
fn duplicate_object_keys_are_not_last_writer_wins() {
    let raw = fixture().replace(
        "\"kind\":\"shaped\"",
        "\"kind\":\"shaped\",\"kind\":\"shaped\"",
    );
    assert!(RuleSet::parse(raw.as_bytes()).is_err());
    let raw=fixture().replace("\"minecraft:stone_tool_materials\":[\"minecraft:cobblestone\"]","\"minecraft:stone_tool_materials\":[\"minecraft:stick\"],\"minecraft:stone_tool_materials\":[\"minecraft:cobblestone\"]");
    assert!(RuleSet::parse(raw.as_bytes()).is_err());
}

#[test]
fn tiny_public_pack_and_local_reference_are_compatible_on_the_playable_slice() {
    let r = RuleSet::embedded();
    r.check_practice().unwrap();
    assert_eq!(r.counts(), (1, 2));
    if let Some(path) = std::env::var_os("ATOMIC_TEST_RULES") {
        let local = RuleSet::load_path(std::path::Path::new(&path)).unwrap();
        local.check_practice().unwrap();
        let inventory = vec![
            ("minecraft:cobblestone".into(), 2),
            ("minecraft:blackstone".into(), 1),
            ("minecraft:stick".into(), 2),
        ];
        assert_eq!(
            local
                .plan("minecraft:stone_pickaxe", true, &inventory)
                .unwrap(),
            r.plan("minecraft:stone_pickaxe", true, &inventory).unwrap()
        );
        let fish = LootContext::empty(ContextKind::Fishing);
        assert!(local.roll("minecraft:gameplay/fishing", &fish, 0).is_err());
        for seed in 0..50 {
            let out = local
                .roll("minecraft:gameplay/fishing/fish", &fish, seed)
                .unwrap();
            assert_eq!(out.len(), 1);
            assert!(matches!(
                out[0].item.as_str(),
                "minecraft:cod"
                    | "minecraft:salmon"
                    | "minecraft:tropical_fish"
                    | "minecraft:pufferfish"
            ));
        }
        let mut cow = LootContext::empty(ContextKind::Entity);
        cow.actors.insert(
            "this".into(),
            Actor {
                kind: "minecraft:cow".into(),
                flags: BTreeMap::from([("is_on_fire".into(), true)]),
                ..Default::default()
            },
        );
        assert!(
            local
                .roll("minecraft:entities/cow", &cow, 17)
                .unwrap()
                .iter()
                .any(|r| r.item == "minecraft:cooked_beef")
        );
    }
}

#[test]
fn embedded_furnace_and_iron_shapes_match_the_exact_263_offline_reference() {
    let builtin = RuleSet::embedded_processing();
    let cobble = Some("minecraft:cobblestone");
    let ring = [[cobble; 3], [cobble, None, cobble], [cobble; 3]];
    assert_eq!(
        builtin
            .matches("minecraft:furnace", true, &ring)
            .unwrap()
            .unwrap()
            .item,
        "minecraft:furnace"
    );
    assert!(
        builtin
            .matches("minecraft:furnace", false, &ring)
            .unwrap()
            .is_none()
    );
    assert!(
        builtin
            .matches("minecraft:furnace", true, &[[cobble; 3]; 3])
            .unwrap()
            .is_none()
    );

    let iron_id = "minecraft:iron_ingot_from_smelting_raw_iron";
    let p = builtin
        .processing(iron_id, ProcessingStation::Furnace, "minecraft:raw_iron")
        .unwrap()
        .unwrap();
    assert_eq!(
        (p.output.count, p.recipe_ticks, p.experience),
        (1, Some(200), Some(0.7))
    );
    assert_eq!(p.remainder, ProcessingRemainder::None);
    if let Some(path) = std::env::var_os("ATOMIC_TEST_RULES") {
        let local = RuleSet::load_path(std::path::Path::new(&path)).unwrap();
        assert_eq!(
            builtin.matches("minecraft:furnace", true, &ring),
            local.matches("minecraft:furnace", true, &ring)
        );
        let q = local
            .processing(iron_id, ProcessingStation::Furnace, "minecraft:raw_iron")
            .unwrap()
            .unwrap();
        assert_eq!(
            (p.output, p.recipe_ticks, p.experience),
            (q.output, q.recipe_ticks, q.experience)
        );
    }
}

#[test]
fn containers_use_own_context_and_seeded_weighted_nested_choices() {
    let pick = serde_json::json!({"rolls":{"op":"constant","value":1},
    "bonus_rolls":{"op":"constant","value":0},"conditions":[],"functions":[],"entries":[
    {"kind":"table","table":"minecraft:barrels/part","weight":4,"quality":0,"conditions":[],"functions":[]},
    {"kind":"empty","weight":1,"quality":0,"conditions":[],"functions":[]}
    ]});
    let part = serde_json::json!({"rolls":{"op":"constant","value":1},
    "bonus_rolls":{"op":"constant","value":0},"conditions":[],"functions":[],"entries":[
    {"kind":"item","item":"minecraft:coal","weight":1,"quality":0,"conditions":[],
     "functions":[{"op":"set_count","count":{"op":"constant","value":2},"add":false,"conditions":[]}]}
    ]});
    let mut doc = serde_json::json!({"schema":1,"target":"26.3","provenance":"Atomic synthetic container",
        "items":["minecraft:coal"],"item_tags":{},"enchantment_tags":{},"recipes":{},
        "loot":{"minecraft:chests/test":{"context":"container","pools":[pick],"functions":[],"random_sequence":null},
                "minecraft:barrels/part":{"context":"container","pools":[part],"functions":[],"random_sequence":null}}
    });
    let r = RuleSet::parse(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let container = LootContext::empty(ContextKind::Container);
    let id = "minecraft:chests/test";
    assert!(
        r.roll(id, &LootContext::empty(ContextKind::Fishing), 1)
            .is_err()
    );
    assert!(
        r.roll(id, &LootContext::block("minecraft:coal"), 1)
            .is_err()
    );
    let seq = || {
        (0..4096)
            .map(|seed| r.roll(id, &container, seed).unwrap())
            .collect::<Vec<_>>()
    };
    let runs = seq();
    assert_eq!(runs, seq());
    let found = runs.iter().filter(|drops| !drops.is_empty()).count();
    assert!((3080..3460).contains(&found), "{found}");
    assert!(
        runs.iter()
            .flatten()
            .all(|p| p.item == "minecraft:coal" && p.count == 2)
    );
    doc["loot"]["minecraft:barrels/part"]["context"] = serde_json::json!("block");
    assert!(RuleSet::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
}

#[test]
fn explicit_pinned_container_packet_keeps_its_context_and_allowed_output_types() {
    let Some(path) = std::env::var_os("ATOMIC_TEST_CONTAINER_RULES") else {
        return;
    };
    let r = RuleSet::load_path(std::path::Path::new(&path)).unwrap();
    assert_eq!(r.counts(), (0, 32));
    let context = LootContext::empty(ContextKind::Container);
    let id = "minecraft:chests/village/village_armorer";
    let seed_roll = |seed| r.roll(id, &context, seed).unwrap();
    assert_eq!(seed_roll(8), seed_roll(8));
    let allowed = [
        "minecraft:bread",
        "minecraft:emerald",
        "minecraft:iron_helmet",
        "minecraft:iron_ingot",
    ];
    let items = (0..256_u64)
        .flat_map(seed_roll)
        .map(|p| {
            assert!(allowed.contains(&p.item.as_str()) && p.count > 0);
            p.item
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(items.len(), allowed.len());
    assert!(
        r.roll(id, &LootContext::empty(ContextKind::Fishing), 8)
            .is_err()
    );
}
