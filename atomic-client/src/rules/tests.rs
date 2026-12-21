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

#[test]
fn a_full_entity_predicate_package_preserves_the_three_typed_forms() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let base = "minecraft:gameplay/fishing";
    for predicate in [
        serde_json::json!({"op":"vehicle_type","role":"this","types":["#minecraft:test_rideable"]}),
        serde_json::json!({"op":"raid_captain","role":"this","required":true}),
        serde_json::json!({"op":"sheep_state","role":"this","color":"red","sheared":false}),
    ] {
        raw["loot"][base]["context"] = serde_json::json!("entity");
        raw["loot"][base]["pools"][0]["entries"][1]["conditions"][0] = predicate;
        assert!(
            RuleSet::parse(raw.to_string().as_bytes()).is_ok(),
            "invalid typed entity predicate: {raw}"
        );
    }
}

#[test]
fn a_bottle_modifier_is_typed_and_does_not_disappear_into_plain_items() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let key = "minecraft:gameplay/fishing";
    raw["items"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("minecraft:ominous_bottle"));
    raw["loot"][key]["pools"][0]["entries"] = serde_json::json!([{
        "kind":"item", "item":"minecraft:ominous_bottle", "weight": 1, "quality":0,
        "conditions":[], "functions":[{"op":"set_ominous_bottle_amplifier", "conditions":[],
        "amplifier":{"op":"uniform","min":{"op":"constant","value":0},"max":{"op":"constant","value":4}}}]
    }]);
    let r = RuleSet::parse(raw.to_string().as_bytes()).unwrap();
    let ctx = LootContext::empty(ContextKind::Fishing);
    let mut seen = BTreeSet::new();
    for seed in 0..128 {
        let v = r.roll(key, &ctx, seed).unwrap();
        let x = &v[0];
        assert_eq!(x.item, "minecraft:ominous_bottle");
        assert!(!x.is_plain());
        seen.insert(x.ominous_amplifier.unwrap());
    }
    assert_eq!(seen, BTreeSet::from([0, 1, 2, 3, 4]));
    let action = &mut raw["loot"][key]["pools"][0]["entries"][0]["functions"][0];
    action["amplifier"]["max"]["value"] = serde_json::json!(4.5);
    assert!(RuleSet::parse(raw.to_string().as_bytes()).is_err());
    raw["loot"][key]["pools"][0]["entries"][0]["functions"][0]["amplifier"]["max"]["value"] =
        serde_json::json!(4);
    raw["loot"][key]["pools"][0]["entries"][0]["item"] = serde_json::json!("minecraft:coal");
    assert!(
        RuleSet::parse(raw.to_string().as_bytes())
            .unwrap()
            .roll(key, &ctx, 0)
            .is_err()
    );
}

#[test]
fn a_negated_vehicle_predicate_is_not_true_when_the_context_is_unknown() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let old = "minecraft:gameplay/fishing";
    let table = "minecraft:entities/test";
    let mut tab = raw["loot"].as_object_mut().unwrap().remove(old).unwrap();
    tab["context"] = serde_json::json!("entity");
    tab["pools"][0]["entries"] = serde_json::json!([{
        "kind":"item", "item":"minecraft:coal", "weight":1, "quality":0, "functions":[],
        "conditions":[{"op":"inverted", "term":{"op":"vehicle_type", "role":"this", "types":["#minecraft:test_rideable"]}}]
    }]);
    raw["loot"][table] = tab;
    let rules = RuleSet::parse(raw.to_string().as_bytes()).unwrap();
    let mut ctx = LootContext::empty(ContextKind::Entity);
    assert!(
        rules
            .roll(table, &ctx, 0)
            .unwrap_err()
            .contains("actor this")
    );
    ctx.actors.insert("this".into(), Actor::default());
    assert!(
        rules
            .roll(table, &ctx, 0)
            .unwrap_err()
            .contains("known vehicle")
    );
    ctx.actors.get_mut("this").unwrap().vehicle = Vehicle::Riding {
        kind: "minecraft:horse".into(),
        tags: BTreeSet::from(["minecraft:test_rideable".into()]),
    };
    assert!(rules.roll(table, &ctx, 0).unwrap().is_empty());
    ctx.actors.get_mut("this").unwrap().vehicle = Vehicle::OnFoot;
    assert_eq!(
        rules.roll(table, &ctx, 0).unwrap()[0].item,
        "minecraft:coal"
    );
    raw["loot"][table]["pools"][0]["entries"][0]["conditions"][0]["term"]["types"] =
        serde_json::json!(["#typo"]);
    assert!(
        RuleSet::parse(raw.to_string().as_bytes())
            .unwrap_err()
            .contains("vehicle type")
    );
}

