//! Headless ordinary controls only, not a native GUI/input timing test.
//! Every movement goes through the actual Player collision solver and every
//! mining/place action resolves the actual ordinary production ray from that player.
//! Coordinates are acceptance fixtures only; no production bot or teleport.
use super::dry_grounded;
use crate::{
    BlockAt, Cell, Material, World,
    catalog::{Item, Station, catalog},
    movement::Player,
    normal_crafting::{Crafting, Mouse, Slot},
    slab_practice::Selected,
    survival::{Mining, Survival},
};
use macroquad::prelude::{Vec3, vec3};
use std::collections::{BTreeMap, VecDeque};

const PICKUP_WITNESS_RADIUS: f32 = 3.25;
const LOGS: [Cell; 5] = [[0, 2, 4], [0, 1, 3], [0, 1, 2], [4, 1, 1], [5, 1, 1]];

fn item(key: &str) -> Item {
    catalog().item_from_java(key).unwrap()
}
fn hot(s: &Survival, item: Item) -> usize {
    s.slots
        .iter()
        .position(|v| v.is_some_and(|x| x.item == item))
        .unwrap_or_else(|| {
            panic!(
                "missing earned hotbar item {}",
                catalog().item(item).java_key
            )
        })
}
fn bare(s: &Survival) -> usize {
    s.slots
        .iter()
        .position(Option::is_none)
        .expect("empty hand slot")
}
fn center(c: Cell) -> Vec3 {
    Vec3::from_array(c.map(|v| v as f32 + 0.5))
}
fn feet_at(floor: Cell) -> Vec3 {
    vec3(floor[0] as f32 + 0.5, 1., floor[2] as f32 + 0.5)
}
fn surface_cell(p: &Player) -> Cell {
    let f = p.position();
    [f.x.floor() as i32, 0, f.z.floor() as i32]
}
fn surface_clear(w: &World, c: Cell) -> bool {
    crate::allowed(c)
        && c[1] == 0
        && w.solid(c)
        && w.shape(c).is_some_and(|b| b.endpoints()[1][1] == 1.)
        && !w.solid([c[0], 1, c[2]])
        && !w.solid([c[0], 2, c[2]])
}
fn ray_from(w: &World, eye: Vec3, target: Cell) -> Option<Selected> {
    let dir = center(target) - eye;
    super::ordinary_target(w,eye.to_array().map(f64::from),dir.to_array().map(f64::from))
}

