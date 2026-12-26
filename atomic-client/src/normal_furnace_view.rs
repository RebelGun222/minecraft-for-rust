//! Normal mouse-driven furnace inventory: staged transactions, authoritative ticking state.
use super::{GpuArt, Mesh, draw_stack};
use crate::{
    Cell,
    catalog::catalog,
    normal_crafting::{Mouse, capacity, click_stack, fit, matches_stack},
    survival::{Stack, Survival},
    thermal264::{Slot as ThermalSlot, Stack as ThermalStack},
};
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Slot {
    Hot(usize),
    Bag(usize),
    Input,
    Fuel,
    Output,
}
impl Slot {
    fn thermal(self) -> Option<ThermalSlot> {
        match self {
            Self::Input => Some(ThermalSlot::Input),
            Self::Fuel => Some(ThermalSlot::Fuel),
            Self::Output => Some(ThermalSlot::Output),
            _ => None,
        }
    }
}

pub(super) struct Layout {
    pub panel: Rect,
    pub scale: f32,
}
impl Layout {
    pub fn new(w: f32, h: f32) -> Self {
        let scale = ((w - 14.) / 320.).min((h - 14.) / 232.).clamp(0.01, 2.);
        Self {
            panel: Rect::new(
                (w - 320. * scale) / 2.,
                (h - 232. * scale) / 2.,
                320. * scale,
                232. * scale,
            ),
            scale,
        }
    }
    fn rect(&self, x: f32, y: f32) -> Rect {
        Rect::new(
            self.panel.x + x * self.scale,
            self.panel.y + y * self.scale,
            24. * self.scale,
            24. * self.scale,
        )
    }
    pub fn slots(&self) -> Vec<(Slot, Rect)> {
        [
            (Slot::Input, self.rect(93., 29.)),
            (Slot::Fuel, self.rect(93., 81.)),
            (Slot::Output, self.rect(203., 55.)),
        ]
        .into_iter()
        .chain((0..27).map(|i| {
            (
                Slot::Bag(i),
                self.rect(29. + (i % 9) as f32 * 29., 118. + (i / 9) as f32 * 26.),
            )
        }))
        .chain((0..9).map(|i| (Slot::Hot(i), self.rect(29. + i as f32 * 29., 204.))))
        .collect()
    }
    pub fn target(&self, p: Vec2) -> Option<Slot> {
        self.slots()
            .into_iter()
            .find(|(_, r)| r.contains(p))
            .map(|(slot, _)| slot)
    }
}

fn from_thermal(s: &ThermalStack) -> Result<Stack, String> {
    let item = catalog()
        .item_from_java(&s.item)
        .ok_or("Unknown furnace item")?;
    let count = u8::try_from(s.count).map_err(|_| "Invalid furnace stack")?;
    if count == 0 || count > capacity(item) {
        return Err("Invalid furnace stack".into());
    }
    Ok(Stack {
        item,
        count,
        wear: s.wear,
    })
}
fn to_thermal(s: Stack) -> ThermalStack {
    ThermalStack {
        item: catalog().item(s.item).java_key.clone(),
        count: u16::from(s.count),
        wear: s.wear,
    }
}