#[test]
fn exact_entity_and_containers_depend_on_context_and_keep_ominous_levels() {
    let Some(entity_file) = std::env::var_os("ATOMIC_TEST_ENTITY_EXTENDED") else {
        return;
    };
    let Some(container_file) = std::env::var_os("ATOMIC_TEST_CONTAINER_EXTENDED") else {
        panic!("supply both pinned cohorts");
    };
    let rules = RuleSet::load_path(Path::new(&entity_file)).unwrap();
    let containers = RuleSet::load_path(Path::new(&container_file)).unwrap();
    assert_eq!(
        rules
            .loot
            .values()
            .filter(|t| t.context == ContextKind::Entity)
            .count(),
        103
    );
    assert_eq!(containers.counts(), (0, 34));
    let mut ctx = LootContext::empty(ContextKind::Entity);
    ctx.killed_by_player = Some(true);
    let mut actor = Actor {
        kind: "minecraft:sheep".into(),
        sheep: Some(SheepState {
            color: Fleece::Red,
            sheared: false,
        }),
        flags: BTreeMap::from([("is_on_fire".into(), false), ("is_baby".into(), false)]),
        vehicle: Vehicle::OnFoot,
        ..Default::default()
    };
    ctx.actors.insert("this".into(), actor.clone());
    let sheep_name = "minecraft:entities/sheep";
    let drop = rules.roll(sheep_name, &ctx, 31).unwrap();
    assert!(drop.iter().any(|d| d.item == "minecraft:red_wool"));
    actor.sheep.as_mut().unwrap().sheared = true;
    ctx.actors.insert("this".into(), actor.clone());
    assert!(
        rules
            .roll(sheep_name, &ctx, 31)
            .unwrap()
            .iter()
            .all(|d| !d.item.ends_with("_wool"))
    );
    actor.sheep = None;
    ctx.actors.insert("this".into(), actor.clone());
    assert!(
        rules
            .roll(sheep_name, &ctx, 31)
            .unwrap_err()
            .contains("fleece")
    );
    actor.kind = "minecraft:pillager".into();
    actor.raid_captain = Some(false);
    ctx.actors.insert("this".into(), actor.clone());
    let pillager = "minecraft:entities/pillager";
    assert!(
        rules
            .roll(pillager, &ctx, 9)
            .unwrap()
            .iter()
            .all(|d| d.ominous_amplifier.is_none())
    );
    actor.raid_captain = Some(true);
    ctx.actors.insert("this".into(), actor.clone());
    let bottles = (0..128)
        .flat_map(|seed| rules.roll(pillager, &ctx, seed).unwrap())
        .filter_map(|d| d.ominous_amplifier)
        .collect::<BTreeSet<_>>();
    assert_eq!(bottles, BTreeSet::from([0, 1, 2, 3, 4]));
    for (name, mount) in [
        ("husk", "camel_husk"),
        ("zombie", "zombie_horse"),
        ("zombie", "chicken"),
    ] {
        actor.kind = format!("minecraft:{name}");
        actor.vehicle = Vehicle::Riding {
            kind: format!("minecraft:{mount}"),
            tags: BTreeSet::new(),
        };
        ctx.actors.insert("this".into(), actor.clone());
        let t = format!("minecraft:entities/{name}");
        assert!(rules.roll(&t, &ctx, 27).is_ok());
    }
    let context = LootContext::empty(ContextKind::Container);
    for (name, allowed) in [
        ("reward_common", BTreeSet::from([0, 1])),
        ("reward_ominous_common", BTreeSet::from([2, 3, 4])),
    ] {
        let table = format!("minecraft:chests/trial_chambers/{name}");
        let levels = (0..512)
            .flat_map(|seed| containers.roll(&table, &context, seed).unwrap())
            .filter_map(|d| d.ominous_amplifier)
            .collect::<BTreeSet<_>>();
        assert_eq!(levels, allowed);
    }
}

#[test]
fn a_cross_domain_fish_reference_requires_an_entirely_static_child() {
    let mut v: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let key = "minecraft:gameplay/fishing/fish";
    v["loot"] = serde_json::json!({
        "minecraft:entities/test":{"context":"entity","functions":[],"pools":[{
            "rolls":{"op":"constant","value":1},"bonus_rolls":{"op":"constant","value":0},"conditions":[],"functions":[],
            "entries":[{"kind":"table","table":key,"weight":1,"quality":0,"conditions":[],"functions":[]}]
        }]},
        key:{"context":"fishing","functions":[],"pools":[{
            "rolls":{"op":"constant","value":1},"bonus_rolls":{"op":"constant","value":0},"conditions":[],"functions":[],
            "entries":[{"kind":"item","item":"minecraft:cod","weight":1,"quality":0,"conditions":[],"functions":[]}]
        }]}
    });
    let parent = "minecraft:entities/test";
    let entity_ctx = LootContext::empty(ContextKind::Entity);
    let checked = RuleSet::parse(v.to_string().as_bytes()).unwrap();
    assert_eq!(
        checked.roll(parent, &entity_ctx, 0).unwrap()[0].item,
        "minecraft:cod"
    );
    assert!(
        checked
            .roll(key, &entity_ctx, 0)
            .unwrap_err()
            .contains("wrong loot context")
    );
    v["loot"][key]["pools"][0]["entries"][0]["conditions"] =
        serde_json::json!([{"op":"open_water","required":true}]);
    assert!(
        RuleSet::parse(v.to_string().as_bytes())
            .unwrap_err()
            .contains("context conflict")
    );
}