/// The BFS is a test-only route planner over actually open, supported surface
/// cells. Its hypothetical ray is used only to choose a candidate movement
/// route. The subsequent action always uses the actual Player eye.
struct OrdinaryControls {
    player: Player,
    movement_frames: usize,
    mined_cells: Vec<Cell>,
    pick_uses: u16,
}
impl OrdinaryControls {
    fn new(w: &World) -> Self {
        let player = Player::spawn(w);
        assert!(dry_grounded(&player, w));
        Self {
            player,
            movement_frames: 0,
            mined_cells: Vec::new(),
            pick_uses: 0,
        }
    }
    fn walk_to(&mut self, w: &World, goal: Cell, prev: &BTreeMap<Cell, Option<Cell>>) {
        let mut path = vec![goal];
        let mut c = goal;
        while let Some(p) = prev[&c] {
            path.push(p);
            c = p;
        }
        path.reverse();
        assert_eq!(path[0], surface_cell(&self.player));
        for floor in path {
            assert!(surface_clear(w, floor), "blocked planned surface {floor:?}");
            let desired = feet_at(floor);
            for _ in 0..12 {
                let delta = desired - self.player.position();
                let flat = vec3(delta.x, 0., delta.z);
                let distance = flat.length();
                if distance < 0.002 {
                    break;
                }
                let before = self.player.position();
                // Exactly ordinary walk speed via the same collision sweep;
                // dt merely bounds each headless input frame.
                self.player.tick_ordinary(
                    w,
                    flat.normalize(),
                    false,
                    (distance / 4.5).min(0.05),
                );
                self.movement_frames += 1;
                assert!(
                    (self.player.position() - before).length() <= 0.226,
                    "unexpected move jump"
                );
                assert!(dry_grounded(&self.player, w), "walk unexpectedly airborne");
            }
            assert!(
                (self.player.position() - desired).length() < 0.003,
                "actual collision prevented route to {floor:?}"
            );
        }
    }
    fn approach(
        &mut self,
        w: &World,
        target: Cell,
        acceptable: impl Fn(&Selected) -> bool,
        pickup: bool,
    ) -> Selected {
        let start = surface_cell(&self.player);
        assert!(
            surface_clear(w, start),
            "player lost open floor at {start:?}"
        );
        let mut prev = BTreeMap::from([(start, None)]);
        let mut queue = VecDeque::from([start]);
        let mut goal = None;
        while let Some(floor) = queue.pop_front() {
            if floor != [target[0], 0, target[2]] {
                let middle = feet_at(floor);
                let delta = center(target) - middle;
                let towards = vec3(delta.x, 0., delta.z).normalize_or_zero();
                // For a two-deep pit the floor at a cell centre occludes
                // the shaft. Move safely toward its edge, keeping actual
                // body support. Never cast through the supporting floor.
                for amount in [0., 0.2, 0.32] {
                    let feet = middle + towards * amount;
                    if (!pickup || (center(target) - feet).length() <= PICKUP_WITNESS_RADIUS - 0.01)
                        && ray_from(w, feet + Vec3::Y * 1.62, target)
                            .as_ref()
                            .is_some_and(&acceptable)
                    {
                        goal = Some((floor, feet));
                        break;
                    }
                }
                if goal.is_some() {
                    break;
                }
            }
            for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                let next = [floor[0] + dx, 0, floor[2] + dz];
                if !prev.contains_key(&next) && surface_clear(w, next) {
                    prev.insert(next, Some(floor));
                    queue.push_back(next);
                }
            }
        }
        let (goal, desired) =
            goal.unwrap_or_else(|| panic!("no open grounded route and real ray to {target:?}"));
        self.walk_to(w, goal, &prev);
        self.walk_step(w, desired, false);
        let hit = ray_from(w, self.player.eye(), target).expect("real ray after movement");
        assert!(
            acceptable(&hit),
            "planned ray not actual action: target {target:?}, hit {:?}",
            hit.cell
        );
        hit
    }
    fn direct(&mut self, w: &World, target: Cell, pickup: bool) -> Selected {
        self.approach(w, target, |hit| hit.cell == target, pickup)
    }
    fn mine(
        &mut self,
        w: &mut World,
        s: &mut Survival,
        cell: Cell,
        held: Option<Item>,
        expected: Option<Item>,
        ticks: u16,
        wear: u16,
    ) {
        self.direct(w, cell, expected.is_some());
        self.mine_here(w, s, cell, held, expected, ticks, wear);
    }
    fn mine_here(
        &mut self,
        w: &mut World,
        s: &mut Survival,
        cell: Cell,
        held: Option<Item>,
        expected: Option<Item>,
        ticks: u16,
        wear: u16,
    ) {
        self.mine_counted_here(w,s,cell,held,expected.map(|i|(i,1..=1)),ticks,wear);
    }
    /// Count-bearing ore witness reuses all exact ray/timing/grounding,
    /// release, wear and pickup invariants of the preexisting singleton route.
    fn mine_counted_here(
        &mut self,
        w:&mut World,
        s:&mut Survival,
        cell:Cell,
        held:Option<Item>,
        expected:Option<(Item,std::ops::RangeInclusive<u8>)>,
        ticks:u16,
        wear:u16,
    )->u8 {
        self.mine_counted_aimed(w,s,cell,cell,held,expected,ticks,wear)
    }
    /// A player may hit an obstructing block at its edge while aiming toward
    /// ore. Assert the exact controller ray on every tick; no artificial
    /// centre-ray requirement and no direct state edit.
    fn mine_counted_aimed(
        &mut self,w:&mut World,s:&mut Survival,cell:Cell,aim:Cell,
        held:Option<Item>,expected:Option<(Item,std::ops::RangeInclusive<u8>)>,ticks:u16,wear:u16,
    )->u8 {
        if expected.is_some() {
            assert!(
                (center(cell) - self.player.position()).length() <= PICKUP_WITNESS_RADIUS,
                "actual mining position outside pickup radius"
            );
        }
        assert!(
            s.drops.is_empty(),
            "previous drop not collected before mining"
        );
        let slot = held.map_or_else(|| bare(s), |i| hot(s, i));
        let initial_wear = held.map(|_| s.slots[slot].unwrap().wear);
        let before = expected.as_ref().map(|(i,_)| s.count(*i));
        let mut final_result = Mining::Idle;
        for n in 1..=ticks {
            let hit = ray_from(w, self.player.eye(), aim).expect("actual mining ray");
            assert_eq!(hit.cell, cell, "intervening geometry blocked mining");
            assert!(
                dry_grounded(&self.player, w),
                "ordinary mining not grounded"
            );
            let result = s.mine_with_grounded(w, Some(hit.cell), true, slot, 1, true);
            if n < ticks {
                assert_eq!(
                    result,
                    Mining::Progress(n, ticks),
                    "first divergent mining tick at {cell:?}"
                );
                assert!(s.drops.is_empty());
                assert!(w.solid(cell));
            } else {
                final_result = result;
            }
        }
        assert_eq!(
            final_result,
            Mining::Broken,
            "real LMB did not break {cell:?}"
        );
        assert!(!w.solid(cell));
        assert_eq!(
            s.mine_with_grounded(w, None, false, slot, 0, true),
            Mining::Idle
        );
        if let Some(old) = initial_wear {
            assert_eq!(s.slots[slot].unwrap().wear, old + wear);
        } else {
            assert_eq!(wear, 0);
        }
        if held == Some(Item::WoodenPickaxe) {
            self.pick_uses += wear;
        }
        let actual=match expected {
            Some((i,range)) => {
                assert_eq!(s.drops.len(), 1);
                assert_eq!((s.drops[0].cell,s.drops[0].item),(cell,i));
                let count=s.drops[0].count;
                assert!(range.contains(&count),"actual drop count {count} outside {range:?}");
                assert_eq!(s.count(i),before.unwrap());
                // The existing one-item route still enforces the exact 1..=1
                // result. New counts must also survive the same pickup gate.
                assert_eq!(s.pickup(self.player.position().to_array(),10),u16::from(count),
                    "actual position cannot pick up {cell:?}");
                assert_eq!(s.count(i),before.unwrap()+u16::from(count));
                count
            }
            None => {assert!(s.drops.is_empty());0},
        };
        assert!(s.drops.is_empty());
        self.mined_cells.push(cell);
        actual
    }
    fn place_on_top(&mut self, w: &mut World, s: &mut Survival, anchor: Cell, item: Item) -> Cell {
        let hit = self.approach(
            w,
            anchor,
            |hit| hit.cell == anchor && hit.hit.face.is_some_and(|f| f.axis == 1 && f.positive),
            false,
        );
        assert_eq!(ray_from(w, self.player.eye(), anchor).unwrap().cell, anchor);
        let face = hit.hit.face.unwrap();
        let mut at = hit.cell;
        at[face.axis] += if face.positive { 1 } else { -1 };
        assert_eq!(at, [anchor[0], anchor[1] + 1, anchor[2]]);
        assert!(
            self.player.can_place(at),
            "RMB cannot intersect player's body"
        );
        assert!(!w.solid(at));
        let before = s.count(item);
        assert!(s.place_against(w, at, hit.cell, hot(s, item)));
        assert_eq!(s.count(item), before - 1);
        at
    }
    fn walk_surface(&mut self, w: &World, goal: Cell) {
        let start = surface_cell(&self.player);
        let mut prev = BTreeMap::from([(start, None)]);
        let mut q = VecDeque::from([start]);
        while let Some(c) = q.pop_front() {
            if c == goal {
                self.walk_to(w, goal, &prev);
                return;
            }
            for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                let next = [c[0] + dx, 0, c[2] + dz];
                if !prev.contains_key(&next) && surface_clear(w, next) {
                    prev.insert(next, Some(c));
                    q.push_back(next);
                }
            }
        }
        panic!("no actual supported surface route to {goal:?}")
    }
    /// One actual ordinary movement transition between adjacent stair/tunnel
    /// cell centres. Physics may fall/jump; never sets player coordinates.
    fn walk_step(&mut self, w: &World, desired: Vec3, jump: bool) {
        assert!(dry_grounded(&self.player, w));
        for n in 0..100 {
            let from = self.player.position();
            let delta = desired - from;
            let flat = vec3(delta.x, 0., delta.z);
            let dist = flat.length();
            if dist < 0.003 && delta.y.abs() < 0.004 && dry_grounded(&self.player, w) {
                return;
            }
            let step = if dist > 0.003 {
                (dist / 4.5).min(0.05)
            } else {
                0.05
            };
            let dir = if dist > 0.003 {
                flat.normalize()
            } else {
                Vec3::ZERO
            };
            self.player
                .tick_ordinary(w, dir, jump && n == 0, step);
            self.movement_frames += 1;
            assert!(self.player.position().is_finite());
            assert!(
                (self.player.position() - from).length() < 0.75,
                "unexpected movement discontinuity"
            );
        }
        panic!(
            "actual collision/jump path did not reach {desired:?}, at {:?}",
            self.player.position()
        )
    }
    fn workbench(&mut self, w: &World, bench: Cell) {
        self.direct(w, bench, false);
        assert_eq!(w.material(bench), Some(Material::CraftingTable));
        // Normal app opens the Workbench controller only on this actual ray.
    }
}
fn craft(
    s: &mut Survival,
    station: Station,
    ingredients: &[(Item, &[usize])],
    out: Item,
    amount: u8,
) {
    let before = s.count(out);
    let mut editor = Crafting::new(s, station);
    for &(ingredient, positions) in ingredients {
        let from = editor
            .hot
            .iter()
            .position(|v| v.is_some_and(|x| x.item == ingredient))
            .expect("earned ingredient");
        editor.click(Slot::Hot(from), Mouse::Left).unwrap();
        for &position in positions {
            editor
                .click(Slot::Ingredient(position), Mouse::Right)
                .unwrap();
        }
        if editor.cursor().is_some() {
            editor.click(Slot::Hot(from), Mouse::Left).unwrap();
        }
    }
    let product = editor.preview().expect("expected actual controller recipe");
    assert_eq!(
        (product.item, product.count, product.wear),
        (out, amount, 0)
    );
    editor.click(Slot::Output, Mouse::Left).unwrap();
    editor.close(s).unwrap();
    assert_eq!(s.count(out), before + u16::from(amount));
}
fn bootstrap(w: &mut World, s: &mut Survival, ctl: &mut OrdinaryControls) -> Cell {
    assert!(s.slots.iter().all(Option::is_none) && s.storage.iter().all(Option::is_none));
    assert!(s.drops.is_empty());
    let ticks = catalog()
        .state(Material::Wood.catalog_id(), "default")
        .unwrap()
        .hand_ticks;
    for c in LOGS {
        assert_eq!(w.material(c), Some(Material::Wood));
        ctl.mine(w, s, c, None, Some(Item::Log), ticks, 0);
    }
    assert_eq!(s.count(Item::Log), 5);
    for _ in 0..5 {
        craft(s, Station::Hands, &[(Item::Log, &[0])], Item::Planks, 4);
    }
    assert_eq!(s.count(Item::Log), 0);
    assert_eq!(s.count(Item::Planks), 20);
    craft(
        s,
        Station::Hands,
        &[(Item::Planks, &[0, 1, 3, 4])],
        Item::Workbench,
        1,
    );
    craft(
        s,
        Station::Hands,
        &[(Item::Planks, &[0, 3])],
        Item::Stick,
        4,
    );
    let bench = ctl.place_on_top(w, s, [1, 0, 5], Item::Workbench);
    ctl.workbench(w, bench);
    craft(
        s,
        Station::Workbench,
        &[(Item::Planks, &[0, 1, 2]), (Item::Stick, &[4, 7])],
        Item::WoodenPickaxe,
        1,
    );
    assert_eq!(s.count(Item::Log), 0);
    assert_eq!(s.count(Item::Planks), 11);
    assert_eq!(s.count(Item::Stick), 2);
    assert_eq!(s.count(Item::Workbench), 0);
    assert_eq!(s.slots[hot(s, Item::WoodenPickaxe)].unwrap().wear, 0);
    assert!(ctl.movement_frames > 0);
    bench
}
#[test]
fn fresh_ordinary_controls_bootstrap_from_spawn() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("survival.json");
    let (mut w, mut s) = Survival::open(&p).unwrap();
    let mut ctl = OrdinaryControls::new(&w);
    let bench = bootstrap(&mut w, &mut s, &mut ctl);
    assert_eq!(bench, [1, 1, 5]);
    assert_eq!(ctl.mined_cells, LOGS);
    assert_eq!(ctl.pick_uses, 0);
    eprintln!(
        "headless ordinary bootstrap: 5 actual logs, {} collision-sweep frames, workbench {bench:?}, wooden pick wear0",
        ctl.movement_frames
    );
}

