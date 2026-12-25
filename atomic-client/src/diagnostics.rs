//! Headless replay of real gameplay, using a fresh temporary save and no profile.
use crate::{
    Cell, Failure, Material, World,
    catalog::{Item, Station},
    movement::Player,
    normal_crafting::{Crafting, Mouse, Slot},
    survival::{Mining, Stack, Survival},
};
use macroquad::prelude::{Vec3, vec3};
use serde_json::{Value, json};

fn require(ok: bool, message: &'static str) -> Result<(), Failure> {
    ok.then_some(()).ok_or_else(|| message.into())
}

/// Prepared inventory, ordinary controller and actual collision/ray queries.
/// The target stays under the ray throughout the measured jump.
fn jump_mining() -> Result<Value, Failure> {
    let mut world = World::starter();
    let mut state = Survival::new();
    let cell = [0, 1, 3];
    require(world.place(cell, Material::Stone), "stone fixture")?;
    state.slots[0] = Some(Stack {
        item: Item::WoodenPickaxe,
        count: 1,
        wear: 0,
    });
    let mut player = Player::spawn(&world);
    let mut grounded_ticks = 0;
    let mut air_ticks = 0;
    let (feet, wear) = loop {
        let jump = grounded_ticks == 22 && air_ticks == 0;
        player.tick_ordinary(&world, Vec3::ZERO, jump, 0.05);
        let supported = crate::survival_app::dry_grounded(&player, &world);
        if supported {
            grounded_ticks += 1;
        } else {
            air_ticks += 1;
        }
        require(grounded_ticks <= 22 && air_ticks <= 3, "jump mining timing")?;
        let dir = Vec3::from_array(cell.map(|x| x as f32 + 0.5)) - player.eye();
        let target = crate::survival_app::ordinary_target(
            &world,
            player.eye().to_array().map(f64::from),
            dir.to_array().map(f64::from),
        )
        .map(|hit| hit.cell);
        require(target == Some(cell), "jump lost stone ray")?;
        let existing = state.drops.len();
        let result = state.mine_with_grounded(&mut world, target, true, 0, 1, supported);
        let feet = player.position().to_array();
        require(
            state.pickup_existing(feet, 1, existing) == 0,
            "immediate pickup",
        )?;
        let wear = state.slots[0].ok_or("missing wooden pickaxe")?.wear;
        match result {
            Mining::Progress(..) => require(
                wear == 0 && state.drops.is_empty() && world.solid(cell),
                "partial mining changed inventory or world",
            )?,
            Mining::Broken => break (feet, wear),
            _ => return Err("jump mining was cancelled".into()),
        }
    };
    require(
        grounded_ticks == 22
            && air_ticks == 3
            && wear == 1
            && !world.solid(cell)
            && state.drops.len() == 1,
        "unexpected jump break transaction",
    )?;
    let mut pickup_ticks = 0;
    while state.count(Item::Cobblestone) == 0 {
        pickup_ticks += 1;
        require(pickup_ticks <= 10, "jump pickup timed out")?;
        state.pickup(feet, 1);
    }
    require(
        pickup_ticks == 10 && state.drops.is_empty() && state.count(Item::Cobblestone) == 1,
        "incorrect pickup delay or quantity",
    )?;
    Ok(json!({
        "grounded_ticks": grounded_ticks, "airborne_ticks": air_ticks,
        "pickup_ticks_after_break": pickup_ticks, "wear": wear,
        "cobblestone": state.count(Item::Cobblestone),
        "scope": "prepared stone and wooden pickaxe; 20 Hz controller, fixed pickup position"
    }))
}