#[test]
fn actual_26_3_entity_models_cover_damage_frogs_sizes_and_shared_fish() {
    let Some(file) = std::env::var_os("ATOMIC_TEST_ENTITY_FINAL") else {
        return;
    };
    let rules = RuleSet::load_path(Path::new(&file)).unwrap();
    assert_eq!(
        rules
            .loot
            .values()
            .filter(|t| t.context == ContextKind::Entity)
            .count(),
        109
    );
    let mut ctx = LootContext::empty(ContextKind::Entity);
    ctx.killed_by_player = Some(true);
    let mut victim = Actor {
        kind: "minecraft:turtle".into(),
        flags: BTreeMap::from([("is_on_fire".into(), false)]),
        ..Default::default()
    };
    ctx.actors.insert("this".into(), victim.clone());
    let turtle = "minecraft:entities/turtle";
    let ghast = "minecraft:entities/ghast";
    let magma = "minecraft:entities/magma_cube";
    let slime = "minecraft:entities/slime";
    let has = |id: &str, item: &str, c: &LootContext| {
        rules
            .roll(id, c, 123)
            .unwrap()
            .iter()
            .any(|d| d.item == item)
    };
    assert!(
        rules
            .roll(turtle, &ctx, 123)
            .unwrap_err()
            .contains("explicit damage")
    );
    ctx.damage = Some(DamageState {
        tags: Some(BTreeSet::new()),
        direct: DamageActor::Absent,
        source: DamageActor::Absent,
    });
    assert!(!has(turtle, "minecraft:bowl", &ctx));
    ctx.damage.as_mut().unwrap().tags = Some(BTreeSet::from(["minecraft:is_lightning".into()]));
    assert!(has(turtle, "minecraft:bowl", &ctx));
    victim.kind = "minecraft:ghast".into();
    ctx.actors.insert("this".into(), victim.clone());
    let fireball = Actor {
        kind: "minecraft:fireball".into(),
        ..Default::default()
    };
    let d = ctx.damage.as_mut().unwrap();
    d.source = DamageActor::Present(fireball.clone());
    d.tags = Some(BTreeSet::from(["minecraft:is_projectile".into()]));
    assert!(!has(ghast, "minecraft:music_disc_tears", &ctx));
    ctx.damage.as_mut().unwrap().direct = DamageActor::Present(fireball);
    assert!(has(ghast, "minecraft:music_disc_tears", &ctx));
    ctx.damage.as_mut().unwrap().tags = Some(BTreeSet::new());
    assert!(!has(ghast, "minecraft:music_disc_tears", &ctx));
    victim.kind = "minecraft:magma_cube".into();
    victim.cube_size = Some(1);
    ctx.actors.insert("this".into(), victim.clone());
    for (frog, light) in [
        (FrogVariant::Warm, "minecraft:pearlescent_froglight"),
        (FrogVariant::Cold, "minecraft:verdant_froglight"),
        (FrogVariant::Temperate, "minecraft:ochre_froglight"),
    ] {
        ctx.damage.as_mut().unwrap().source = DamageActor::Present(Actor {
            kind: "minecraft:frog".into(),
            frog: Some(frog),
            ..Default::default()
        });
        let outputs = rules.roll(magma, &ctx, 123).unwrap();
        assert_eq!(
            outputs.iter().map(|d| d.item.as_str()).collect::<Vec<_>>(),
            [light]
        );
    }
    ctx.damage.as_mut().unwrap().source = DamageActor::Present(Actor {
        kind: "minecraft:frog".into(),
        ..Default::default()
    });
    assert!(
        rules
            .roll(magma, &ctx, 123)
            .unwrap_err()
            .contains("frog variant")
    );
    victim.kind = "minecraft:slime".into();
    victim.cube_size = Some(2);
    ctx.actors.insert("this".into(), victim.clone());
    assert!(rules.roll(slime, &ctx, 123).unwrap().is_empty());
    victim.cube_size = None;
    ctx.actors.insert("this".into(), victim.clone());
    assert!(
        rules
            .roll(slime, &ctx, 123)
            .unwrap_err()
            .contains("cube size")
    );
    for guardian in ["guardian", "elder_guardian"] {
        victim.kind = format!("minecraft:{guardian}");
        ctx.actors.insert("this".into(), victim.clone());
        // Cod is also in a parent pool. Witness a non-cod fish to prove the
        // checked cross-context table did actually run under an entity context.
        let t = format!("minecraft:entities/{guardian}");
        assert!(
            (0..1024)
                .flat_map(|seed| rules.roll(&t, &ctx, seed).unwrap())
                .any(|d| matches!(
                    d.item.as_str(),
                    "minecraft:salmon" | "minecraft:pufferfish" | "minecraft:tropical_fish"
                ))
        );
    }
}

#[test]
fn a_name_copy_remains_typed_rather_than_creating_an_unmarked_plain_stack() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let old = "minecraft:gameplay/fishing";
    let key = "minecraft:blocks/test";
    let mut tab = raw["loot"].as_object_mut().unwrap().remove(old).unwrap();
    tab["context"] = serde_json::json!("block");
    tab["pools"][0]["entries"] = serde_json::json!([{
        "kind":"item","item":"minecraft:coal","weight":1,"quality":0,"conditions":[],
        "functions":[{"op":"copy_block_name","conditions":[]}]
    }]);
    raw["loot"][key] = tab;
    let r = RuleSet::parse(raw.to_string().as_bytes()).unwrap();
    let mut ctx = LootContext::block("minecraft:test");
    assert!(
        r.roll(key, &ctx, 0)
            .unwrap_err()
            .contains("observed block name")
    );
    ctx.block_name = BlockName::Absent;
    assert!(r.roll(key, &ctx, 0).unwrap()[0].is_plain());
    ctx.block_name = BlockName::Literal("Учебная печь".into());
    let product = &r.roll(key, &ctx, 0).unwrap()[0];
    assert_eq!(product.custom_name.as_deref(), Some("Учебная печь"));
    assert!(!product.is_plain());
    ctx.block_name = BlockName::Literal("я".repeat(129));
    assert!(r.roll(key, &ctx, 0).is_err());
    ctx.block_name = BlockName::Rich;
    assert!(
        r.roll(key, &ctx, 0)
            .unwrap_err()
            .contains("rich block name")
    );
}

#[test]
fn a_specific_statue_pose_copy_requires_observation_but_not_unrelated_fields() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let old = "minecraft:gameplay/fishing";
    let id = "minecraft:waxed_weathered_copper_golem_statue";
    let key = "minecraft:blocks/waxed_weathered_copper_golem_statue";
    raw["items"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!(id));
    let mut tab = raw["loot"].as_object_mut().unwrap().remove(old).unwrap();
    tab["context"] = serde_json::json!("block");
    tab["pools"][0]["entries"] = serde_json::json!([{
        "kind":"item","item":id,"weight":1,"quality":0,"conditions":[],
        "functions":[{"op":"copy_statue_pose","block":id,"conditions":[]}]
    }]);
    raw["loot"][key] = tab;
    let r = RuleSet::parse(raw.to_string().as_bytes()).unwrap();
    let mut c = LootContext::block(id);
    assert!(
        r.roll(key, &c, 0)
            .unwrap_err()
            .contains("observed statue pose")
    );
    c.state.insert("copper_golem_pose".into(), "flying".into());
    assert!(
        r.roll(key, &c, 0)
            .unwrap_err()
            .contains("unknown statue pose")
    );
    c.state.insert("copper_golem_pose".into(), "star".into());
    c.state.insert("facing".into(), "north".into());
    let product = &r.roll(key, &c, 0).unwrap()[0];
    assert_eq!(product.copper_pose, Some(StatuePose::Star));
    assert!(!product.is_plain());
    c.block = Some("minecraft:furnace".into());
    assert!(r.roll(key, &c, 0).unwrap()[0].is_plain());
}