impl OrdinaryControls {
    fn cover(&mut self, w: &mut World, s: &mut Survival, cell: Cell) {
        if w.solid(cell) {
            self.direct(w, cell, true);
            self.cover_here(w, s, cell);
        }
    }
    fn cover_here(&mut self, w: &mut World, s: &mut Survival, cell: Cell) {
        match w.block_at(cell) {
            None => {}
            Some(BlockAt::Legacy(Material::Grass | Material::Dirt)) => {
                let kind = w.material(cell).unwrap();
                let plan=crate::ordinary_surface264::plan(kind,None).unwrap();
                assert!(w.ore_geology&&plan.can_harvest);
                self.mine_here(w, s, cell, None, Some(item("minecraft:dirt")), plan.ticks.try_into().unwrap(), 0);
            }
            Some(BlockAt::Legacy(Material::Stone)) => {
                let ticks = catalog()
                    .state(Material::Stone.catalog_id(), "default")
                    .unwrap()
                    .pick_ticks;
                self.mine_here(
                    w,
                    s,
                    cell,
                    Some(Item::WoodenPickaxe),
                    Some(Item::Cobblestone),
                    ticks,
                    1,
                );
            }
            Some(BlockAt::Shared(c)) => {
                self.mine_shared_rock_here(w, s, cell, c.java_key());
            }
            _ => panic!("unsupported excavation cover at {cell:?}; no artificial removal"),
        }
    }
    fn mine_shared_rock(&mut self, w: &mut World, s: &mut Survival, cell: Cell, key: &str) {
        self.direct(w, cell, true);
        self.mine_shared_rock_here(w, s, cell, key);
    }
    fn mine_shared_rock_here(&mut self, w: &mut World, s: &mut Survival, cell: Cell, key: &str) {
        assert!(matches!(w.block_at(cell),Some(BlockAt::Shared(c)) if c.java_key()==key));
        let wear = s.slots[hot(s, Item::WoodenPickaxe)].unwrap().wear;
        let p = crate::harvest264::dry_plan(key, Some("minecraft:wooden_pickaxe"), wear).unwrap();
        assert!(p.can_harvest);
        assert_eq!(p.wear, 1);
        self.mine_here(
            w,
            s,
            cell,
            Some(Item::WoodenPickaxe),
            Some(item(key)),
            p.ticks.try_into().unwrap(),
            1,
        );
    }
    fn mine_generated_rock(&mut self, w: &mut World, s: &mut Survival, cell: Cell, key: &str) {
        assert!(
            (-2..=-1).contains(&cell[1]),
            "shallow surface-controlled witness only"
        );
        assert!(matches!(w.block_at(cell),Some(BlockAt::Shared(c)) if c.java_key()==key));
        for y in (cell[1] + 1..=0).rev() {
            self.cover(w, s, [cell[0], y, cell[2]]);
        }
        let p = crate::harvest264::dry_plan(
            key,
            Some("minecraft:wooden_pickaxe"),
            s.slots[hot(s, Item::WoodenPickaxe)].unwrap().wear,
        )
        .unwrap();
        assert_eq!((p.ticks, p.wear, p.can_harvest), (23, 1, true));
        self.mine_shared_rock(w, s, cell, key);
    }
}