fn take_log(
    world: &mut World,
    state: &mut Survival,
    player: &Player,
    cell: Cell,
) -> Result<u16, Failure> {
    let dir = Vec3::from_array(cell.map(|v| v as f32 + 0.5)) - player.eye();
    let target = crate::survival_app::ordinary_target(world, player.eye().to_array().map(f64::from), dir.to_array().map(f64::from)).map(|t| t.cell);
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

/// Exercise the user-facing creator and reader, not the old migration fixture.
/// Keep the upper-layer witness independent of any later/lower ore pass.
fn fresh_geology(root: &std::path::Path) -> Result<Value, Failure> {
    use crate::BlockAt;
    use sha2::{Digest, Sha256};
    let path = root.join("fresh-ordinary-geology.json");
    crate::survival_app::write_starter_world(&path)?;
    let saved: Value=serde_json::from_slice(&std::fs::read(&path)?)?;
    require(saved["version"]==16 && saved["world"]["version"]==13 &&
        saved["world"]["survival_format"]=="atomic-survival-geology-v16-u5-u6-copper-lapis-seed42-ore-rng-v1" &&
        saved["stochastic_ore_rng"]==json!({"lo":"5d9fa095462ac77a","hi":"23bd3d16f45d2f73"}),
        "new game did not write the explicit versioned ordinary ore RNG/save format")?;

    let (mut w, mut s) = Survival::open(&path)?;
    require(w.deep_geology && s.slots.iter().chain(s.storage.iter()).all(Option::is_none)
            && s.drops.is_empty() && s.experience_total == 0,"fresh world must have no grants")?;
    // Each digest uses exact named source classes (x fastest then y, z).
    // No missing/unsupported cell is interpreted as air or as stone.
    const CLASSES:[&str;19]=["minecraft:stone","minecraft:granite","minecraft:diorite","minecraft:andesite",
        "minecraft:tuff","minecraft:coal_ore","minecraft:iron_ore","minecraft:gold_ore","minecraft:diamond_ore","minecraft:emerald_ore",
        "minecraft:deepslate_coal_ore","minecraft:deepslate_iron_ore","minecraft:deepslate_gold_ore",
        "minecraft:deepslate_diamond_ore","minecraft:deepslate_emerald_ore","minecraft:copper_ore","minecraft:deepslate_copper_ore","minecraft:lapis_ore","minecraft:deepslate_lapis_ore"];
    let mut layers=Vec::new(); let mut underlying=Sha256::new(); let mut counts=[0u32;4];
    for (low,width,expected) in [
        (-32,32,"944b7cc126976cf777ea2bca92be657bf7dc3499994e09cbccd9cf64c8a57983"),
        (-64,32,"9f4d311d2ab52f02106c36513a927a25720f6c1d469e696c13d6690cb4bbf4c9"),
        (-96,16,"5b1e1cc99af1ea9ec9ce4242492c948b8aaf1655625553e53544e95a0a974e5f")
    ] {
        let mut sha=Sha256::new(); let mut roster=[0u32;19];
        for z in -16..width-16 {for y in low..low+32 {for x in -16..width-16 {
            let at=[x,y,z]; let java=match w.block_at(at){
                Some(BlockAt::Legacy(Material::Stone))=>"minecraft:stone",
                Some(BlockAt::Legacy(Material::CoalOre))=>"minecraft:coal_ore",
                Some(BlockAt::Legacy(Material::IronOre))=>"minecraft:iron_ore",
                Some(BlockAt::Shared(c))=>c.java_key(),
                _=>return Err(format!("missing or unexpected natural cell {at:?}").into())
            };
            let code=CLASSES.iter().position(|k|*k==java).ok_or_else(||format!("unreviewed natural key {java} at {at:?}"))?;
            sha.update([code as u8]);roster[code]+=1;
            if low==-32 {
                // All admitted ore operations of the temporary Atomic host act
                // only on stone. Validate both the final byte grid and its
                // original U5 substrate; a bad ore swap cannot be hidden here.
                let substrate=match code{0..=3=>code,5..=18=>0,_=>return Err("unknown upper-layer host".into())};
                underlying.update([substrate as u8]);counts[substrate]+=1;
            }
        }}}
        let digest=format!("{:x}",sha.finalize());
        require(digest==expected,"packaged final geology differs from an independently run source pass")?;
        layers.push(json!({"bottom":low,"width":width,"cells":width*width*32,"sha256":digest,"counts_by_class":roster}));
    }
    let fingerprint=format!("{:x}",underlying.finalize());
    require(fingerprint == "db445d019b6b20d30aef356da0367cd0928fd56a367ad6001add7e2bd03e8a13"
            && counts == [30893,828,667,380], "upper layer differs from the original donor-only mask")?;
    let start_cells = w.cells().count();
    let player = Player::spawn(&w);
    let ticks = take_log(&mut w,&mut s,&player,[0,2,4])?;
    s.save(&w,&path)?;
    let after=std::fs::read(&path)?;
    let mut kept = Vec::new();
    for _ in 0..2 {
        let (w,s)=Survival::open(&path)?;
        require(w.cells().count()+1 == start_cells && !w.solid([0,2,4])
                && s.count(Item::Log)==1 && s.drops.is_empty(),"fresh harvested edit was lost on reload")?;
        s.save(&w,&path)?;
        require(std::fs::read(&path)? == after, "fresh save changed after read and resave")?;
        kept.push(s.count(Item::Log));
    }
    Ok(json!({"seed":42,"upper_cells":32768,"upper_sha256":fingerprint,"raw_upper_counts":counts,
              "final_layers":layers,"classes":CLASSES,"fresh_total_cells":start_cells,"no_initial_inventory":true,"world_schema":[16,13],"fresh_ore_rng":saved["stochastic_ore_rng"],"first_oak_log_ticks":ticks,
              "first_oak_logs_after_two_reopens":kept,"saved_bytes_after_first_log":after.len(),
              "java_seed_parity":"not claimed"}))
}

/// Small release-entry proof of persisted, transactional ore stacks. This uses a
/// prepared pick and two directly addressed, independently checked natural cells:
/// the zero-inventory walking/crafting/staircase path is a separate controller test.
fn copper_transactions(root: &std::path::Path) -> Result<Value, Failure> {
    let path=root.join("prepared-copper.transactions.json");
    let (mut w, mut s)=Survival::open(&path)?;
    let pick=crate::catalog::catalog().item_from_java("minecraft:iron_pickaxe").ok_or("no verified iron pick")?;
    let raw=crate::catalog::catalog().item_from_java("minecraft:raw_copper").ok_or("no verified raw copper")?;
    s.slots[0]=Some(Stack{item:pick,count:1,wear:0});
    let rng=[["40a06841f27d645c","3b277e8097e229d8"],["6b132468059ca97e","1659f4d847b8716c"]];
    let mut ticks=Vec::new();
    for (n, cell) in [[-7,-43,-5],[-8,-43,-5]].into_iter().enumerate() {
        let block=w.block_at(cell); require(matches!(block,Some(crate::BlockAt::Shared(c))if c.java_key()=="minecraft:copper_ore"),"expected actual natural copper")?;
        let target=Some(cell);
        let plan=crate::ordinary_stochastic_ore264::plan("minecraft:copper_ore",s.slots[0])?;
        let t=u16::try_from(plan.ticks)?; require(t>1 && plan.can_harvest,"invalid source-qualified copper plan")?;
        let progressed=s.mine_with_grounded(&mut w,target,true,0,t-1,true);
        require(progressed==Mining::Progress(t-1,t) && w.solid(cell) && s.drops.is_empty(),"early copper break")?;
        require(s.mine_with_grounded(&mut w,target,true,0,1,true)==Mining::Broken && !w.solid(cell),"copper break did not commit")?;
        require(s.drops.len()==1 && s.drops[0].item==raw && s.drops[0].count==2 && s.slots[0].is_some_and(|p|p.wear==1+n as u16),"wrong ore amount or tool wear")?;
        let pos=cell.map(|v|v as f32+0.5);
        require(s.pickup(pos,9)==0 && s.pickup(pos,1)==2 && s.count(raw)==2*(1+n as u16),"wrong ore pickup")?;
        s.save(&w,&path)?; let bytes=std::fs::read(&path)?;
        let saved: Value=serde_json::from_slice(&bytes)?;
        require(saved["stochastic_ore_rng"]==json!({"lo":rng[n][0],"hi":rng[n][1]}),"saved stream differs from independent two-draw expectation")?;
        (w,s)=Survival::open(&path)?;
        s.save(&w,&path)?; require(std::fs::read(&path)?==bytes,"ore reopen changed actual save")?;
        ticks.push(t);
    }
    Ok(json!({"scope":"prepared pick; natural cells, direct target input; not Java or the separate fresh walking test","natural_cells":[[-7,-43,-5],[-8,-43,-5]],"amounts":[2,2],"ticks":ticks,"wear":2,"earned_raw_copper":4,"checked_reopens":2,"final_rng":rng[1]}))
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
            player.tick_ordinary(world, dir, false, 0.05);
        }
    };
    walk(&mut player, &world, Vec3::NEG_Z, 15);
    let stopped = player.position();
    require(
        (stopped.z - 4.3).abs() < 1e-6 && stopped.y == 1.,
        "missed wall or floor",
    )?;
    let dir = vec3(1.5, 1., 4.5) - player.eye();
    let selected = crate::survival_app::ordinary_target(&world, player.eye().to_array().map(f64::from), dir.to_array().map(f64::from)).ok_or("ground out of ordinary reach")?;
    let against = selected.cell;
    let face = selected.hit.face.ok_or("missing placement face")?;
    let mut placed=against;
    placed[face.axis]+=if face.positive{1}else{-1};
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
    let geology = fresh_geology(sandbox.path())?;
    let copper=copper_transactions(sandbox.path())?;
    sandbox.close()?;
    Ok(json!({
        "schema": 1,
        "motion": crate::motion::verify()?,
        "jump_mining": jump_mining()?,
        "fresh_ordinary_geology": geology,
        "ordinary_copper_transactions_26_4": copper,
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