#[test]
fn exact_block_metadata_package_preserves_a_literal_or_the_single_verified_pose() {
    let Some(file) = std::env::var_os("ATOMIC_TEST_BLOCK_METADATA") else {
        return;
    };
    let r = RuleSet::load_path(Path::new(&file)).unwrap();
    assert_eq!(
        r.loot
            .values()
            .filter(|t| t.context == ContextKind::Block)
            .count(),
        1160
    );
    for id in ["furnace", "barrel", "chest", "waxed_exposed_copper_chest"] {
        let block = format!("minecraft:{id}");
        let key = format!("minecraft:blocks/{id}");
        let mut c = LootContext::block(&block);
        assert!(
            r.roll(&key, &c, 0)
                .unwrap_err()
                .contains("observed block name")
        );
        c.block_name = BlockName::Absent;
        let default = r.roll(&key, &c, 0).unwrap();
        assert_eq!(default.len(), 1);
        assert!(default[0].is_plain());
        c.block_name = BlockName::Literal("Пример №7".into());
        let names = r.roll(&key, &c, 0).unwrap();
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].item, default[0].item);
        assert_eq!(names[0].custom_name.as_deref(), Some("Пример №7"));
    }
    for wax in ["", "waxed_"] {
        for oxidation in ["", "exposed_", "weathered_", "oxidized_"] {
            let id = format!("{wax}{oxidation}copper_golem_statue");
            let block = format!("minecraft:{id}");
            let key = format!("minecraft:blocks/{id}");
            let mut c = LootContext::block(&block);
            c.block_name = BlockName::Absent;
            assert!(
                r.roll(&key, &c, 0)
                    .unwrap_err()
                    .contains("observed statue pose")
            );
            for (s, v) in [
                ("standing", StatuePose::Standing),
                ("sitting", StatuePose::Sitting),
                ("running", StatuePose::Running),
                ("star", StatuePose::Star),
            ] {
                c.state.insert("copper_golem_pose".into(), s.into());
                c.state.insert("waterlogged".into(), "true".into());
                let a = r.roll(&key, &c, 0).unwrap();
                assert_eq!(a.len(), 1);
                assert_eq!(a[0].item, block);
                assert_eq!(a[0].copper_pose, Some(v));
                c.state.insert("waterlogged".into(), "false".into());
                assert_eq!(a, r.roll(&key, &c, 0).unwrap());
            }
        }
    }
}

#[test]
fn a_dynamic_sherd_entry_without_observed_components_is_not_an_empty_drop() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let key = "minecraft:blocks/decorated_pot";
    let mut tab = raw["loot"]
        .as_object_mut()
        .unwrap()
        .remove("minecraft:gameplay/fishing")
        .unwrap();
    tab["context"] = serde_json::json!("block");
    tab["pools"][0]["entries"] = serde_json::json!([{"kind":"sherds","weight":1,"quality":0,"conditions":[],"functions":[]}]);
    raw["loot"][key] = tab;
    let r = RuleSet::parse(raw.to_string().as_bytes()).unwrap();
    let c = LootContext::block("minecraft:decorated_pot");
    assert!(
        r.roll(key, &c, 0)
            .unwrap_err()
            .contains("observed pot parts")
    );
}