// These are a small acceptance selection from the pinned donor mask. They
// are test assertions, not a production ore finder or generator override.
const GRANITE: [Cell; 4] = [[-12, -2, 9], [-12, -2, 10], [-13, -2, 8], [-13, -2, 9]];
const DIORITE: [Cell; 4] = [[6, -1, -7], [4, -1, -8], [7, -1, -7], [5, -1, -8]];
const ANDESITE: [Cell; 4] = [[-2, -9, 12], [-2, -9, 13], [-3, -9, 13], [-2, -9, 14]];
fn deep_andesite(ctl: &mut OrdinaryControls, w: &mut World, s: &mut Survival) {
    // Surface to underground, eight ordinary descending steps along x=-1.
    // The full generator has no pre-dug shaft. We clear the actual overhead,
    // body and next step's foot cells before walking; leave its support.
    ctl.walk_surface(w, [-1, 0, 4]);
    for z in 5..=12 {
        let h = 1 - (z - 5);
        for y in (h - 1..=h + 1).rev() {
            ctl.cover_here(w, s, [-1, y, z]);
        }
        assert!(w.solid([-1, h - 2, z]), "stair support missing at z={z}");
        ctl.walk_step(w, vec3(-0.5, (h - 1) as f32, z as f32 + 0.5), false);
    }
    for z in 12..=14 {
        if z > 12 {
            for y in [-6, -7] {
                ctl.cover_here(w, s, [-1, y, z]);
            }
            assert!(w.solid([-1, -8, z]));
            ctl.walk_step(w, vec3(-0.5, -7., z as f32 + 0.5), false);
        }
        // Dig the adjacent vertical exposure, not from across an opaque
        // wall; every cover and ore break uses the current player's ray.
        for cell in ANDESITE.into_iter().filter(|c| c[2] == z) {
            assert!(
                matches!(w.block_at(cell),Some(BlockAt::Shared(c)) if c.java_key()=="minecraft:andesite")
            );
            for y in (cell[1] + 1..=-6).rev() {
                ctl.cover_here(w, s, [cell[0], y, cell[2]]);
            }
            ctl.mine_shared_rock_here(w, s, cell, "minecraft:andesite");
        }
    }
    // Real jumps back up the same carved staircase. No reset/teleport.
    for z in (12..=13).rev() {
        ctl.walk_step(w, vec3(-0.5, -7., z as f32 + 0.5), false);
    }
    for z in (4..=11).rev() {
        let h = 1 - (z - 4);
        ctl.walk_step(w, vec3(-0.5, h as f32, z as f32 + 0.5), true);
    }
    assert!(dry_grounded(&ctl.player, w));
    assert_eq!(surface_cell(&ctl.player), [-1, 0, 4]);
    assert!((ctl.player.position().y - 1.).abs() < 0.004);
}