pub(super) struct Editor {
    cell: Cell,
    carried: Option<Stack>,
}
impl Editor {
    pub fn new(cell: Cell) -> Self {
        Self {
            cell,
            carried: None,
        }
    }
    pub fn cursor(&self) -> Option<Stack> {
        self.carried
    }
    pub fn stack(&self, state: &Survival, slot: Slot) -> Option<Stack> {
        match slot {
            Slot::Hot(i) => state.slots.get(i).copied().flatten(),
            Slot::Bag(i) => state.storage.get(i).copied().flatten(),
            _ => state
                .thermal
                .get(&self.cell)?
                .stack(slot.thermal()?)
                .and_then(|s| from_thermal(s).ok()),
        }
    }
    pub fn click(&mut self, state: &mut Survival, slot: Slot, button: Mouse) -> Result<(), String> {
        self.click_with_roll(state, slot, button, || {
            (macroquad::rand::rand() >> 8) as f32 / 16_777_216.0
        })
    }
    fn click_with_roll(
        &mut self,
        state: &mut Survival,
        slot: Slot,
        button: Mouse,
        mut roll: impl FnMut() -> f32,
    ) -> Result<(), String> {
        let mut xp = state.experience_total;
        let mut hot = state.slots;
        let mut bag = state.storage;
        let mut carry = self.carried;
        let mut f = state
            .thermal
            .get(&self.cell)
            .ok_or("Furnace missing")?
            .clone();
        match slot {
            Slot::Hot(i) => click_stack(
                &mut carry,
                hot.get_mut(i).ok_or("Invalid hotbar slot")?,
                button,
            ),
            Slot::Bag(i) => click_stack(
                &mut carry,
                bag.get_mut(i).ok_or("Invalid inventory slot")?,
                button,
            ),
            _ => {
                let t = slot.thermal().expect("furnace slot");
                let stored = f.stack(t).map(from_thermal).transpose()?;
                if slot == Slot::Output {
                    let Some(old) = stored else {
                        if carry.is_some() {
                            return Err("Output is extraction only".into());
                        }
                        return Ok(());
                    };
                    let room = match carry {
                        None => capacity(old.item),
                        Some(c) if matches_stack(c, old) => {
                            capacity(c.item).saturating_sub(c.count)
                        }
                        _ => 0,
                    };
                    let wanted = if button == Mouse::Right {
                        if carry.is_none() {
                            old.count.div_ceil(2)
                        } else {
                            1
                        }
                    } else {
                        old.count
                    };
                    let n = wanted.min(room);
                    if n == 0 {
                        return Err("Output does not fit the cursor".into());
                    }
                    let prospective = Stack {
                        count: carry.map_or(0, |c| c.count) + n,
                        ..old
                    };
                    let (mut h, mut b) = (hot, bag);
                    if !fit(&mut h, &mut b, prospective) {
                        return Err("Free inventory space first".into());
                    }
                    let reward = f.take(t, u16::from(n), &mut roll)?;
                    let taken = reward.stack.ok_or("Empty output")?;
                    for award in reward.xp_awards {
                        xp = xp
                            .checked_add(u64::from(award))
                            .ok_or("XP counter overflow")?;
                    }
                    let taken = from_thermal(&taken)?;
                    carry = Some(Stack {
                        count: carry.map_or(0, |c| c.count) + taken.count,
                        ..taken
                    });
                } else {
                    match (carry, stored) {
                        (None, Some(old)) => {
                            let n = if button == Mouse::Right {
                                old.count.div_ceil(2)
                            } else {
                                old.count
                            };
                            carry = f
                                .take_automation(t, u16::from(n))?
                                .as_ref()
                                .map(from_thermal)
                                .transpose()?;
                        }
                        (Some(c), old)
                            if old.is_none() || old.is_some_and(|o| matches_stack(c, o)) =>
                        {
                            let n = if button == Mouse::Right { 1 } else { c.count };
                            let left = f.insert(t, to_thermal(Stack { count: n, ..c }))?;
                            let moved =
                                n - u8::try_from(left).map_err(|_| "Invalid furnace remainder")?;
                            if moved == 0 {
                                return Err("Item is not accepted or furnace slot is full".into());
                            }
                            carry = (c.count > moved).then_some(Stack {
                                count: c.count - moved,
                                ..c
                            });
                        }
                        (Some(c), Some(old)) if button == Mouse::Left => {
                            f.take_automation(t, u16::from(old.count))?;
                            if f.insert(t, to_thermal(c))? != 0 {
                                return Err("Item cannot replace furnace slot".into());
                            }
                            carry = Some(old);
                        }
                        _ => {}
                    }
                }
            }
        }
        // Guarantee that closing can always return the cursor; never accept an action which
        // leaves somebody's inventory items stranded outside the slots.
        let (mut h, mut b) = (hot, bag);
        if carry.is_some_and(|s| !fit(&mut h, &mut b, s)) {
            return Err("Free inventory space first".into());
        }
        state.slots = hot;
        state.storage = bag;
        state.experience_total = xp;
        state.thermal.insert(self.cell, f);
        self.carried = carry;
        Ok(())
    }
    pub fn close(&mut self, state: &mut Survival) -> Result<(), String> {
        if let Some(c) = self.carried {
            let (mut h, mut b) = (state.slots, state.storage);
            if !fit(&mut h, &mut b, c) {
                return Err("Free inventory space before closing".into());
            }
            state.slots = h;
            state.storage = b;
            self.carried = None;
        }
        Ok(())
    }
    pub fn draw(
        &mut self,
        state: &mut Survival,
        pointer: Vec2,
        available: bool,
        textures: &GpuArt,
        icon: &mut Mesh,
        message: &mut String,
        russian:bool,
        font:Option<&Font>,
        probe:bool,
    ) -> Option<serde_json::Value> {
        let l = Layout::new(screen_width(), screen_height());
        let k = l.scale;
        let mut receipt=probe.then(||crate::container_probe264::Frame::new("furnace","survival",russian));
        if available && let Some(slot) = l.target(pointer) {
            let button = if is_mouse_button_pressed(MouseButton::Left) {
                Some(Mouse::Left)
            } else if is_mouse_button_pressed(MouseButton::Right) {
                Some(Mouse::Right)
            } else {
                None
            };
            if let Some(button) = button {
                match self.click(state, slot, button) {
                    Ok(()) => message.clear(),
                    Err(e) => *message = e,
                }
            }
        }
        let p = l.panel;
        draw_rectangle(p.x, p.y, p.w, p.h, Color::from_rgba(29, 31, 42, 247));
        let caption = state.thermal.get(&self.cell).map_or(
            if russian{"Печь"}else{"Furnace"}, |f| match (f.station(),russian) {
                (crate::thermal264::Station::Furnace,true)=>"Печь",
                (crate::thermal264::Station::Furnace,false)=>"Furnace",
                (crate::thermal264::Station::Smoker,true)=>"Коптильня",
                (crate::thermal264::Station::Smoker,false)=>"Smoker",
                (crate::thermal264::Station::BlastFurnace,true)=>"Плавильная печь",
                (crate::thermal264::Station::BlastFurnace,false)=>"Blast Furnace",
            });
        draw_text_ex(caption,p.x+14.*k,p.y+19.*k,TextParams{font,font_size:(17.*k).round().max(1.) as u16,color:WHITE,..Default::default()});
        if let Some(f) = state.thermal.get(&self.cell) {
            // Real existing burn/cooking clocks are now graphical progress,
            // not service tick counts or a global XP counter.
            let frac=|n:u32,d:u32| if d==0 {0.} else {(n as f32/d as f32).clamp(0.,1.)};
            let burn=frac(u32::from(f.burn()),u32::from(f.burn_total()));
            let cook=frac(u32::from(f.cooking()),u32::from(f.cooking_total()));
            for (x,y,w,amount,color) in [(105.,55.,25.,burn,Color::from_rgba(238,159,75,255)),(132.,65.,61.,cook,Color::from_rgba(204,183,234,255))]{
                draw_rectangle(p.x+x*k,p.y+y*k,w*k,5.*k,Color::from_rgba(11,12,18,230));
                draw_rectangle(p.x+x*k,p.y+y*k,w*k*amount,5.*k,color);
            }
            let tip=p.point()+vec2(192.,67.)*k;
            draw_triangle(tip,tip+vec2(-7.,5.)*k,tip+vec2(-7.,-5.)*k,WHITE);
        }
        for (slot, r) in l.slots() {
            draw_rectangle(
                r.x,
                r.y,
                r.w,
                r.h,
                if r.contains(pointer) {
                    Color::from_rgba(83, 87, 107, 255)
                } else {
                    Color::from_rgba(54, 58, 77, 255)
                },
            );
            draw_rectangle_lines(r.x, r.y, r.w, r.h, k, Color::from_rgba(116, 119, 135, 255));
            if let Some(f)=receipt.as_mut(){
                let (rank,index,family,label)=match slot{
                    Slot::Hot(i)=>(0,Some(i),"hot","Hotbar slots"),
                    Slot::Bag(i)=>(1,Some(i),"bag","Inventory slots"),
                    Slot::Input=>(2,None,"input","Smelting input"),
                    Slot::Fuel=>(3,None,"fuel","Fuel"),
                    Slot::Output=>(4,None,"output","Smelting result"),
                };
                f.slot(rank,index,family,label,r,"",false);
            }
            if let Some(stack) = self.stack(state, slot) {
                draw_stack(stack, r.center(), 18. * k, textures, icon);
                if r.contains(pointer) {
                    draw_text(
                        stack.item.label(),
                        p.x + 14. * k,
                        p.y + 113. * k,
                        12. * k,
                        WHITE,
                    );
                }
            }
        }
        if !message.is_empty() {
            draw_text(message, p.x + 14. * k, p.y + 113. * k, 12. * k, LIGHTGRAY);
        }
        if let Some(stack) = self.cursor() {
            draw_stack(
                stack,
                pointer + Vec2::splat(8. * k),
                19. * k,
                textures,
                icon,
            );
        }
        receipt.map(|f|f.finish())
    }
}