#[test]
fn exact_block_contexts_keep_actor_presence_plant_halves_and_all_pot_parts() {
    let Some(file) = std::env::var_os("ATOMIC_TEST_BLOCK_CONTEXT") else {
        return;
    };
    let r = RuleSet::load_path(Path::new(&file)).unwrap();
    assert_eq!(
        r.loot
            .values()
            .filter(|x| x.context == ContextKind::Block)
            .count(),
        1165
    );
    for (n, item) in [
        ("snow", "minecraft:snowball"),
        ("chorus_flower", "minecraft:chorus_flower"),
    ] {
        let block = format!("minecraft:{n}");
        let key = format!("minecraft:blocks/{n}");
        let mut c = LootContext::block(&block);
        c.state.insert("layers".into(), "3".into());
        assert!(r.roll(&key, &c, 0).unwrap_err().contains("observed actor"));
        c.absent_actors.insert("this".into());
        assert!(r.roll(&key, &c, 0).unwrap().is_empty());
        c.actors.insert("this".into(), Actor::default());
        assert!(r.roll(&key, &c, 0).unwrap_err().contains("conflicting"));
        c.absent_actors.clear();
        let result = r.roll(&key, &c, 0).unwrap();
        assert!(!result.is_empty() && result.iter().all(|d| d.item == item));
        if n == "snow" {
            c.enchantments.insert("minecraft:silk_touch".into(), 1);
            let silk = r.roll(&key, &c, 0).unwrap();
            assert!(!silk.is_empty() && silk.iter().all(|d| d.item == "minecraft:snow"));
        }
    }
    for (n, item) in [
        ("tall_grass", "minecraft:short_grass"),
        ("large_fern", "minecraft:fern"),
    ] {
        let block = format!("minecraft:{n}");
        let key = format!("minecraft:blocks/{n}");
        for (root, dy, other) in [
            ("lower", 1, PlantHalf::Upper),
            ("upper", -1, PlantHalf::Lower),
        ] {
            let mut c = LootContext::block(&block);
            c.state.insert("half".into(), root.into());
            c.tool = Some("minecraft:shears".into());
            assert!(
                r.roll(&key, &c, 0)
                    .unwrap_err()
                    .contains("vertical neighbour")
            );
            c.neighbors_y.insert(dy, Neighbor::Air);
            assert!(r.roll(&key, &c, 0).unwrap().is_empty());
            c.neighbors_y.insert(
                dy,
                Neighbor::Block {
                    kind: block.clone(),
                    half: None,
                },
            );
            assert!(r.roll(&key, &c, 0).unwrap_err().contains("plant half"));
            c.neighbors_y.insert(
                dy,
                Neighbor::Block {
                    kind: block.clone(),
                    half: Some(other),
                },
            );
            assert_eq!(r.roll(&key, &c, 0).unwrap()[0].item, item);
        }
    }
    let key = "minecraft:blocks/decorated_pot";
    let mut c = LootContext::block("minecraft:decorated_pot");
    c.state.insert("cracked".into(), "true".into());
    assert!(
        r.roll(key, &c, 0)
            .unwrap_err()
            .contains("observed pot parts")
    );
    let parts = [
        "minecraft:brick",
        "minecraft:angler_pottery_sherd",
        "minecraft:archer_pottery_sherd",
        "minecraft:brick",
    ]
    .map(str::to_owned);
    c.pot_parts = Some(parts.clone());
    let pieces = r.roll(key, &c, 0).unwrap();
    assert_eq!(
        pieces.iter().map(|d| d.item.as_str()).collect::<Vec<_>>(),
        parts.iter().map(String::as_str).collect::<Vec<_>>()
    );
    c.state.insert("cracked".into(), "false".into());
    let intact = r.roll(key, &c, 0).unwrap();
    assert_eq!(intact.len(), 1);
    assert_eq!(intact[0].item, "minecraft:decorated_pot");
    assert_eq!(intact[0].pot_decorations, Some(parts));
    assert!(!intact[0].is_plain());
    c.pot_parts.as_mut().unwrap()[0] = "minecraft:coal".into();
    assert!(r.roll(key, &c, 0).unwrap_err().contains("unrecognised"));
}

#[test]
fn a_banner_copy_requires_an_explicit_observed_payload() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let old = "minecraft:gameplay/fishing";
    let key = "minecraft:blocks/red_banner";
    let id = "minecraft:red_banner";
    raw["items"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!(id));
    let mut tab = raw["loot"].as_object_mut().unwrap().remove(old).unwrap();
    tab["context"] = serde_json::json!("block");
    tab["pools"][0]["entries"] = serde_json::json!([{
        "kind":"item","item":id,"weight":1,"quality":0,"conditions":[],
        "functions":[{"op":"copy_banner","conditions":[]}]
    }]);
    raw["loot"][key] = tab;
    let rule = RuleSet::parse(raw.to_string().as_bytes()).unwrap();
    let c = LootContext::block(id);
    assert!(
        rule.roll(key, &c, 0)
            .unwrap_err()
            .contains("observed banner metadata")
    );
}

#[test]
fn exact_sixteen_banner_tables_keep_order_visibility_and_observed_names() {
    let Some(file) = std::env::var_os("ATOMIC_TEST_BANNER_LOOT") else {
        return;
    };
    let r = RuleSet::load_path(Path::new(&file)).unwrap();
    assert_eq!(
        r.loot
            .values()
            .filter(|x| x.context == ContextKind::Block)
            .count(),
        1181
    );
    let layers = vec![
        BannerLayer {
            pattern: "minecraft:border".into(),
            dye: Fleece::Red,
        },
        BannerLayer {
            pattern: "minecraft:flower".into(),
            dye: Fleece::White,
        },
    ];
    let tooltip = TooltipPolicy {
        hide_tooltip: false,
        hidden_components: BTreeSet::from(["minecraft:banner_patterns".into()]),
    };
    let colors = [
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
    for color in colors {
        let block = format!("minecraft:{color}_banner");
        let key = format!("minecraft:blocks/{color}_banner");
        let mut c = LootContext::block(&block);
        assert!(
            r.roll(&key, &c, 0)
                .unwrap_err()
                .contains("observed banner metadata")
        );
        c.block_name = BlockName::Absent;
        c.banner = Some(BannerObservation {
            item_name: BlockName::Absent,
            ..Default::default()
        });
        let plain = r.roll(&key, &c, 0).unwrap();
        assert!(!plain.is_empty() && plain[0].is_plain());
        c.block_name = BlockName::Literal("Проверка 26.3".into());
        c.banner = Some(BannerObservation {
            item_name: BlockName::Literal("Синтетическое знамя".into()),
            tooltip: Some(tooltip.clone()),
            patterns: Some(layers.clone()),
            rarity: Some(Rarity::Rare),
        });
        let full = r.roll(&key, &c, 0).unwrap();
        assert_eq!(full.len(), 1);
        assert_eq!(full[0].item, block);
        assert_eq!(full[0].custom_name.as_deref(), Some("Проверка 26.3"));
        assert_eq!(
            full[0].banner.as_ref(),
            Some(&BannerComponents {
                item_name: Some("Синтетическое знамя".into()),
                tooltip: Some(tooltip.clone()),
                patterns: Some(layers.clone()),
                rarity: Some(Rarity::Rare),
            })
        );
        assert!(!full[0].is_plain());
        c.banner.as_mut().unwrap().item_name = BlockName::Rich;
        assert!(r.roll(&key, &c, 0).unwrap_err().contains("rich block name"));
    }
}

#[test]
fn a_shulker_copy_never_guesses_an_empty_unobserved_container() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let old = "minecraft:gameplay/fishing";
    let key = "minecraft:blocks/shulker_box";
    let id = "minecraft:shulker_box";
    raw["items"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!(id));
    let mut tab = raw["loot"].as_object_mut().unwrap().remove(old).unwrap();
    tab["context"] = serde_json::json!("block");
    tab["pools"][0]["entries"] = serde_json::json!([{
        "kind":"item","item":id,"weight":1,"quality":0,"conditions":[],
        "functions":[{"op":"copy_shulker","conditions":[]}]
    }]);
    raw["loot"][key] = tab;
    let rule = RuleSet::parse(raw.to_string().as_bytes()).unwrap();
    let c = LootContext::block(id);
    assert!(
        rule.roll(key, &c, 0)
            .unwrap_err()
            .contains("observed shulker metadata")
    );
}

