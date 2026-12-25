//! Test-only ordinary player route into the actual generated middle layer.
//! No grants, teleport, flight, generated test block, direct world edits or
//! foreign Java seed claims.  The planner only chooses a route. Every action
//! is performed with the same actual controller/ray/collision test harness.
use super::*;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};

const DIR: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
const IRON_PICK: Item = Item::Named("minecraft:iron_pickaxe");
const GOLD: Item = Item::Named("minecraft:raw_gold");

/// Reuse the fresh upper progression, with all items transferred by real
/// inventory/thermal/crafting controllers, and preserve the original pick.
fn earn_iron_pick(ctl: &mut OrdinaryControls, w: &mut World, s: &mut Survival) -> Cell {
    let furnace = earn_stone_pick_and_furnace(ctl, w, s);
    let coal = shallow_admitted_coal(w, &ctl.player);
    assert_eq!(coal, [-5, -2, 11]);
    for y in (coal[1] + 1..=0).rev() {
        expose_cover(ctl, w, s, [coal[0], y, coal[2]]);
    }
    let slot = hot(s, Item::StonePickaxe);
    let plan = harvest264::dry_plan(
        "minecraft:coal_ore",
        Some("minecraft:stone_pickaxe"),
        s.slots[slot].unwrap().wear,
    )
    .unwrap();
    ctl.mine(
        w,
        s,
        coal,
        Some(Item::StonePickaxe),
        Some(Item::Coal),
        plan.ticks as u16,
        1,
    );
    assert_eq!(s.count(Item::Coal), 1);
    ctl.direct(w, furnace, false);
    use crate::survival_app::normal_furnace_view::{Editor, Slot as FurnaceSlot};
    let mut ed = Editor::new(furnace);
    for (item, dest) in [
        (Item::RawIron, FurnaceSlot::Input),
        (Item::Coal, FurnaceSlot::Fuel),
    ] {
        let source = match stored_slot(s, item) {
            Slot::Hot(i) => FurnaceSlot::Hot(i),
            Slot::Bag(i) => FurnaceSlot::Bag(i),
            _ => unreachable!(),
        };
        ed.click(s, source, Mouse::Left).unwrap();
        ed.click(s, dest, Mouse::Left).unwrap();
        assert!(ed.cursor().is_none());
    }
    ed.close(s).unwrap();
    assert_eq!(s.tick_thermal(600), 3);
    let mut ed = Editor::new(furnace);
    ed.click(s, FurnaceSlot::Output, Mouse::Left).unwrap();
    ed.close(s).unwrap();
    assert_eq!(s.count(Item::IronIngot), 3);
    assert_eq!(s.count(Item::Stick), 0);
    craft(
        s,
        Station::Hands,
        &[(Item::Planks, &[0, 3])],
        Item::Stick,
        4,
    );
    ctl.workbench(w, [1, 1, 5]);
    craft(
        s,
        Station::Workbench,
        &[(Item::IronIngot, &[0, 1, 2]), (Item::Stick, &[4, 7])],
        IRON_PICK,
        1,
    );
    assert_eq!(s.count(IRON_PICK), 1);
    assert_eq!(s.slots[hot(s, IRON_PICK)].unwrap().wear, 0);
    assert_eq!(catalog().item(IRON_PICK).durability, 250);
    assert_eq!(s.count(Item::IronIngot), 0);
    assert_eq!(s.count(Item::RawIron), 0);
    furnace
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Cover {
    Air,
    Plain(&'static str, Item),
}
fn cover(w: &World, c: Cell) -> Option<Cover> {
    if !w.allowed(c) {
        return None;
    }
    match w.block_at(c) {
        None => Some(Cover::Air),
        Some(BlockAt::Legacy(Material::Grass)) => Some(Cover::Plain(
            "minecraft:grass_block",
            Item::Named("minecraft:dirt"),
        )),
        Some(BlockAt::Legacy(Material::Dirt)) => Some(Cover::Plain(
            "minecraft:dirt",
            Item::Named("minecraft:dirt"),
        )),
        Some(BlockAt::Legacy(Material::Stone)) => {
            Some(Cover::Plain("minecraft:stone", Item::Cobblestone))
        }
        Some(BlockAt::Shared(c)) => match c.java_key() {
            "minecraft:granite"
            | "minecraft:diorite"
            | "minecraft:andesite"
            | "minecraft:tuff"
            | "minecraft:cobbled_deepslate" => Some(Cover::Plain(c.java_key(), item(c.java_key()))),
            _ => None,
        },
        _ => None,
    }
}
fn step_ok(w: &World, foot: Cell) -> bool {
    let [x, y, z] = foot;
    if y == 1 {
        return surface_clear(w, [x, 0, z]);
    }
    w.allowed([x, y - 1, z])
        && w.solid([x, y - 1, z])
        && (y..=y + 2).all(|j| cover(w, [x, j, z]).is_some())
}
fn surface_candidates(w: &World, start: Cell) -> BTreeSet<Cell> {
    let mut reached = BTreeSet::from([start]);
    let mut q = VecDeque::from([start]);
    while let Some([x, _, z]) = q.pop_front() {
        for [dx, dz] in DIR {
            let at = [x + dx, 0, z + dz];
            if surface_clear(w, at) && reached.insert(at) {
                q.push_back(at);
            }
        }
    }
    reached
}
fn checked_plan(w: &World, path: &[Cell], target: Cell) -> Option<usize> {
    let mut clearance = BTreeSet::new();
    for &[x, y, z] in path.iter().skip(1) {
        for j in y..=y + 2 {
            clearance.insert([x, j, z]);
        }
    }
    for j in target[1] + 1..=path.last()?[1] + 1 {
        clearance.insert([target[0], j, target[2]]);
    }
    if clearance.contains(&target)
        || path
            .iter()
            .any(|&[x, y, z]| clearance.contains(&[x, y - 1, z]) || !w.solid([x, y - 1, z]))
    {
        return None;
    }
    // Each admitted solid cover consumes one durability.  Reject an
    // impossible path before touching real player or inventory.
    let mut uses = 1;
    for cell in clearance {
        if cover(w, cell)? != Cover::Air {
            uses += 1
        }
    }
    (uses < 250).then_some(uses)
}

/// Search backwards from the exposed ore access. All nodes describe actual
/// feet coordinates. The path never turns back onto its previous column
/// (that would undercut a stair support) and prefers the fewest bends.
fn plan_staircase(w: &World, surface: &BTreeSet<Cell>, target: Cell) -> Option<(Vec<Cell>, usize)> {
    let [tx, ty, tz] = target;
    let foot_y = ty + 2;
    if !(-63..=0).contains(&foot_y)
        || (ty + 1..=foot_y + 1).any(|j| cover(w, [tx, j, tz]).is_none())
    {
        return None;
    }
    type Node = (Cell, [i32; 2]);
    let mut next = BTreeMap::<Node, (u16, Option<Node>)>::new();
    let mut q = BinaryHeap::<Reverse<(u16, i32, Node)>>::new();
    for [dx, dz] in DIR {
        let foot = [tx + dx, foot_y, tz + dz];
        if step_ok(w, foot) {
            let node = (foot, [0, 0]);
            next.insert(node, (0, None));
            q.push(Reverse((0, 0, node)));
        }
    }
    while let Some(Reverse((turns, _, node @ ([x, y, z], toward_child)))) = q.pop() {
        if next[&node].0 != turns {
            continue;
        }
        if y == 1 {
            if !surface.contains(&[x, 0, z]) {
                continue;
            }
            let mut path = vec![node.0];
            let mut n = node;
            while let Some(child) = next[&n].1 {
                path.push(child.0);
                n = child;
            }
            if let Some(uses) = checked_plan(w, &path, target) {
                return Some((path, uses));
            }
            continue;
        }
        for [dx, dz] in DIR {
            if [dx, dz] == toward_child {
                continue;
            }
            let upper = [x + dx, y + 1, z + dz];
            if !step_ok(w, upper) {
                continue;
            }
            let incoming = [-dx, -dz];
            let bends = turns + u16::from(toward_child != [0, 0] && incoming != toward_child);
            let k = (upper, incoming);
            if next.get(&k).is_none_or(|(old, _)| bends < *old) {
                next.insert(k, (bends, Some(node)));
                // For equal bend counts, prefer deeper-to-shallower
                // progress without changing the deterministic cell order.
                q.push(Reverse((bends, -upper[1], k)));
            }
        }
    }
    None
}

fn target_matches(w: &World, c: Cell, key: &str) -> bool {
    match w.block_at(c) {
        Some(BlockAt::Legacy(Material::IronOre)) => key == "minecraft:iron_ore",
        Some(BlockAt::Shared(x)) => x.java_key() == key,
        _ => false,
    }
}
fn locate(w: &World, p: &Player, key: &str) -> (Cell, Vec<Cell>, usize) {
    let mut candidates = w
        .cells()
        .filter(|&c| (-64..=-33).contains(&c[1]) && target_matches(w, c, key))
        .collect::<Vec<_>>();
    candidates.sort_by_key(|&[x, y, z]| (-y, x * x + (z - 5) * (z - 5), x, z));
    let surface = surface_candidates(w, surface_cell(p));
    assert!(!candidates.is_empty(), "no real middle-layer source {key}");
    for target in candidates {
        if let Some((path, cost)) = plan_staircase(w, &surface, target) {
            return (target, path, cost);
        }
    }
    panic!("no supported contiguous physical path to actual middle-layer {key}");
}
fn mine_cover(ctl: &mut OrdinaryControls, w: &mut World, s: &mut Survival, c: Cell) {
    mine_cover_with(ctl,w,s,c,IRON_PICK);
}
fn mine_cover_with(ctl:&mut OrdinaryControls,w:&mut World,s:&mut Survival,c:Cell,pick:Item) {
    let Cover::Plain(key,out)=cover(w,c).expect("planned cover remains admitted") else {return;};
    let wear=s.slots[hot(s,pick)].unwrap().wear;
    let h=harvest264::dry_plan(key,Some(catalog().item(pick).java_key.as_str()),wear).unwrap();
    assert!(h.can_harvest);
    assert_eq!(h.wear,1);
    ctl.mine_here(w,s,c,Some(pick),Some(out),h.ticks as u16,1);
}
fn prove_middle_route(key: &str, expected: Item, exact_target: Cell, expected_ticks: u16) {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    let (mut w, mut s) = Survival::open(&p).unwrap();
    assert!(w.ore_geology);
    let mut ctl = OrdinaryControls::new(&w);
    earn_iron_pick(&mut ctl, &mut w, &mut s);
    assert_eq!(s.count(expected), 0);
    let xp = s.experience_total;
    let (target, path, max_uses) = locate(&w, &ctl.player, key);
    assert_eq!(
        target, exact_target,
        "independent pinned donor middle-layer candidate"
    );
    assert!(max_uses < 250);
    let start = path[0];
    eprintln!(
        "middle {key}: target={target:?}, staircase {} steps, cover budget {max_uses}, path {path:?}",
        path.len() - 1
    );
    ctl.walk_surface(&w, [start[0], 0, start[2]]);
    let start_mined = ctl.mined_cells.len();
    let start_frames = ctl.movement_frames;
    for &[x, y, z] in path.iter().skip(1) {
        for j in (y..=y + 2).rev() {
            mine_cover(&mut ctl, &mut w, &mut s, [x, j, z]);
        }
        assert!(w.solid([x, y - 1, z]));
        ctl.walk_step(&w, vec3(x as f32 + 0.5, y as f32, z as f32 + 0.5), false);
    }
    let foot = *path.last().unwrap();
    assert_eq!(ctl.player.position().y, foot[1] as f32);
    for j in (target[1] + 1..=foot[1] + 1).rev() {
        mine_cover(&mut ctl, &mut w, &mut s, [target[0], j, target[2]]);
    }
    assert!(target_matches(&w, target, key));
    let wear = s.slots[hot(&s, IRON_PICK)].unwrap().wear;
    let plan = harvest264::dry_plan(key, Some("minecraft:iron_pickaxe"), wear).unwrap();
    assert_eq!(
        (plan.ticks, plan.wear, plan.can_harvest),
        (u32::from(expected_ticks), 1, true)
    );
    ctl.mine_here(
        &mut w,
        &mut s,
        target,
        Some(IRON_PICK),
        Some(expected),
        expected_ticks,
        1,
    );
    assert_eq!(s.count(expected), 1);
    let actual_uses = s.slots[hot(&s, IRON_PICK)].unwrap().wear;
    assert_eq!(actual_uses, wear + 1);
    assert!(usize::from(actual_uses) <= max_uses);
    assert_eq!(
        usize::from(actual_uses),
        ctl.mined_cells.len() - start_mined
    );
    let deepest = ctl.player.position().y;
    assert!(deepest <= -57.);
    for &[x, y, z] in path.iter().rev().skip(1) {
        assert!(w.solid([x, y - 1, z]));
        ctl.walk_step(&w, vec3(x as f32 + 0.5, y as f32, z as f32 + 0.5), true);
    }
    assert!(dry_grounded(&ctl.player, &w));
    assert_eq!(surface_cell(&ctl.player), [start[0], 0, start[2]]);
    assert_eq!(ctl.player.position().y, 1.);
    assert_eq!(
        s.experience_total, xp,
        "ore XP still outside confirmed loot subset"
    );
    let mined = ctl.mined_cells[start_mined..].to_vec();
    s.save(&w, &p).unwrap();
    let saved = std::fs::read(&p).unwrap();
    for _ in 0..2 {
        let (w, s) = Survival::open(&p).unwrap();
        assert!(w.ore_geology);
        assert!(
            mined.iter().all(|&c| !w.solid(c)),
            "generator must not regenerate excavated cells"
        );
        assert_eq!(s.count(expected), 1);
        assert_eq!(s.slots[hot(&s, IRON_PICK)].unwrap().wear, actual_uses);
        assert_eq!(s.experience_total, xp);
        assert!(path.iter().all(|&[x, y, z]| w.solid([x, y - 1, z])));
        s.save(&w, &p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), saved);
    }
    eprintln!(
        "middle {key}: natural target {target:?}, descended {deepest}, returned y1, {} sweep frames ({} total), {} real blocks mined, iron pick wear {actual_uses}/250, two identical save reloads",
        ctl.movement_frames - start_frames,
        ctl.movement_frames,
        mined.len()
    );
}

#[test]
fn fresh_middle_gold_with_earned_iron_pick_uses_actual_staircase_and_returns() {
    prove_middle_route("minecraft:gold_ore", GOLD, [11, -60, 5], 15);
}

#[test]
fn fresh_middle_iron_with_earned_iron_pick_uses_same_staircase_and_returns() {
    prove_middle_route("minecraft:iron_ore", Item::RawIron, [10, -59, 10], 15);
}

#[path = "fresh_copper_route_tests.rs"]
mod fresh_copper_route_tests;
