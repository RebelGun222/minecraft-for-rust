//! Headless replay of real gameplay, using a fresh temporary save and no profile.
use crate::{
    Cell, Failure, Material, World,
    catalog::{Item, Station},
    hit,
    movement::Player,
    normal_crafting::{Crafting, Mouse, Slot},
    survival::{Mining, Stack, Survival},
};
use macroquad::prelude::{Vec3, vec3};
use serde_json::{Value, json};

fn require(ok: bool, message: &'static str) -> Result<(), Failure> {
    ok.then_some(()).ok_or_else(|| message.into())
}

fn take_log(
    world: &mut World,
    state: &mut Survival,
    player: &Player,
    cell: Cell,
) -> Result<u16, Failure> {
    let dir = Vec3::from_array(cell.map(|v| v as f32 + 0.5)) - player.eye();
    let target = hit(world, player.eye().to_array(), dir.to_array(), 5.).map(|t| t.0);
    require(target == Some(cell), "log occluded or out of reach")?;
    let before = state.count(Item::Log);
    let mut ticks = 0;
    loop {
        ticks += 1;
        require(ticks <= 200, "mining did not finish in ten seconds")?;
        match state.mine(world, target, true, 8, 1) {
            Mining::Broken => break,
            Mining::Progress(_, _) => (),
            other => return Err(format!("mining failed at {cell:?} with {other:?}").into()),
        }
    }
    require(
        ticks > 1 && !world.solid(cell),
        "invalid mining duration or removal",
    )?;
    require(state.drops.len() == 1, "expected one drop")?;
    let feet = player.position().to_array();
    require(state.pickup(feet, 9) == 0, "pickup delay skipped")?;
    require(state.pickup(feet, 1) == 1, "pickup missed after ten ticks")?;
    require(
        state.count(Item::Log) == before + 1 && state.drops.is_empty(),
        "drop balance",
    )?;
    Ok(ticks)
}