#[test]
fn exact_shulker_tables_preserve_observed_slots_locks_and_unresolved_seed() {
    let Some(file) = std::env::var_os("ATOMIC_TEST_SHULKER_LOOT") else {
        return;
    };
    let r = RuleSet::load_path(Path::new(&file)).unwrap();
    assert_eq!(
        r.loot
            .values()
            .filter(|x| x.context == ContextKind::Block)
            .count(),
        1198
    );
    let vals = [
        ObservedShulkerSlot {
            value: ShulkerSlot {
                slot: 26,
                stack: GridStack {
                    item: "minecraft:wooden_pickaxe".into(),
                    count: 1,
                },
            },
            verified_limit: 1,
        },
        ObservedShulkerSlot {
            value: ShulkerSlot {
                slot: 0,
                stack: GridStack {
                    item: "minecraft:coal".into(),
                    count: 64,
                },
            },
            verified_limit: 64,
        },
    ];
    let pointers = UnresolvedLoot {
        table: "minecraft:chests/village/village_armorer".into(),
        seed: Some(-7),
    };
    let colors = [
        "",
        "white_",
        "orange_",
        "magenta_",
        "light_blue_",
        "yellow_",
        "lime_",
        "pink_",
        "gray_",
        "light_gray_",
        "cyan_",
        "purple_",
        "blue_",
        "brown_",
        "green_",
        "red_",
        "black_",
    ];
    for color in colors {
        let block = format!("minecraft:{color}shulker_box");
        let key = format!("minecraft:blocks/{color}shulker_box");
        let mut c = LootContext::block(&block);
        assert!(
            r.roll(&key, &c, 0)
                .unwrap_err()
                .contains("observed shulker metadata")
        );
        c.block_name = BlockName::Absent;
        c.shulker = Some(ShulkerObservation::default());
        let plain = r.roll(&key, &c, 0).unwrap();
        assert_eq!(plain.len(), 1);
        assert!(plain[0].is_plain());
        c.block_name = BlockName::Literal("Пример шалкера".into());
        c.shulker = Some(ShulkerObservation {
            contents: Some(ShulkerContents::Plain(vals.to_vec())),
            lock: Some(ShulkerLock::Items(vec!["minecraft:stick".into()])),
            unresolved_loot: Some(pointers.clone()),
        });
        let packed = r.roll(&key, &c, 0).unwrap();
        assert_eq!(packed.len(), 1);
        assert_eq!(packed[0].item, block);
        assert_eq!(packed[0].custom_name.as_deref(), Some("Пример шалкера"));
        assert_eq!(
            packed[0].shulker.as_ref(),
            Some(&ShulkerComponents {
                slots: Some(vals.iter().map(|s| s.value.clone()).collect()),
                lock_items: Some(vec!["minecraft:stick".into()]),
                unresolved_loot: Some(pointers.clone()),
            })
        );
        assert!(!packed[0].is_plain());
        c.shulker.as_mut().unwrap().lock = Some(ShulkerLock::Rich);
        assert!(
            r.roll(&key, &c, 0)
                .unwrap_err()
                .contains("rich shulker lock")
        );
    }
    let key = "minecraft:blocks/shulker_box";
    let mut c = LootContext::block("minecraft:shulker_box");
    c.block_name = BlockName::Absent;
    c.shulker = Some(ShulkerObservation {
        contents: Some(ShulkerContents::Plain(vec![
            vals[0].clone(),
            vals[0].clone(),
        ])),
        ..Default::default()
    });
    assert!(
        r.roll(key, &c, 0)
            .unwrap_err()
            .contains("duplicate shulker slot")
    );
    let mut invalid = vals[0].clone();
    invalid.value.stack.count = 2;
    c.shulker.as_mut().unwrap().contents = Some(ShulkerContents::Plain(vec![invalid]));
    assert!(r.roll(key, &c, 0).unwrap_err().contains("stack limit"));
    c.shulker.as_mut().unwrap().contents = Some(ShulkerContents::Rich);
    assert!(r.roll(key, &c, 0).unwrap_err().contains("non-plain"));
}

#[test]
fn a_hive_copy_never_guesses_an_empty_unobserved_population() {
    let mut raw: serde_json::Value = serde_json::from_str(&fixture()).unwrap();
    let old = "minecraft:gameplay/fishing";
    let key = "minecraft:blocks/beehive";
    let id = "minecraft:beehive";
    raw["items"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!(id));
    let mut tab = raw["loot"].as_object_mut().unwrap().remove(old).unwrap();
    tab["context"] = serde_json::json!("block");
    tab["pools"][0]["entries"] = serde_json::json!([{
        "kind":"item","item":id,"weight":1,"quality":0,"conditions":[],
        "functions":[{"op":"copy_hive","conditions":[]}]
    }]);
    raw["loot"][key] = tab;
    let rule = RuleSet::parse(raw.to_string().as_bytes()).unwrap();
    assert!(
        rule.roll(key, &LootContext::block(id), 0)
            .unwrap_err()
            .contains("observed hive metadata")
    );
}