#[test]
fn fresh_generated_rocks_polish_place_mine_pickup_two_reopens() {
    // Exact 26.4 normalized recipes independently checked from pinned
    // raw mcmeta 71611968: 2x2 identical raw rock -> 4 polished, plain.
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("survival.json");
    // Preserve the exact historical v15 writer and physical route when the
    // default new-world constructor moves to a later format.
    let (frozen,legacy)=Survival::new_ordinary_v15().unwrap();
    legacy.save(&frozen,&path).unwrap();
    let initial = std::fs::read(&path).unwrap();
    let header: serde_json::Value = serde_json::from_slice(&initial).unwrap();
    assert_eq!(header["version"], 15);
    assert_eq!(header["world"]["version"], 12);
    assert_eq!(
        header["world"]["survival_format"],
        "atomic-survival-geology-v15-u5-u6-seed42"
    );
    let (mut w, mut s) = Survival::open(&path).unwrap();
    assert_eq!(w.cells().filter(|&cell| (-32..0).contains(&cell[1]) && matches!(w.block_at(cell),Some(BlockAt::Shared(c)) if c.java_key()=="minecraft:granite")).count(),828);
    assert_eq!(w.cells().filter(|&cell| (-32..0).contains(&cell[1]) && matches!(w.block_at(cell),Some(BlockAt::Shared(c)) if c.java_key()=="minecraft:diorite")).count(),667);
    assert_eq!(w.cells().filter(|&cell| (-32..0).contains(&cell[1]) && matches!(w.block_at(cell),Some(BlockAt::Shared(c)) if c.java_key()=="minecraft:andesite")).count(),380);
    let mut ctl = OrdinaryControls::new(&w);
    let bench = bootstrap(&mut w, &mut s, &mut ctl);
    let families = [
        ("minecraft:granite", "minecraft:polished_granite"),
        ("minecraft:diorite", "minecraft:polished_diorite"),
        ("minecraft:andesite", "minecraft:polished_andesite"),
    ];
    let anchors = [[0, 0, 7], [1, 0, 7], [2, 0, 7]];
    let targets = [GRANITE, DIORITE, ANDESITE];
    for ((key, _), cells) in families.into_iter().zip(targets) {
        assert_eq!(s.count(item(key)), 0);
        for cell in cells {
            assert!(
                matches!(w.block_at(cell),Some(BlockAt::Shared(c)) if c.java_key()==key),
                "missing fresh generated {key} at {cell:?}"
            );
        }
        eprintln!("headless fresh generated {key} exact selected cells {cells:?}");
    }
    let mut expected_raw = [0u16; 3];
    for ((key, _), cells) in families.into_iter().take(2).zip(targets) {
        for cell in cells {
            ctl.mine_generated_rock(&mut w, &mut s, cell, key);
        }
        assert!(s.count(item(key)) >= 4);
    }
    deep_andesite(&mut ctl, &mut w, &mut s);
    // Exact seed-specific physical excavation inventory; one andesite is
    // legitimately above the fourth target, so five are earned, not four.
    assert_eq!(s.count(item("minecraft:granite")), 4);
    assert_eq!(s.count(item("minecraft:diorite")), 4);
    assert_eq!(s.count(item("minecraft:andesite")), 5);
    assert_eq!(s.count(Item::Cobblestone), 37);
    assert_eq!(ctl.pick_uses, 50);
    assert_eq!(ctl.mined_cells.len(), 66);

    // A real hole in a 2x2 polishing grid must not consume any material.
    let wrong = item(families[0].0);
    let before = s.count(wrong);
    let mut editor = Crafting::new(&s, Station::Hands);
    let slot = editor
        .hot
        .iter()
        .position(|v| v.is_some_and(|x| x.item == wrong))
        .unwrap();
    editor.click(Slot::Hot(slot), Mouse::Left).unwrap();
    for i in [0, 1, 3] {
        editor.click(Slot::Ingredient(i), Mouse::Right).unwrap();
    }
    if editor.cursor().is_some() {
        editor.click(Slot::Hot(slot), Mouse::Left).unwrap();
    }
    assert!(editor.preview().is_none());
    assert!(editor.click(Slot::Output, Mouse::Left).is_err());
    editor.close(&mut s).unwrap();
    assert_eq!(s.count(wrong), before);
    for (i, (key, out)) in families.into_iter().enumerate() {
        let raw = item(key);
        let polished = item(out);
        let before = s.count(raw);
        assert_eq!(s.count(polished), 0);
        let station = if i == 1 {
            ctl.workbench(&w, bench);
            Station::Workbench
        } else {
            Station::Hands
        };
        craft(&mut s, station, &[(raw, &[0, 1, 3, 4])], polished, 4);
        expected_raw[i] = before - 4;
        assert_eq!(s.count(raw), expected_raw[i]);
    }
    let mut placed = [[0; 3]; 3];
    for (i, (_, out)) in families.into_iter().enumerate() {
        placed[i] = ctl.place_on_top(&mut w, &mut s, anchors[i], item(out));
        assert!(matches!(w.block_at(placed[i]),Some(BlockAt::Shared(c)) if c.java_key()==out));
        assert_eq!(s.count(item(out)), 3);
    }
    let initial_uses = ctl.pick_uses;
    assert_eq!(
        s.slots[hot(&s, Item::WoodenPickaxe)].unwrap().wear,
        initial_uses
    );
    let trace = ctl.mined_cells.clone();
    let travel_frames = ctl.movement_frames;
    assert_eq!(expected_raw, [0, 0, 1]);
    s.save(&w, &path).unwrap();
    let placed_bytes = std::fs::read(&path).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&placed_bytes).unwrap();
    assert_eq!(doc["version"], 15);
    assert_eq!(doc["world"]["version"], 12);
    assert_eq!(
        doc["world"]["survival_format"],
        "atomic-survival-geology-v15-u5-u6-seed42"
    );
    let (mut w, mut s) = Survival::open(&path).unwrap();
    assert!(
        trace.iter().all(|&c| !w.solid(c)),
        "fresh generator regenerated excavated cells"
    );
    s.save(&w, &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), placed_bytes);
    let mut ctl = OrdinaryControls::new(&w);
    for (i, (key, out)) in families.into_iter().enumerate() {
        assert_eq!(s.count(item(key)), expected_raw[i]);
        assert_eq!(s.count(item(out)), 3);
        assert!(matches!(w.block_at(placed[i]),Some(BlockAt::Shared(c)) if c.java_key()==out));
        ctl.mine_shared_rock(&mut w, &mut s, placed[i], out);
        assert_eq!(s.count(item(out)), 4);
    }
    assert_eq!(ctl.pick_uses, 3);
    assert_eq!(
        s.slots[hot(&s, Item::WoodenPickaxe)].unwrap().wear,
        initial_uses + 3
    );
    s.save(&w, &path).unwrap();
    let done = std::fs::read(&path).unwrap();
    for _ in 0..2 {
        let (w, s) = Survival::open(&path).unwrap();
        assert_eq!(
            s.slots[hot(&s, Item::WoodenPickaxe)].unwrap().wear,
            initial_uses + 3
        );
        assert!(s.drops.is_empty());
        assert!(
            trace.iter().all(|&c| !w.solid(c)),
            "reopened world regenerated mined cells"
        );
        assert_eq!(s.count(Item::Cobblestone), 37);
        for (i, (raw, out)) in families.into_iter().enumerate() {
            assert_eq!(s.count(item(raw)), expected_raw[i]);
            assert_eq!(s.count(item(out)), 4);
            assert!(!w.solid(placed[i]));
        }
        s.save(&w, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), done);
    }
    eprintln!(
        "fresh headless physical rock route: mined {trace:?}; exact pick wear {initial_uses}+3; remaining raw {expected_raw:?}; placed/picked {placed:?}; completed two byte-identical reopens; collision-sweep frames {travel_frames}+{}",
        ctl.movement_frames
    );
}

#[path = "fresh_geo_ore_route_tests.rs"]
mod fresh_geo_ore_route_tests;