/// The same binary can be exercised without opening a display or contacting an updater.
pub fn verify() -> Result<Value, Failure> {
    let sandbox = tempfile::tempdir()?;
    let path = sandbox.path().join("survival.json");
    // This branch of the replay verifies old-format migration. Construct the exact
    // old layout deliberately: a change to the fresh-game template must not turn
    // this old-world migration test into a test of a newly formatted world.
    Survival::new().save(&Survival::starter_world(), &path)?;
    let (mut world, mut state) = Survival::open(&path)?;
    let mut player = Player::spawn(&world);
    let wall = [0, 1, 3];
    let mut mining = vec![take_log(&mut world, &mut state, &player, [0, 2, 4])?];
    let walk = |player: &mut Player, world: &World, dir: Vec3, n| {
        for _ in 0..n {
            player.tick_with_half_step(world, dir, false, 0.05);
        }
    };
    walk(&mut player, &world, Vec3::NEG_Z, 15);
    let stopped = player.position();
    require(
        (stopped.z - 4.3).abs() < 1e-6 && stopped.y == 1.,
        "missed wall or floor",
    )?;
    let dir = vec3(1.5, 1., 4.5) - player.eye();
    let (against, Some(placed)) =
        hit(&world, player.eye().to_array(), dir.to_array(), 5.).ok_or("ground out of reach")?
    else {
        return Err("missing placement face".into());
    };
    require(
        against == [1, 0, 4] && placed == [1, 1, 4],
        "incorrect placement face",
    )?;
    require(
        player.can_place(placed) && state.place_against(&mut world, placed, against, 0),
        "placement failed",
    )?;
    require(
        state.count(Item::Log) == 0 && world.material(placed) == Some(Material::Wood),
        "placement balance",
    )?;
    walk(&mut player, &world, Vec3::X, 4);
    let blocked_x = player.position().x;
    require(
        (blocked_x - 0.7).abs() < 1e-6,
        "placed block did not stop movement",
    )?;
    mining.push(take_log(&mut world, &mut state, &player, placed)?);
    walk(&mut player, &world, Vec3::X, 4);
    let free_x = player.position().x;
    require(
        (free_x - blocked_x - 0.9).abs() < 1e-6,
        "removed block still obstructs path",
    )?;
    walk(&mut player, &world, Vec3::NEG_X, 4);
    mining.push(take_log(&mut world, &mut state, &player, wall)?);
    let consumed = state.count(Item::Log);
    let mut crafting = Crafting::new(&state, Station::Hands);
    crafting.click(Slot::Hot(0), Mouse::Left)?;
    crafting.click(Slot::Ingredient(4), Mouse::Left)?;
    require(
        crafting.preview()
            == Some(Stack {
                item: Item::Planks,
                count: 4,
                wear: 0,
            }),
        "craft preview",
    )?;
    crafting.quick_move(Slot::Output)?;
    crafting.close(&mut state)?;
    let planks = state.count(Item::Planks);
    require(
        consumed == 2 && state.count(Item::Log) == 0 && planks == 8,
        "shift craft balance",
    )?;
    state.save(&world, &path)?;
    drop((world, state));
    let mut reloaded = Vec::new();
    for _ in 0..2 {
        let (w, s) = Survival::open(&path)?;
        let count = s.count(Item::Planks);
        require(
            count == planks && s.count(Item::Log) == 0 && s.drops.is_empty(),
            "reopened inventory mismatch",
        )?;
        require(
            !w.solid(wall) && !w.solid(placed) && !w.solid([0, 2, 4]) && w.solid(against),
            "reopened world mismatch",
        )?;
        reloaded.push(count);
        s.save(&w, &path)?;
    }
    // A real, previously unavailable recipe. Use the GUI editor operations, not a fixture item.
    let before=std::fs::read(&path)?;
    let (w,mut s)=Survival::open(&path)?;
    let where_=s.slots.iter().position(|v|v.is_some_and(|x|x.item==Item::Planks)).map(Slot::Hot)
        .or_else(||s.storage.iter().position(|v|v.is_some_and(|x|x.item==Item::Planks)).map(Slot::Bag)).ok_or("missing saved planks")?;
    let button=crate::catalog::catalog().item_from_java("minecraft:oak_button").ok_or("missing button")?;
    let mut c=Crafting::new(&s, Station::Hands);
    c.click(where_,Mouse::Left)?;
    c.click(Slot::Ingredient(4),Mouse::Right)?;
    c.click(where_,Mouse::Left)?;
    require(c.preview().is_some_and(|x|x.item==button && x.count==1),"button preview")?;
    c.quick_move(Slot::Output)?;
    c.close(&mut s)?;
    require(s.count(button)==1 && s.count(Item::Planks)==7,"button transaction")?;
    s.save(&w,&path)?;
    let mut button_reloads=vec![];
    for _ in 0..2 {
        let (w,s)=Survival::open(&path)?;
        require(s.count(button)==1 && s.count(Item::Planks)==7,"versioned inventory roundtrip")?;
        button_reloads.push(s.count(button));
        s.save(&w,&path)?;
    }
    let backup=std::fs::read(sandbox.path().join("survival.pre-registry-v8.json"))?;
    require(backup==before,"registry save rollback mismatch")?;
    let physical = crate::shapes264::shapes();
    let bottom=crate::shapes264::cobble_slab(crate::geometry::SlabKind::Bottom,crate::shapes264::Channel::Collision);
    let half_hit=bottom.at([-16,3,16]).clip([-15.5,6.,16.5],[0.,-1.,0.],5.).ok_or("26.4 slab ray")?;
    require(half_hit.distance==2.5,"26.4 slab contact height")?;
    // Distinct disposable save: play through ordinary mining, 3x3 construction, real
    // furnace slot transactions, active ticks, a second load and an exact rollback copy.
    crate::survival_app::ordinary_furnace_replay(sandbox.path())?;
    crate::survival_app::ordinary_iron_replay(sandbox.path())?;
    crate::survival_app::ordinary_fast_stations_replay(sandbox.path())?;
    let loot_26_4 = crate::loot264::index().counts(); // historical baseline only
    let common_loot = crate::loot_fingerprint264::ordinary_fingerprint()?;
    // Probe the same typed boundary used by a real station break, not a
    // guessed facing, default state or invented block entity.
    let mut thermal_program_keys = Vec::new();
    for material in [Material::Furnace, Material::BlastFurnace, Material::Smoker] {
        use crate::{loot264::HarvestEligibility, ordinary_stations264 as stations, thermal264::Thermal};
        let key = stations::key(material).ok_or("missing station ID")?;
        let owner = Thermal::new(stations::station(material).ok_or("missing station type")?);
        let mut receipt = None;
        for tool in [None, Some(Stack{item:Item::StonePickaxe, count:1, wear:0})] {
            let item_key = tool.map(|held| crate::catalog::catalog().item(held.item).java_key.as_str());
            let harvest = crate::harvest264::dry_plan(key, item_key, 0)?;
            require(harvest.can_harvest == tool.is_some(), "unverified station harvesting gate")?;
            let eligibility = if harvest.can_harvest { HarvestEligibility::ConfirmedEligible } else { HarvestEligibility::ConfirmedIneligible };
            let actual = stations::plain_station_drop(material, Some(&owner), tool, eligibility, &mut receipt)?;
            let expected = tool.map(|_| (key,1));
            require(actual.map(|(item,n)| (crate::catalog::catalog().item(item).java_key.as_str(),n)) == expected,
                    "component table failed to preserve the owning station's item")?;
            require(stations::plain_station_drop(material,None,tool,eligibility,&mut receipt).is_err(),
                    "component table accepted a missing owner")?;
        }
        thermal_program_keys.push(key);
    }
    let ordinary_cube_fingerprint = crate::ordinary_cube_replay264::fingerprint()?;
    sandbox.close()?;
    Ok(json!({
        "schema": 1,
        "ordinary_furnace_26_4": "passed",
        "ordinary_iron_26_4": "passed",
        "ordinary_fast_stations_26_4": "prepared-stock synthetic replay passed; not fresh-world path",
        "loot_26_4": loot_26_4,
        "loot_common_plain_26_4": common_loot,
        "loot_named_component_absent_26_4": {"validated_owners":thermal_program_keys,"tool_contexts_per_owner":2},
        "ordinary_shared_cubes_26_4":ordinary_cube_fingerprint,
        "physical_shapes_26_4":physical.counts(),
        "bottom_slab_ray_distance":half_hit.distance,
        "recipes_26_4": crate::recipe_index264::index().counts(),
        "new_craft": {"key":"minecraft:oak_button","remaining_planks":7,"reopens":button_reloads,"rollback":backup==before},
        "registry_26_4": crate::registry264::registry().counts(),
        "wall_z": stopped.z,
        "blocked_x": blocked_x,
        "free_x": free_x,
        "placed": placed,
        "mining_ticks": mining,
        "logs_used": consumed,
        "planks": planks,
        "reloaded_planks": reloaded,
    }))
}