#[test]
fn exact_final_block_tables_carry_known_hive_and_inert_head_fields() {
    let Some(file) = std::env::var_os("ATOMIC_TEST_FINAL_BLOCKS") else {
        return;
    };
    let r = RuleSet::load_path(Path::new(&file)).unwrap();
    assert_eq!(
        r.loot
            .values()
            .filter(|x| x.context == ContextKind::Block)
            .count(),
        1201
    );
    let bees = vec![
        BeeStay {
            ticks_in_hive: 17,
            min_ticks_in_hive: 450,
        },
        BeeStay {
            ticks_in_hive: 1,
            min_ticks_in_hive: 150,
        },
    ];
    for box_name in ["beehive", "bee_nest"] {
        let block = format!("minecraft:{box_name}");
        let key = format!("minecraft:blocks/{box_name}");
        let mut c = LootContext::block(&block);
        assert!(
            r.roll(&key, &c, 0)
                .unwrap()
                .iter()
                .all(|d| d.hive.is_none() && d.honey_level.is_none())
        );
        c.enchantments.insert("minecraft:silk_touch".into(), 1);
        assert!(
            r.roll(&key, &c, 0)
                .unwrap_err()
                .contains("observed hive metadata")
        );
        c.hive = Some(HiveObservation::Simple(bees.clone()));
        assert!(
            r.roll(&key, &c, 0)
                .unwrap_err()
                .contains("observed honey level")
        );
        for level in 0..=5 {
            c.state.insert("honey_level".into(), level.to_string());
            let a = r.roll(&key, &c, 0).unwrap();
            assert_eq!(a.len(), 1);
            assert_eq!(a[0].item, block);
            assert_eq!(a[0].hive, Some(bees.clone()));
            assert_eq!(a[0].honey_level, Some(level));
            assert!(!a[0].is_plain());
        }
        c.state.insert("honey_level".into(), "6".into());
        assert!(
            r.roll(&key, &c, 0)
                .unwrap_err()
                .contains("invalid observed honey level")
        );
        c.hive = Some(HiveObservation::Rich);
        assert!(r.roll(&key, &c, 0).unwrap_err().contains("rich hive"));
    }
    let key = "minecraft:blocks/player_head";
    let mut c = LootContext::block("minecraft:player_head");
    c.block_name = BlockName::Absent;
    assert!(
        r.roll(key, &c, 0)
            .unwrap_err()
            .contains("observed head metadata")
    );
    c.head = Some(HeadObservation::default());
    assert!(r.roll(key, &c, 0).unwrap()[0].is_plain());
    let placeholder = StaticHeadProfile::Literal {
        name: "AtomicFixture".into(),
        id: [0, 1, 2, 3],
    };
    c.head = Some(HeadObservation {
        profile: Some(ObservedHeadProfile::Static(placeholder.clone())),
        note_sound: Some("minecraft:entity.cat.ambient".into()),
    });
    c.block_name = BlockName::Literal("Пример головы".into());
    let a = r.roll(key, &c, 0).unwrap();
    assert_eq!(a[0].custom_name.as_deref(), Some("Пример головы"));
    assert_eq!(
        a[0].head,
        Some(HeadComponents {
            profile: Some(placeholder),
            note_sound: Some("minecraft:entity.cat.ambient".into())
        })
    );
    assert!(!a[0].is_plain());
    c.head.as_mut().unwrap().profile = Some(ObservedHeadProfile::DynamicOrRich);
    assert!(r.roll(key, &c, 0).unwrap_err().contains("dynamic or rich"));
}

#[test]
fn a_structural_reference_cannot_be_loaded_as_executable_loot() {
    let pure = serde_json::json!({"schema":"atomic_loot_reference_v1","purpose":"offline_reference_not_a_runtime_rule_packet",
                                 "runtime_loadable":false,"domains":{}});
    assert!(RuleSet::parse(pure.to_string().as_bytes()).is_err());
    if let Some(path) = std::env::var_os("ATOMIC_TEST_STRUCTURAL_LOOT") {
        let b = std::fs::read(path).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&b).unwrap();
        assert_eq!(value["domains"]["containers"]["parsed"], 63);
        assert_eq!(value["domains"]["containers"]["runtime_definitions"], 34);
        assert_eq!(value["domains"]["fishing"]["parsed"], 4);
        assert_eq!(value["domains"]["fishing"]["runtime_definitions"], 2);
        assert!(RuleSet::parse(&b).is_err());
    }
}

#[test]
fn enchantment_candidate_reference_cannot_run_as_loot() {
    let candidate = serde_json::json!({"schema":"atomic_enchantment_candidates_v1","version":"26.3",
        "runtime_loadable":false,"rows":[],"coverage":{"operations":0}});
    assert!(RuleSet::parse(candidate.to_string().as_bytes()).is_err());
    if let Some(path) = std::env::var_os("ATOMIC_TEST_ENCHANT_CANDIDATES") {
        let bytes = std::fs::read(path).unwrap();
        let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(data["coverage"]["operations"], 84);
        assert_eq!(data["coverage"]["excluded_by_compatibility"], 36);
        let rows = data["rows"].as_array().unwrap();
        assert_eq!(rows.iter().filter(|x| x["eligible"].is_array()).count(), 50);
        assert_eq!(rows.iter().filter(|x| x["eligible"].is_null()).count(), 34);
        assert!(rows.iter().all(|x| x["probability"].is_null()));
        assert!(RuleSet::parse(&bytes).is_err());
    }
}

fn fixed_enchant_action(id: &str, level: u8, add: bool) -> serde_json::Value {
    serde_json::json!({"op":"set_fixed_enchantments","levels":{(id):level},"add":add,"conditions":[]})
}

const FIXED_RULE: &str = "minecraft:atomic_reference/wind_burst_i";
const WIND: &str = "minecraft:wind_burst";
const UNBREAKING: &str = "minecraft:unbreaking";