#[allow(dead_code)]
mod replay {
    macro_rules! check {
        ($expr:expr) => {
            if !$expr {
                return Err(format!("Ordinary furnace replay: {}", stringify!($expr)).into());
            }
        };
    }
    macro_rules! check_eq {
        ($a:expr,$b:expr) => {{
            let (a, b) = (&$a, &$b);
            if a != b {
                return Err(format!(
                    "Ordinary furnace replay: {} = {:?}, expected {:?}",
                    stringify!($a),
                    a,
                    b
                )
                .into());
            }
        }};
    }
    use super::*;
    use crate::{
        Material,
        catalog::Item,
        normal_crafting::{Crafting, Slot as CraftSlot},
        survival::{Mining, Station},
    };
    fn hot(s: &Survival, item: Item) -> Result<usize, crate::Failure> {
        s.slots
            .iter()
            .position(|v| v.is_some_and(|x| x.item == item))
            .ok_or_else(|| format!("Replay hotbar lacks {}", item.label()).into())
    }
    fn craft(
        s: &mut Survival,
        station: Station,
        ingredients: &[(Item, &[usize])],
        out: Item,
    ) -> Result<(), crate::Failure> {
        let mut editor = Crafting::new(s, station);
        for (item, positions) in ingredients {
            let from = editor
                .hot
                .iter()
                .position(|v| v.is_some_and(|x| x.item == *item))
                .ok_or("Replay ingredient missing")?;
            editor.click(CraftSlot::Hot(from), Mouse::Left)?;
            for cell in *positions {
                editor.click(CraftSlot::Ingredient(*cell), Mouse::Right)?;
            }
            if editor.cursor().is_some() {
                editor.click(CraftSlot::Hot(from), Mouse::Left)?;
            }
        }
        check_eq!(editor.preview().ok_or("Replay preview missing")?.item, out);
        editor.click(CraftSlot::Output, Mouse::Left)?;
        editor.close(s)?;
        Ok(())
    }
    pub(crate) fn ordinary_furnace_replay(root: &std::path::Path) -> Result<(), crate::Failure> {
        let d = tempfile::tempdir_in(root)?;
        let path = d.path().join("survival.json");
        Survival::new().save(&Survival::starter_world(), &path)?;
        let (mut w, mut s) = Survival::open(&path)?;
        s.save(&w, &path)?;
        let old = std::fs::read(&path)?;
        // Mine and pick up actual terrain, never inject items in the main loop.
        for cell in [[0, 2, 4], [0, 1, 3], [0, 1, 2], [4, 1, 1]] {
            check_eq!(
                s.mine(&mut w, Some(cell), true, 8, u16::MAX),
                Mining::Broken
            );
            check_eq!(s.pickup(cell.map(|n| n as f32 + 0.5), 10), 1);
        }
        for _ in 0..3 {
            craft(&mut s, Station::Hands, &[(Item::Log, &[0])], Item::Planks)?;
        }
        craft(
            &mut s,
            Station::Hands,
            &[(Item::Planks, &[0, 1, 3, 4])],
            Item::Workbench,
        )?;
        craft(
            &mut s,
            Station::Hands,
            &[(Item::Planks, &[0, 3])],
            Item::Stick,
        )?;
        let bench = [0, 1, 5];
        check!(s.place_against(&mut w, bench, [0, 0, 5], hot(&s, Item::Workbench)?));
        check_eq!(w.material(bench), Some(Material::CraftingTable));
        craft(
            &mut s,
            Station::Workbench,
            &[(Item::Planks, &[0, 1, 2]), (Item::Stick, &[4, 7])],
            Item::WoodenPickaxe,
        )?;
        let pick = hot(&s, Item::WoodenPickaxe)?;
        for cell in [
            [0, 0, 2],
            [-1, 0, 2],
            [1, 0, 2],
            [3, 0, 2],
            [3, 0, 3],
            [3, 0, 4],
            [4, 0, 2],
            [4, 0, 3],
        ] {
            check_eq!(
                s.mine(&mut w, Some(cell), true, pick, u16::MAX),
                Mining::Broken
            );
            check_eq!(s.pickup(cell.map(|n| n as f32 + 0.5), 10), 1);
        }
        check_eq!(s.count(Item::Cobblestone), 8);
        craft(
            &mut s,
            Station::Workbench,
            &[(Item::Cobblestone, &[0, 1, 2, 3, 5, 6, 7, 8])],
            Item::Furnace,
        )?;
        let cell = [1, 1, 5];
        check!(s.place_against(&mut w, cell, [1, 0, 5], hot(&s, Item::Furnace)?));
        check_eq!(w.material(cell), Some(Material::Furnace));
        let target = crate::survival_app::ordinary_target(&w, [1.5, 2.62, 7.5], [0., -0.4, -1.])
            .ok_or("Replay ray missed")?;
        check_eq!(target.cell, cell);
        check!(s.thermal.contains_key(&target.cell));
        check_eq!(s.count(Item::Furnace), 0);
        let mut editor = Editor::new(cell);
        let log = hot(&s, Item::Log)?;
        editor.click(&mut s, Slot::Hot(log), Mouse::Left)?;
        check!(editor.click(&mut s, Slot::Output, Mouse::Left).is_err());
        editor.click(&mut s, Slot::Input, Mouse::Left)?;
        let planks = hot(&s, Item::Planks)?;
        editor.click(&mut s, Slot::Hot(planks), Mouse::Left)?;
        editor.click(&mut s, Slot::Fuel, Mouse::Right)?;
        editor.close(&mut s)?;
        check_eq!(s.tick_thermal(199), 0);
        check_eq!(
            s.thermal
                .get(&cell)
                .ok_or("Replay furnace state missing")?
                .cooking(),
            199
        );
        s.save(&w, &path)?;
        let before = std::fs::read(&path)?;
        let backup = d.path().join("survival.pre-thermal-v9.json");
        check_eq!(std::fs::read(&backup)?, old);
        check_eq!(
            serde_json::from_slice::<serde_json::Value>(&before)?["version"],
            9
        );
        let (w, mut s) = Survival::open(&path)?;
        check_eq!(
            s.thermal
                .get(&cell)
                .ok_or("Replay furnace state missing")?
                .cooking(),
            199
        );
        check_eq!(s.tick_thermal(1), 1);
        let charcoal = catalog()
            .item_from_java("minecraft:charcoal")
            .ok_or("Registry lacks charcoal")?;
        let mut editor = Editor::new(cell);
        check_eq!(
            editor
                .stack(&s, Slot::Output)
                .ok_or("Replay output missing")?
                .item,
            charcoal
        );
        editor.click_with_roll(&mut s, Slot::Output, Mouse::Left, || 0.)?;
        editor.close(&mut s)?;
        check_eq!(s.count(charcoal), 1);
        check_eq!(s.experience_total, 1);
        check!(editor.stack(&s, Slot::Output).is_none());
        s.save(&w, &path)?;
        let (w, s) = Survival::open(&path)?;
        check_eq!(s.count(charcoal), 1);
        check_eq!(s.experience_total, 1);
        let burn = s
            .thermal
            .get(&cell)
            .ok_or("Replay furnace state missing")?
            .burn();
        s.save(&w, &path)?;
        let (_, s) = Survival::open(&path)?;
        check_eq!(
            (
                s.count(charcoal),
                s.thermal
                    .get(&cell)
                    .ok_or("Replay furnace state missing")?
                    .burn()
            ),
            (1, burn)
        );
        check!(
            s.thermal
                .get(&cell)
                .ok_or("Replay furnace state missing")?
                .stack(ThermalSlot::Output)
                .is_none()
        );
        check_eq!(s.experience_total, 1);
        check_eq!(std::fs::read(&backup)?, old);
        let rollback = d.path().join("rollback.json");
        std::fs::copy(&backup, &rollback)?;
        let (_, prior) = Survival::open(&rollback)?;
        check_eq!(prior.count(charcoal), 0);
        check!(prior.thermal.is_empty());
        Ok(())
    }
    /// Real v16 new ordinary world. No inventory setup, injected materials, or
    /// arbitrary output grant: all products travel through mine/pickup/grid/furnace.
    pub(crate) fn ordinary_iron_replay(root: &std::path::Path) -> Result<(), crate::Failure> {
        let d = tempfile::tempdir_in(root)?;
        let path = d.path().join("survival.json");
        let (mut w, mut s) = Survival::open(&path)?;
        s.save(&w, &path)?;
        let birth: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        check_eq!(birth["version"], 16);
        check_eq!(birth["world"]["version"],13);
        check_eq!(birth["stochastic_ore_rng"]["lo"], "5d9fa095462ac77a");
        check_eq!(birth["stochastic_ore_rng"]["hi"], "23bd3d16f45d2f73");
        check!(s.slots.iter().all(Option::is_none));
        for cell in [[0, 2, 4], [0, 1, 3], [0, 1, 2], [4, 1, 1], [5, 1, 1]] {
            check_eq!(
                s.mine(&mut w, Some(cell), true, 8, u16::MAX),
                Mining::Broken
            );
            check_eq!(s.pickup(cell.map(|n| n as f32 + 0.5), 10), 1);
        }
        check_eq!(s.count(Item::Log), 5);
        // Keep one log in reserve. Four logs produce 16 planks.
        for _ in 0..4 {
            craft(&mut s, Station::Hands, &[(Item::Log, &[0])], Item::Planks)?;
        }
        craft(
            &mut s,
            Station::Hands,
            &[(Item::Planks, &[0, 1, 3, 4])],
            Item::Workbench,
        )?;
        for _ in 0..2 {
            craft(
                &mut s,
                Station::Hands,
                &[(Item::Planks, &[0, 3])],
                Item::Stick,
            )?;
        }
        let bench = [0, 1, 5];
        check!(s.place_against(&mut w, bench, [0, 0, 5], hot(&s, Item::Workbench)?));
        check_eq!(w.material(bench), Some(Material::CraftingTable));
        craft(
            &mut s,
            Station::Workbench,
            &[(Item::Planks, &[0, 1, 2]), (Item::Stick, &[4, 7])],
            Item::WoodenPickaxe,
        )?;
        let wood_pick = hot(&s, Item::WoodenPickaxe)?;
        // Wrong harvest: bare hand may destroy ore with zero yield, wooden pick
        // does the same but spends one of its existing durability units.
        let hand = [6, 1, 1];
        check_eq!(
            s.mine(&mut w, Some(hand), true, 8, 299),
            Mining::Progress(299, 300)
        );
        check_eq!(s.mine(&mut w, Some(hand), true, 8, 1), Mining::Broken);
        check!(s.drops.is_empty());
        let wood = [6, 1, 2];
        check_eq!(
            s.mine(&mut w, Some(wood), true, wood_pick, 149),
            Mining::Progress(149, 150)
        );
        check_eq!(
            s.mine(&mut w, Some(wood), true, wood_pick, 1),
            Mining::Broken
        );
        check!(s.drops.is_empty());
        check_eq!(s.slots[wood_pick].ok_or("Wood pick missing")?.wear, 1);
        for cell in [
            [0, 0, 2],
            [-1, 0, 2],
            [1, 0, 2],
            [3, 0, 2],
            [3, 0, 3],
            [3, 0, 4],
            [4, 0, 2],
            [4, 0, 3],
            [5, 0, 2],
            [5, 0, 3],
            [5, 0, 4],
        ] {
            check_eq!(
                s.mine(&mut w, Some(cell), true, wood_pick, u16::MAX),
                Mining::Broken
            );
            check_eq!(s.pickup(cell.map(|n| n as f32 + 0.5), 10), 1);
        }
        check_eq!(s.count(Item::Cobblestone), 11);
        craft(
            &mut s,
            Station::Workbench,
            &[(Item::Cobblestone, &[0, 1, 2]), (Item::Stick, &[4, 7])],
            Item::StonePickaxe,
        )?;
        craft(
            &mut s,
            Station::Workbench,
            &[(Item::Cobblestone, &[0, 1, 2, 3, 5, 6, 7, 8])],
            Item::Furnace,
        )?;
        let stone_pick = hot(&s, Item::StonePickaxe)?;
        for z in 3..=5 {
            let cell = [6, 1, z];
            check_eq!(
                s.mine(&mut w, Some(cell), true, stone_pick, 22),
                Mining::Progress(22, 23)
            );
            check_eq!(
                s.mine(&mut w, Some(cell), true, stone_pick, 1),
                Mining::Broken
            );
            check_eq!(s.pickup(cell.map(|n| n as f32 + 0.5), 10), 1);
        }
        check_eq!(s.count(Item::RawIron), 3);
        check_eq!(s.slots[stone_pick].ok_or("Stone pick missing")?.wear, 3);
        let cell = [1, 1, 5];
        check!(s.place_against(&mut w, cell, [1, 0, 5], hot(&s, Item::Furnace)?));
        let target = crate::survival_app::ordinary_target(&w, [1.5, 2.62, 7.5], [0., -0.4, -1.])
            .ok_or("Furnace ray missed")?;
        check_eq!(target.cell, cell);
        let mut editor = Editor::new(cell);
        let raw = hot(&s, Item::RawIron)?;
        editor.click(&mut s, Slot::Hot(raw), Mouse::Left)?;
        editor.click(&mut s, Slot::Input, Mouse::Left)?;
        let planks = hot(&s, Item::Planks)?;
        editor.click(&mut s, Slot::Hot(planks), Mouse::Left)?;
        editor.click(&mut s, Slot::Fuel, Mouse::Right)?;
        editor.click(&mut s, Slot::Fuel, Mouse::Right)?;
        editor.close(&mut s)?;
        check_eq!(s.tick_thermal(199), 0);
        s.save(&w, &path)?;
        let (w, mut s) = Survival::open(&path)?;
        check_eq!(s.tick_thermal(401), 3);
        let station = s.thermal.get(&cell).ok_or("Furnace state missing")?;
        check_eq!(
            station
                .stack(ThermalSlot::Output)
                .ok_or("Missing iron result")?
                .count,
            3
        );
        let mut editor = Editor::new(cell);
        editor.click_with_roll(&mut s, Slot::Output, Mouse::Left, || 0.)?;
        editor.close(&mut s)?;
        check_eq!(s.count(Item::IronIngot), 3);
        check_eq!(s.count(Item::RawIron), 0);
        let iron_pick = catalog()
            .item_from_java("minecraft:iron_pickaxe")
            .ok_or("Missing iron pick registry row")?;
        check_eq!(catalog().item(iron_pick).durability, 250);
        craft(
            &mut s,
            Station::Workbench,
            &[(Item::IronIngot, &[0, 1, 2]), (Item::Stick, &[4, 7])],
            iron_pick,
        )?;
        check_eq!(s.count(Item::IronIngot), 0);
        check_eq!(s.count(iron_pick), 1);
        let mut w = w;
        // A crafted pick actually mines and wears on a natural solid stone
        // support. Reserve a verified ordinary block for this test: placed
        // bench remains, furnace empty can be harvested by the new pick.
        let equip = hot(&s, iron_pick)?;
        check_eq!(s.slots[equip].ok_or("Missing equipped iron pick")?.wear, 0);
        check_eq!(
            s.mine(&mut w, Some(cell), true, equip, 17),
            Mining::Progress(17, 18)
        );
        check_eq!(s.mine(&mut w, Some(cell), true, equip, 1), Mining::Broken);
        check_eq!(s.pickup(cell.map(|n| n as f32 + 0.5), 10), 1);
        check_eq!(
            s.slots[equip].ok_or("Missing iron pick after wear")?.wear,
            1
        );
        s.save(&w, &path)?;
        for _ in 0..2 {
            let (w, s) = Survival::open(&path)?;
            check_eq!(s.count(iron_pick), 1);
            let equip = hot(&s, iron_pick)?;
            check_eq!(s.slots[equip].ok_or("Reopened iron pick missing")?.wear, 1);
            check_eq!(s.count(Item::IronIngot), 0);
            check_eq!(s.count(Item::Furnace), 1);
            check!(w.material([6, 1, 5]).is_none());
            check!(s.thermal.is_empty());
            s.save(&w, &path)?;
        }
        Ok(())
    }
    /// Synthetic prepared-stock ordinary station replay. Uses the same game
    /// code as the real GUI and returns errors rather than test-only assertions.
    pub(crate) fn ordinary_fast_stations_replay(
        root: &std::path::Path,
    ) -> Result<(), crate::Failure> {
        let d = tempfile::tempdir_in(root)?;
        let path = d.path().join("survival.json");
        // Controlled synthetic v10 inventory, not a fresh-world acquisition proof.
        // Every item is a registered 26.4 vanilla item; we never grant stock in
        // the production interaction/crafting path.
        let fixture=br#"{"version":10,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,3],[1,0,2],[1,0,3],[1,0,4],[1,0,5]],"materials":[[[0,1,3],"crafting_table"]]},"slots":[{"item":"atomic:furnace","count":2,"wear":0},{"item":"atomic:wood","count":4,"wear":0},{"item":"atomic:iron_ingot","count":5,"wear":0},{"item":"minecraft:smooth_stone","count":3,"wear":0},{"item":"atomic:raw_iron","count":1,"wear":0},{"item":"minecraft:potato","count":1,"wear":0},{"item":"atomic:planks","count":2,"wear":0},{"item":"atomic:stone_pickaxe","count":1,"wear":0},null],"drops":[]}"#;
        std::fs::write(&path, fixture)?;
        let (w, mut s) = Survival::open(&path)?;
        check_eq!(std::fs::read(&path)?, fixture);
        let mut w = w;
        check_eq!(w.material([0, 1, 3]), Some(Material::CraftingTable));
        let named = |key| {
            catalog()
                .item_from_java(key)
                .ok_or("Missing 26.4 prepared station item")
        };
        let blast = named("minecraft:blast_furnace")?;
        let smoker = named("minecraft:smoker")?;
        craft(
            &mut s,
            Station::Workbench,
            &[(Item::Furnace, &[4]), (Item::Log, &[1, 3, 5, 7])],
            smoker,
        )?;
        craft(
            &mut s,
            Station::Workbench,
            &[
                (Item::Furnace, &[4]),
                (Item::IronIngot, &[0, 1, 2, 3, 5]),
                (named("minecraft:smooth_stone")?, &[6, 7, 8]),
            ],
            blast,
        )?;
        check_eq!(s.count(Item::Furnace), 0);
        let a = [0, 1, 2];
        let b = [1, 1, 2];
        check!(s.place_against(&mut w, a, [0, 0, 2], hot(&s, blast)?));
        check!(s.place_against(&mut w, b, [1, 0, 2], hot(&s, smoker)?));
        check_eq!(
            s.thermal
                .get(&a)
                .ok_or("prepared blast state missing")?
                .station(),
            crate::thermal264::Station::BlastFurnace
        );
        check_eq!(
            s.thermal
                .get(&b)
                .ok_or("prepared smoker state missing")?
                .station(),
            crate::thermal264::Station::Smoker
        );
        check!(w.material(a) != w.material(b));
        let target = crate::survival_app::ordinary_target(&w, [1.5, 2.62, 5.5], [0., -0.55, -1.])
            .ok_or("prepared station ray missed")?;
        check_eq!(target.cell, b);
        let mut blast_editor = Editor::new(a);
        let mut smoker_editor = Editor::new(b);
        let potato = named("minecraft:potato")?;
        let raw_slot = hot(&s, Item::RawIron)?;
        let potato_slot = hot(&s, potato)?;
        blast_editor.click(&mut s, Slot::Hot(potato_slot), Mouse::Left)?;
        check!(
            blast_editor
                .click(&mut s, Slot::Input, Mouse::Left)
                .is_err()
        );
        blast_editor.close(&mut s)?;
        smoker_editor.click(&mut s, Slot::Hot(raw_slot), Mouse::Left)?;
        check!(
            smoker_editor
                .click(&mut s, Slot::Input, Mouse::Left)
                .is_err()
        );
        smoker_editor.close(&mut s)?;
        let raw_slot = hot(&s, Item::RawIron)?;
        blast_editor.click(&mut s, Slot::Hot(raw_slot), Mouse::Left)?;
        blast_editor.click(&mut s, Slot::Input, Mouse::Left)?;
        let planks = hot(&s, Item::Planks)?;
        blast_editor.click(&mut s, Slot::Hot(planks), Mouse::Left)?;
        blast_editor.click(&mut s, Slot::Fuel, Mouse::Right)?;
        blast_editor.close(&mut s)?;
        let potato_slot = hot(&s, potato)?;
        smoker_editor.click(&mut s, Slot::Hot(potato_slot), Mouse::Left)?;
        smoker_editor.click(&mut s, Slot::Input, Mouse::Left)?;
        let planks = hot(&s, Item::Planks)?;
        smoker_editor.click(&mut s, Slot::Hot(planks), Mouse::Left)?;
        smoker_editor.click(&mut s, Slot::Fuel, Mouse::Left)?;
        smoker_editor.close(&mut s)?;
        // A short airborne tap and release must preserve the loaded station,
        // including its fuel, contents and the held tool's durability.
        let pick = hot(&s, Item::StonePickaxe)?;
        let before_blast = s
            .thermal
            .get(&a)
            .ok_or("prepared blast state missing")?
            .clone();
        check!(matches!(
            s.mine_with_grounded(&mut w, Some(a), true, pick, 1, false),
            crate::survival::Mining::Progress(1, _)
        ));
        check_eq!(s.mine(&mut w, Some(a), false, pick, 0), crate::survival::Mining::Idle);
        check!(w.solid(a));
        check_eq!(
            *s.thermal.get(&a).ok_or("prepared blast state missing")?,
            before_blast
        );
        check_eq!(s.slots[pick].ok_or("prepared pick missing")?.wear, 0);
        check_eq!(s.tick_thermal(99), 0);
        check_eq!(
            s.thermal
                .get(&a)
                .ok_or("prepared blast state missing")?
                .cooking(),
            99
        );
        check_eq!(
            s.thermal
                .get(&b)
                .ok_or("prepared smoker state missing")?
                .cooking(),
            99
        );
        s.save(&w, &path)?;
        let saved = std::fs::read(&path)?;
        check_eq!(
            serde_json::from_slice::<serde_json::Value>(&saved)?["version"],
            11
        );
        check_eq!(
            std::fs::read(d.path().join("survival.pre-stations-v11.json"))?,
            fixture
        );
        // A v11 snapshot with actual two stations cannot be interpreted as v10,
        // missing/duplicate or mismatched companion, foreign future version, or practice.
        for bad in ["legacy", "future", "missing", "duplicate", "station"] {
            let mut raw: serde_json::Value = serde_json::from_slice(&saved)?;
            match bad {
                "legacy" => raw["version"] = 10.into(),
                "future" => raw["version"] = 255.into(),
                "missing" => raw["thermal"] = serde_json::json!([]),
                "duplicate" => {
                    raw["thermal"] = serde_json::json!([raw["thermal"][0], raw["thermal"][0]])
                }
                _ => raw["thermal"][0][1]["station"] = serde_json::json!("furnace"),
            }
            let bytes = serde_json::to_vec(&raw)?;
            std::fs::write(&path, &bytes)?;
            check!(Survival::open(&path).is_err());
            check_eq!(std::fs::read(&path)?, bytes);
        }
        std::fs::write(&path, &saved)?;
        check!(Survival::open_mode(&path, true, None).is_err());
        check_eq!(std::fs::read(&path)?, saved);
        let (w, mut s) = Survival::open(&path)?;
        check_eq!(s.tick_thermal(1), 2);
        blast_editor.click_with_roll(&mut s, Slot::Output, Mouse::Left, || 0.)?;
        blast_editor.close(&mut s)?;
        smoker_editor.click_with_roll(&mut s, Slot::Output, Mouse::Left, || 0.)?;
        smoker_editor.close(&mut s)?;
        let baked = named("minecraft:baked_potato")?;
        check_eq!(s.count(Item::IronIngot), 1);
        check_eq!(s.count(baked), 1);
        check_eq!(s.experience_total, 2);
        // Verify exact dry plan, plain-empty break and one matching-item loot
        // for each physical station, without changing ordinary Furnace practice.
        let mut w = w;
        let pick = hot(&s, Item::StonePickaxe)?;
        for (cell, item, key) in [
            (a, blast, "minecraft:blast_furnace"),
            (b, smoker, "minecraft:smoker"),
        ] {
            let plan = crate::harvest264::dry_plan(
                key,
                Some("minecraft:stone_pickaxe"),
                s.slots[pick].ok_or("prepared pick missing")?.wear,
            )?;
            let ticks = u16::try_from(plan.ticks)?;
            check_eq!(
                s.mine(&mut w, Some(cell), true, pick, ticks - 1),
                crate::survival::Mining::Progress(ticks - 1, ticks)
            );
            check_eq!(
                s.mine(&mut w, Some(cell), true, pick, 1),
                crate::survival::Mining::Broken
            );
            check_eq!(s.pickup(cell.map(|n| n as f32 + 0.5), 10), 1);
            check_eq!(s.count(item), 1);
            check!(!w.solid(cell));
            check!(!s.thermal.contains_key(&cell));
        }
        check_eq!(s.slots[pick].ok_or("prepared pick missing")?.wear, 2);
        s.save(&w, &path)?;
        for _ in 0..2 {
            let (w, s) = Survival::open(&path)?;
            check_eq!(s.count(Item::IronIngot), 1);
            check_eq!(s.count(baked), 1);
            check_eq!(s.experience_total, 2);
            check!(s.thermal.is_empty());
            check_eq!(s.count(blast), 1);
            check_eq!(s.count(smoker), 1);
            check_eq!(s.slots[pick].ok_or("prepared pick missing")?.wear, 2);
            s.save(&w, &path)?;
            check_eq!(
                serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path)?)?["version"],
                11
            );
        }
        check_eq!(
            std::fs::read(d.path().join("survival.pre-stations-v11.json"))?,
            fixture
        );
        Ok(())
    }
}

pub(crate) use replay::{
    ordinary_fast_stations_replay, ordinary_furnace_replay, ordinary_iron_replay,
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_furnace_full_loop_preserves_migration_and_native_state() {
        let d = tempfile::tempdir().unwrap();
        super::replay::ordinary_furnace_replay(d.path()).unwrap();
    }
    #[test]
    fn ordinary_iron_full_replay_from_actual_new_template() {
        let d = tempfile::tempdir().unwrap();
        super::replay::ordinary_iron_replay(d.path()).unwrap();
    }
    use crate::catalog::Item;
    fn hot(s: &Survival, item: Item) -> usize {
        s.slots
            .iter()
            .position(|v| v.is_some_and(|x| x.item == item))
            .unwrap()
    }
    #[test]
    fn iron_native_empty_furnace_break_retargets_anchor_if_lmb_is_held() {
        use crate::{Material, movement::Player, survival::Mining};
        use crate::survival_app::ordinary_target;
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("survival.json");
        // Byte-identical fixture from .github/atomic-iron264.ps1.
        let fixture=br#"{"version":10,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,2],[0,1,3]],"materials":[[[0,0,1],"stone"],[[0,0,2],"iron_ore"],[[0,1,2],"iron_ore"],[[0,1,3],"iron_ore"]]},"slots":[{"item":"atomic:stone_pickaxe","count":1,"wear":0},{"item":"atomic:furnace","count":1,"wear":0},{"item":"atomic:crafting_table","count":1,"wear":0},{"item":"atomic:planks","count":2,"wear":0},{"item":"atomic:stick","count":2,"wear":0},null,null,null,null],"drops":[]}"#;
        std::fs::write(&path, fixture).unwrap();
        let (mut w, mut s) = Survival::open(&path).unwrap();
        let player = Player::spawn(&w);
        let dir = [0., (-0.55_f64).sin(), -0.55_f64.cos()];
        let aim = |w: &crate::World, p: &Player| ordinary_target(w,p.eye().to_array().map(f64::from),dir);
        for cell in [[0,1,3],[0,1,2],[0,0,2]] {
            assert_eq!(aim(&w,&player).unwrap().cell, cell);
            assert_eq!(s.mine_with_grounded(&mut w,Some(cell),true,0,23,true),Mining::Broken);
            assert_eq!(s.pickup(player.position().to_array(),10),1);
        }
        let cell=[0,0,2];let anchor=[0,0,1];
        assert_eq!(aim(&w,&player).unwrap().cell,anchor);
        assert!(s.place_against(&mut w,cell,anchor,1));
        let mut editor=Editor::new(cell);
        editor.click(&mut s,Slot::Hot(5),Mouse::Left).unwrap();
        editor.click(&mut s,Slot::Input,Mouse::Left).unwrap();
        editor.click(&mut s,Slot::Hot(3),Mouse::Left).unwrap();
        editor.click(&mut s,Slot::Fuel,Mouse::Left).unwrap();
        editor.close(&mut s).unwrap();
        assert_eq!(s.tick_thermal(199),0);s.save(&w,&path).unwrap();
        let (w,mut s)=Survival::open(&path).unwrap();
        assert_eq!(s.tick_thermal(401),3);
        let mut editor=Editor::new(cell);
        editor.click_with_roll(&mut s,Slot::Output,Mouse::Left,||0.).unwrap();
        editor.close(&mut s).unwrap();
        assert_eq!(s.count(Item::IronIngot),3);
        s.save(&w,&path).unwrap();
        // Replay one or two simulation ticks per rendered frame. Unchanged
        // hold target is recomputed every frame exactly as survival_app.
        let plan=crate::harvest264::dry_plan("minecraft:furnace",Some("minecraft:stone_pickaxe"),3).unwrap();
        assert_eq!(plan.ticks,27);
        for cadence in [1u16,2] {
            for stop_on_station_event in [false,true] {
                let (mut w,mut s)=Survival::open(&path).unwrap();
                let player=Player::spawn(&w);
                let mut elapsed=0;let mut broken=vec![];
                while elapsed<59 {
                    let tick=cadence.min(59-elapsed);elapsed+=tick;
                    let target=aim(&w,&player).map(|a|a.cell);
                    if s.mine_with_grounded(&mut w,target,true,0,tick,true)==Mining::Broken {
                        broken.push((target.unwrap(),elapsed));
                        if stop_on_station_event {break;}
                    }
                    s.tick_thermal(tick);s.pickup(player.position().to_array(),tick);
                }
                let released=aim(&w,&player).map(|a|a.cell);assert_eq!(s.mine_with_grounded(&mut w,released,false,0,1,true),Mining::Idle);
                s.pickup(player.position().to_array(),10);
                eprintln!("cadence={cadence} stop={stop_on_station_event} broken={broken:?} wear={} ray={:?}",s.slots[0].unwrap().wear,aim(&w,&player).map(|a|a.cell));
                assert!(s.thermal.is_empty());assert_eq!(s.count(Item::Furnace),1);
                if stop_on_station_event {
                    assert_eq!(broken.len(),1);assert_eq!(broken[0].0,cell);
                    assert_eq!(s.slots[0].unwrap().wear,4);
                    assert_eq!(w.material(anchor),Some(Material::Stone));
                    let a=aim(&w,&player).unwrap();assert_eq!(a.cell,anchor);
                    let f=a.hit.face.unwrap();let mut placed=a.cell;placed[f.axis]+=if f.positive {1}else{-1};
                    assert_eq!(placed,cell);assert!(player.can_place(placed));
                    assert!(s.place_against(&mut w,placed,a.cell,hot(&s,Item::Workbench)));
                    assert_eq!(w.material(cell),Some(Material::CraftingTable));
                } else {
                    assert_eq!(broken.iter().map(|b|b.0).collect::<Vec<_>>(),vec![cell,anchor]);
                    assert_eq!(s.slots[0].unwrap().wear,5);assert!(!w.solid(anchor));
                    assert!(aim(&w,&player).is_none());
                }
            }
        }
    }

    #[test]
    fn normal_furnace_native_bootstrap_bench_release_keeps_legacy_pick_and_floor() {
        use crate::{Material, movement::Player, survival::Mining};
        let d=tempfile::tempdir().unwrap();let p=d.path().join("survival.json");
        let fixture=br#"{"version":1,"world":{"version":2,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5],[0,1,3]],"materials":[[[0,1,3],"crafting_table"]]},"slots":[{"item":"atomic:cobblestone","count":8,"wear":0},{"item":"atomic:wooden_pickaxe","count":1,"wear":0},{"item":"atomic:wood","count":1,"wear":0},{"item":"atomic:planks","count":1,"wear":0},null,null,null,null,null],"drops":[]}"#;
        std::fs::write(&p,fixture).unwrap();let (mut w,mut s)=Survival::open(&p).unwrap();
        let player=Player::spawn(&w);let dir=[0.,(-0.55_f64).sin(),-0.55_f64.cos()];
        let aim=|w:&crate::World|crate::survival_app::ordinary_target(w,player.eye().to_array().map(f64::from),dir).unwrap();
        assert_eq!(aim(&w).cell,[0,1,3]);
        let plan=crate::harvest264::dry_plan("minecraft:crafting_table",Some("minecraft:wooden_pickaxe"),0).unwrap();
        assert_eq!((plan.ticks,plan.wear,plan.can_harvest),(75,1,true));
        assert_eq!(s.mine_with_grounded(&mut w,Some([0,1,3]),true,1,74,true),Mining::Progress(74,75));
        assert_eq!(s.slots[1].unwrap().wear,0);
        assert!(s.drops.is_empty());
        assert_eq!(s.mine_with_grounded(&mut w,Some([0,1,3]),true,1,1,true),Mining::Broken);
        assert_eq!(s.mine_with_grounded(&mut w,None,false,1,1,true),Mining::Idle);
        assert_eq!(s.pickup(player.position().to_array(),10),1);
        assert_eq!(s.count(Item::Workbench),1);
        // Correct plain tool plan charges one wear even for a nonmatching pick.
        // Preserve the prior no-collateral floor and actual pickup assertions.
        assert_eq!(s.slots[1].unwrap().wear,1);
        assert_eq!(aim(&w).cell,[0,0,2]);
        for z in 1..=5 {assert!(w.solid([0,0,z]));}
        assert_eq!(w.material([0,1,3]),None);
        assert_eq!(w.material([0,0,2]),Some(Material::Grass));
    }

    #[test]
    fn fast_stations_native_corridor_uses_exact_ordinary_ray_and_material_identity() {
        use crate::{Material, movement::Player};
        for (key, station, material) in [
            (
                "minecraft:blast_furnace",
                crate::thermal264::Station::BlastFurnace,
                Material::BlastFurnace,
            ),
            (
                "minecraft:smoker",
                crate::thermal264::Station::Smoker,
                Material::Smoker,
            ),
        ] {
            let d = tempfile::tempdir().unwrap();
            let p = d.path().join("survival.json");
            // Geometrically identical to the native smoke corridor.
            let fixture = serde_json::json!({"version":10,"world":{"version":1,"blocks":[[0,0,1],[0,0,2],[0,0,3],[0,0,4],[0,0,5]]},
                "slots":[{"item":key,"count":1,"wear":0},null,null,null,null,null,null,null,null],"drops":[]});
            std::fs::write(&p, serde_json::to_vec(&fixture).unwrap()).unwrap();
            let (mut w, mut s) = Survival::open(&p).unwrap();
            let player = Player::spawn(&w);
            let dir = [0., (-0.55_f64).sin(), -0.55_f64.cos()];
            let ray = |w: &crate::World| {
                crate::survival_app::ordinary_target(w, player.eye().to_array().map(f64::from), dir)
                    .unwrap()
            };
            let q = ray(&w);
            assert_eq!(q.cell, [0, 0, 2]);
            let face = q.hit.face.unwrap();
            let mut placed = q.cell;
            placed[face.axis] += if face.positive { 1 } else { -1 };
            assert_eq!(placed, [0, 1, 2]);
            assert!(player.can_place(placed));
            assert!(s.place_against(&mut w, placed, q.cell, 0));
            assert_eq!(w.material(placed), Some(material));
            assert_eq!(ray(&w).cell, placed);
            assert_eq!(s.thermal[&placed].station(), station);
            s.save(&w, &p).unwrap();
            let (w, s) = Survival::open(&p).unwrap();
            let player = Player::spawn(&w);
            let q =
                crate::survival_app::ordinary_target(&w, player.eye().to_array().map(f64::from), dir)
                    .unwrap();
            assert_eq!(q.cell, placed);
            assert_eq!(s.thermal[&q.cell].station(), station);
        }
    }

    #[test]
    fn ordinary_fast_stations_from_prepared_fixture_use_real_crafting_and_slot_transactions() {
        let d = tempfile::tempdir().unwrap();
        super::replay::ordinary_fast_stations_replay(d.path()).unwrap();
    }

    #[test]
    fn ordinary_furnace_rejects_bad_input_and_full_inventory_without_loss() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("survival.json");
        let (mut w, mut s) = Survival::open(&path).unwrap();
        // Explicit boundary fixture: full bag and produced result, independent of start loop.
        s.add(Item::Furnace, 1);
        let cell = [1, 1, 5];
        assert!(s.place_against(&mut w, cell, [1, 0, 5], 0));
        s.add(Item::Log, 1);
        s.add(Item::Planks, 1);
        s.add(Item::Stick, 1);
        let mut e = Editor::new(cell);
        let stick = hot(&s, Item::Stick);
        e.click(&mut s, Slot::Hot(stick), Mouse::Left).unwrap();
        let old = s.thermal[&cell].clone();
        assert!(e.click(&mut s, Slot::Input, Mouse::Left).is_err());
        assert_eq!(s.thermal[&cell], old);
        e.close(&mut s).unwrap();
        let log = hot(&s, Item::Log);
        e.click(&mut s, Slot::Hot(log), Mouse::Left).unwrap();
        e.click(&mut s, Slot::Input, Mouse::Left).unwrap();
        let plank = hot(&s, Item::Planks);
        e.click(&mut s, Slot::Hot(plank), Mouse::Left).unwrap();
        e.click(&mut s, Slot::Fuel, Mouse::Left).unwrap();
        assert_eq!(s.tick_thermal(200), 1);
        let old = s.thermal[&cell].clone();
        s.slots.fill(Some(Stack {
            item: Item::Cobblestone,
            count: 64,
            wear: 0,
        }));
        s.storage.fill(Some(Stack {
            item: Item::Cobblestone,
            count: 64,
            wear: 0,
        }));
        assert!(
            e.click_with_roll(&mut s, Slot::Output, Mouse::Left, || 0.)
                .is_err()
        );
        assert_eq!(s.experience_total, 0);
        assert_eq!(s.thermal[&cell], old);
        assert!(e.cursor().is_none());
        s.save(&w, &path).unwrap();
        let save = std::fs::read(&path).unwrap();
        for bad in ["missing", "future", "unknown"] {
            let mut raw: serde_json::Value = serde_json::from_slice(&save).unwrap();
            match bad {
                "missing" => raw["thermal"] = serde_json::json!([]),
                "future" => raw["version"] = serde_json::json!(255),
                _ => {
                    raw["thermal"][0][1]["output"]["item"] =
                        serde_json::json!("minecraft:not_a_real_item")
                }
            }
            let bytes = serde_json::to_vec(&raw).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            assert!(Survival::open(&path).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }
    #[test]
    fn hit_regions_do_not_overlap() {
        for (w, h) in [(320., 210.), (550., 420.), (1280., 720.), (1920., 1080.)] {
            let l = Layout::new(w, h);
            let slots = l.slots();
            assert_eq!(slots.len(), 39);
            for (slot, r) in &slots {
                assert!(l.panel.contains(r.center()));
                assert_eq!(l.target(r.center()), Some(*slot));
                for (other, q) in &slots {
                    if slot != other {
                        assert!(!r.overlaps(q));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "survival_stone_bricks_tests.rs"]
mod survival_stone_bricks_tests;