fn fixed_packet(item: &str) -> serde_json::Value {
    serde_json::json!({"schema":1,"target":"26.3","provenance":"synthetic fixed test",
        "items":["minecraft:book","minecraft:enchanted_book","minecraft:mace"],
        "item_tags":{},"enchantment_tags":{},"enchantment_limits":{(WIND):3,(UNBREAKING):3},
        "recipes":{},"loot":{(FIXED_RULE):{"context":"container","functions":[],"random_sequence":null,
          "pools":[{"rolls":{"op":"constant","value":1},"bonus_rolls":{"op":"constant","value":0},
              "conditions":[],"functions":[],"entries":[{"kind":"item","item":item,"weight":1,
                  "quality":0,"conditions":[],"functions":[fixed_enchant_action(WIND,1,false)]}]}]}}})
}

fn fixed_ops(x: &mut serde_json::Value) -> &mut Vec<serde_json::Value> {
    x["loot"][FIXED_RULE]["pools"][0]["entries"][0]["functions"]
        .as_array_mut()
        .unwrap()
}

#[test]
fn fixed_loot_turns_one_book_into_stored_not_active_enchantment() {
    let rules = RuleSet::parse(fixed_packet("minecraft:book").to_string().as_bytes()).unwrap();
    let ctx = LootContext::empty(ContextKind::Container);
    for seed in 0..64 {
        let v = rules.roll(FIXED_RULE, &ctx, seed).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(
            (v[0].item.as_str(), v[0].count),
            ("minecraft:enchanted_book", 1)
        );
        assert_eq!(
            v[0].enchantments.as_ref().unwrap().kind,
            EnchantStorage::Stored
        );
        assert_eq!(
            v[0].enchantments.as_ref().unwrap().entries,
            [(String::from(WIND), 1)].into()
        );
        assert!(!v[0].is_plain());
    }
    let mut crate_ = LootCrate::sealed(FIXED_RULE.to_owned(), 0);
    assert!(
        crate_
            .open(&rules, &ctx, |_| Some(64))
            .unwrap_err()
            .contains("component-bearing")
    );
    assert!(!crate_.generated());
    assert!(crate_.slots().is_none());
}

#[test]
fn fixed_item_writes_keep_unmentioned_values_and_check_relative_range() {
    let mut p = fixed_packet("minecraft:mace");
    fixed_ops(&mut p).push(fixed_enchant_action(UNBREAKING, 3, false));
    fixed_ops(&mut p).push(fixed_enchant_action(WIND, 1, true));
    let ctx = LootContext::empty(ContextKind::Container);
    let r = RuleSet::parse(p.to_string().as_bytes()).unwrap();
    let v = r.roll(FIXED_RULE, &ctx, 0).unwrap();
    assert_eq!(v[0].item, "minecraft:mace");
    let e = v[0].enchantments.as_ref().unwrap();
    assert_eq!(e.kind, EnchantStorage::Active);
    assert_eq!(e.entries[WIND], 2);
    assert_eq!(e.entries[UNBREAKING], 3);
    fixed_ops(&mut p).push(fixed_enchant_action(WIND, 2, true));
    let r = RuleSet::parse(p.to_string().as_bytes()).unwrap();
    assert!(r.roll(FIXED_RULE, &ctx, 0).unwrap_err().contains("range"));
}

#[test]
fn invalid_fixed_source_stack_and_unregistered_result_fail_closed() {
    let clean = fixed_packet("minecraft:book");
    for action in [
        fixed_enchant_action("minecraft:unknown", 1, false),
        fixed_enchant_action(WIND, 0, false),
        fixed_enchant_action(WIND, 4, false),
    ] {
        let mut p = clean.clone();
        fixed_ops(&mut p)[0] = action;
        assert!(RuleSet::parse(p.to_string().as_bytes()).is_err());
    }
    let d = clean.to_string().replace(
        "\"minecraft:wind_burst\":1",
        "\"minecraft:wind_burst\":1,\"minecraft:wind_burst\":2",
    );
    assert!(
        RuleSet::parse(d.as_bytes())
            .unwrap_err()
            .contains("duplicate")
    );
    let ctx = LootContext::empty(ContextKind::Container);
    let count = serde_json::json!({"op":"set_count","count":{"op":"constant","value":2},"add":false,"conditions":[]});
    for pos in 0..2 {
        let mut v = clean.clone();
        fixed_ops(&mut v).insert(pos, count.clone());
        let r = RuleSet::parse(v.to_string().as_bytes()).unwrap();
        assert!(r.roll(FIXED_RULE, &ctx, 0).unwrap_err().contains("stack"));
    }
    let mut missing = clean;
    missing["items"] = serde_json::json!(["minecraft:book", "minecraft:mace"]);
    let r = RuleSet::parse(missing.to_string().as_bytes()).unwrap();
    assert!(
        r.roll(FIXED_RULE, &ctx, 0)
            .unwrap_err()
            .contains("unregistered")
    );
}

#[test]
fn exact_private_fixed_wind_burst_fragment_when_supplied() {
    let Some(path) = std::env::var_os("ATOMIC_TEST_FIXED_EFFECT") else {
        return;
    };
    let r = RuleSet::load_path(std::path::Path::new(&path)).unwrap();
    assert_eq!(r.counts(), (0, 1));
    assert!(
        r.roll(
            "minecraft:chests/trial_chambers/reward_ominous_rare",
            &LootContext::empty(ContextKind::Container),
            0
        )
        .is_err()
    );
    for seed in 0..64 {
        let v = r
            .roll(
                FIXED_RULE,
                &LootContext::empty(ContextKind::Container),
                seed,
            )
            .unwrap();
        assert_eq!(
            (v[0].item.as_str(), v[0].count),
            ("minecraft:enchanted_book", 1)
        );
        assert_eq!(
            v[0].enchantments.as_ref().unwrap().kind,
            EnchantStorage::Stored
        );
        assert_eq!(v[0].enchantments.as_ref().unwrap().entries[WIND], 1);
    }
}
