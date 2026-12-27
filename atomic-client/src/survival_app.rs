use crate::normal_crafting::{
    Crafting as NormalCraft, Mouse as InventoryMouse, Slot as InventorySlot,
};
use crate::normal_inventory_view::NormalLayout;
use crate::rules::RuleSet;
use crate::{
    Axis, Cell, Material, app,
    catalog::{Item, RecipeDef, catalog},
    crafting_grid::{GRID_RECIPES, GridRecipe, GridSource},
    furnace::{FurnaceRule, FurnaceSlot},
    hit,
    hotbar::{self, BarLayout},
    movement::Player,
    motion::{Action as MotionAction, Held, Input as MotionInput, Motion},
    read_texture,
    render_assets::{ArtInput, GpuArt, item_block},
    survival::{Mining, Stack, Station, Survival},
};
use macroquad::prelude::*;
use std::{path::PathBuf, sync::Arc, time::{Duration,Instant}};
#[path="world_clock264.rs"]
mod world_clock264;
use world_clock264::WorldClock;

#[path = "normal_furnace_view.rs"]
mod normal_furnace_view;
pub(crate) use normal_furnace_view::{
    ordinary_fast_stations_replay, ordinary_furnace_replay, ordinary_iron_replay,
};

pub fn config() -> Conf {
    Conf {
        window_title: "Atomic Client".into(),
        ..app::config()
    }
}

// Read-only downward sweep using the same actual body/shape collision
// provider as movement; do not infer grounded from a block ID or coordinates.
pub(crate) fn dry_grounded(player: &Player, world: &crate::World) -> bool {
    !player.flying && dry_grounded_flying(player,world)
}
pub(crate) fn dry_grounded_flying(player:&Player,world:&crate::World)->bool{
    player.body().is_some_and(|b|crate::geometry::resolve::resolve(world,&b,[0.,-0.001,0.],false,0.)[1]>-0.00005)
}

/// Single ordinary selection shared by the rendered frame and headless replays.
pub(crate) fn ordinary_target(world: &crate::World, eye: [f64; 3], look: [f64; 3]) -> Option<crate::slab_practice::Selected> {
    crate::slab_practice::select(world, eye, look, crate::player_profile264::BLOCK_REACH)
}


#[derive(Clone, Copy)]
enum Overlay {
    Craft(Station),
    Furnace(Cell),
    ReservedGrid,
    NormalInventory,
    NormalFurnace,
}

struct ReservedGrid {
    shape: [[Option<Item>; 3]; 3],
    cursor: usize,
    choice: Item,
    station: Station,
}

impl Default for ReservedGrid {
    fn default() -> Self {
        Self::for_station(Station::Workbench)
    }
}

impl ReservedGrid {
    fn for_station(station: Station) -> Self {
        Self {
            shape: [[None; 3]; 3],
            cursor: 0,
            choice: GRID_RECIPES
                .into_iter()
                .find(|r| r.available_at(station))
                .expect("station has a checked recipe")
                .output,
            station,
        }
    }

    fn recipe(&self) -> GridRecipe {
        GRID_RECIPES
            .into_iter()
            .find(|r| r.output == self.choice && r.available_at(self.station))
            .expect("visible recipe is registered for this station")
    }

    fn side(&self) -> usize {
        if self.station == Station::Workbench {
            3
        } else {
            2
        }
    }

    fn contains_cell(&self, cell: usize) -> bool {
        cell / 3 < self.side() && cell % 3 < self.side()
    }

    fn move_cursor(&mut self, step: i32, rows: i32) {
        let side = self.side() as i32;
        let i = (self.cursor / 3) as i32 * side + (self.cursor % 3) as i32;
        let next = (i + step + rows * side).rem_euclid(side * side) as usize;
        self.cursor = next / self.side() * 3 + next % self.side();
    }

    fn reserve(&mut self, cell: usize, item: Item, owned: u16) -> Result<(), &'static str> {
        if !self.contains_cell(cell) {
            return Err("Cell outside this grid");
        }
        let other = self
            .shape
            .iter()
            .flatten()
            .enumerate()
            .filter(|(index, occupied)| *index != cell && **occupied == Some(item))
            .count();
        if other >= usize::from(owned) {
            return Err("Not enough of this item in the hotbar");
        }
        self.shape[cell / 3][cell % 3] = Some(item);
        Ok(())
    }

    fn clear(&mut self, cell: usize) {
        if self.contains_cell(cell) {
            self.shape[cell / 3][cell % 3] = None;
        }
    }

    fn switch_choice(&mut self) {
        let current = GRID_RECIPES
            .iter()
            .position(|r| r.output == self.choice)
            .expect("current grid recipe is registered");
        self.choice = (1..=GRID_RECIPES.len())
            .map(|offset| GRID_RECIPES[(current + offset) % GRID_RECIPES.len()])
            .find(|r| r.available_at(self.station))
            .expect("station has a recipe")
            .output;
    }
}

fn recipe_label(recipe: &RecipeDef) -> String {
    let costs = recipe
        .input
        .iter()
        .map(|(i, n)| format!("{n} {}", i.label()))
        .collect::<Vec<_>>()
        .join(" + ");
    format!("{costs}  ->  {} {}", recipe.amount, recipe.output.label())
}

// Keep compact Survival hints within the existing HUD even on a narrow client.
// The caller supplies one short fallback before shrinking text; no wrapping over the crosshair.
fn draw_hud_line(text:&str, short:&str, y:f32, color:Color, font:Option<&Font>) {
    let width=(screen_width()-40.).clamp(20.,610.);
    let first=measure_text(text,font,16,1.).width;
    let (label,measured)=if first > width && !short.is_empty() {
        (short,measure_text(short,font,16,1.).width)
    } else {(text,first)};
    let scale=(width/measured.max(1.)).min(1.);
    draw_text_ex(label,20.,y,TextParams{font,font_size:16,font_scale:scale,color,..Default::default()});
}

fn draw_stack_picture(stack: Stack, center: Vec2, side: f32, textures: &GpuArt, icon: &mut Mesh) {
    if let Some(block) = item_block(stack.item) {
        hotbar::draw_block_icon(icon, textures, block, center, side);
    } else if let Some(tex) = textures.item_sprite(stack.item) {
        if let Some([r,g,b])=textures.item_backdrop(stack.item) {
            // This is a separate UI backing, not an edit to the donor sprite.
            let plate=side*0.75;
            draw_rectangle(center.x-plate*0.5,center.y-plate*0.5,plate,plate,
                Color::from_rgba(r,g,b,255));
        }
        draw_texture_ex(
            tex,
            center.x - side / 2.,
            center.y - side / 2.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::splat(side)),
                ..Default::default()
            },
        );
    } else if stack.item == Item::CobblestoneSlab {
        let (_, tex, _) = textures.face(Material::Cobblestone, [0, 1, 0], Axis::Y);
        draw_texture_ex(
            tex,
            center.x - side * 0.5,
            center.y - side * 0.25,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(side, side * 0.5)),
                ..Default::default()
            },
        );
    } else {
        let q = side * 0.43;
        let wood = Color::from_rgba(161, 110, 65, 255);
        match stack.item {
            Item::Named(key) => {
                let name = key.strip_prefix("minecraft:").unwrap_or(key);
                let mut initial = name
                    .split('_')
                    .filter_map(|s| s.chars().next())
                    .take(2)
                    .collect::<String>()
                    .to_uppercase();
                if initial.len() == 1 {
                    initial.push_str(
                        &name
                            .chars()
                            .skip(1)
                            .take(1)
                            .collect::<String>()
                            .to_uppercase(),
                    );
                }
                draw_rectangle(
                    center.x - q,
                    center.y - q * 0.8,
                    2. * q,
                    1.6 * q,
                    Color::from_rgba(84, 69, 105, 255),
                );
                let font = side * 0.45;
                let measured = measure_text(&initial, None, font as u16, 1.);
                draw_text(
                    &initial,
                    center.x - measured.width / 2.,
                    center.y + font * 0.32,
                    font,
                    WHITE,
                );
            }
            Item::IronIngot => {
                let x = center.x - q;
                let y = center.y - q * 0.4;
                draw_rectangle(x, y, q * 2.0, q * 0.9, Color::from_rgba(181, 190, 202, 255));
                draw_rectangle(x, y, q * 2.0, q * 0.24, WHITE);
                draw_rectangle_lines(x, y, q * 2.0, q * 0.9, 1.0, GRAY);
            }
            Item::Coal | Item::RawIron => {
                let fill = if stack.item == Item::Coal {
                    Color::from_rgba(58, 65, 84, 255)
                } else {
                    Color::from_rgba(198, 133, 98, 255)
                };
                draw_poly(center.x, center.y, 5, q, 14., fill);
                draw_poly_lines(center.x, center.y, 5, q, 14., 1., LIGHTGRAY);
            }
            _ => {
                draw_line(
                    center.x - q,
                    center.y + q,
                    center.x + q,
                    center.y - q,
                    side * 0.17,
                    wood,
                );
                if matches!(stack.item, Item::WoodenPickaxe | Item::StonePickaxe) {
                    let beam = if stack.item == Item::WoodenPickaxe {
                        Color::from_rgba(220, 178, 123, 255)
                    } else {
                        Color::from_rgba(171, 186, 202, 255)
                    };
                    draw_line(
                        center.x - q / 2.,
                        center.y - q,
                        center.x + q,
                        center.y - q,
                        side * 0.23,
                        beam,
                    );
                    draw_line(
                        center.x + q,
                        center.y - q,
                        center.x + q,
                        center.y + q / 2.,
                        side * 0.21,
                        beam,
                    );
                }
            }
        }
    }
}
fn draw_stack(stack: Stack, center: Vec2, side: f32, textures: &GpuArt, icon: &mut Mesh) {
    draw_stack_picture(stack,center,side,textures,icon);
    let duration = catalog().item(stack.item).durability;
    let font = (side * 0.49).clamp(8., 18.);
    if stack.count > 1 {
        let label = stack.count.to_string();
        draw_text(
            &label,
            center.x + side * 0.15,
            center.y + side * 0.62,
            font,
            WHITE,
        );
    } else if duration > 0 {
        let remaining = f32::from(duration - stack.wear) / f32::from(duration);
        draw_rectangle(
            center.x - side / 2.,
            center.y + side * 0.47,
            side,
            2.,
            BLACK,
        );
        draw_rectangle(
            center.x - side / 2.,
            center.y + side * 0.47,
            side * remaining,
            2.,
            GREEN,
        );
    }
}

fn armor_slot_label(slot:crate::armor264::BodySlot,russian:bool)->&'static str {
    use crate::armor264::BodySlot;
    if russian {
        match slot { BodySlot::Head=>"Шлем", BodySlot::Chest=>"Кираса",
            BodySlot::Legs=>"Поножи", BodySlot::Feet=>"Сапоги" }
    } else { slot.label() }
}

// Original, muted pictograms indicate empty slot purpose, never a fake item stack.
fn draw_empty_armor_slot(slot:crate::armor264::BodySlot,r:Rect,k:f32,hover:bool) {
    use crate::armor264::BodySlot;
    let color=if hover { Color::from_rgba(157,162,185,255) }
        else { Color::from_rgba(107,113,137,255) };
    let outline=|points:&[(f32,f32)]| {
        for pair in points.windows(2) {
            let a=r.center()+vec2(pair[0].0,pair[0].1)*k;
            let b=r.center()+vec2(pair[1].0,pair[1].1)*k;
            draw_line(a.x,a.y,b.x,b.y,1.25*k,color);
        }
    };
    match slot {
        BodySlot::Head => outline(&[(-7.,5.),(-7.,-4.),(-4.,-7.),(4.,-7.),(7.,-4.),
            (7.,5.),(4.,5.),(4.,0.),(-4.,0.),(-4.,5.),(-7.,5.)]),
        BodySlot::Chest => outline(&[(-4.,-7.),(-8.,-5.),(-9.,0.),(-5.,2.),(-5.,7.),
            (5.,7.),(5.,2.),(9.,0.),(8.,-5.),(4.,-7.),(2.,-4.),(-2.,-4.),(-4.,-7.)]),
        BodySlot::Legs => outline(&[(-6.,-7.),(6.,-7.),(6.,7.),(2.,7.),(0.,-2.),
            (-2.,7.),(-6.,7.),(-6.,-7.)]),
        BodySlot::Feet => {
            outline(&[(-7.,-6.),(-3.,-6.),(-3.,2.),(-1.,4.),(-1.,7.),(-8.,7.),(-8.,4.),(-7.,2.),(-7.,-6.)]);
            outline(&[(3.,-6.),(7.,-6.),(7.,2.),(9.,4.),(9.,7.),(2.,7.),(2.,4.),(3.,2.),(3.,-6.)]);
        }
    }
}

fn normal_inventory_panel(
    editor: &mut NormalCraft,
    pointer: Vec2,
    available: bool,
    textures: &GpuArt,
    icon: &mut Mesh,
    message: &mut String,
    selected: usize,
    russian:bool,
    font:Option<&Font>,
    probe:bool,
) -> Option<serde_json::Value> {
    let layout = NormalLayout::new(screen_width(), screen_height(), editor.side(), editor.armor_active);
    let k = layout.scale;
    let mut receipt=probe.then(||crate::container_probe264::Frame::new(if editor.side()==2{"inventory"}else{"workbench"},"survival",russian));
    if available && let Some(slot) = layout.target(pointer) {
        let button = if is_mouse_button_pressed(MouseButton::Left) {
            Some(InventoryMouse::Left)
        } else if is_mouse_button_pressed(MouseButton::Right) {
            Some(InventoryMouse::Right)
        } else {
            None
        };
        if let Some(button) = button {
            let before = if slot == InventorySlot::Output {
                editor.preview()
            } else {
                None
            };
            let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            match if shift {
                editor.quick_move(slot)
            } else {
                editor.click(slot, button)
            } {
                Ok(()) => {
                    message.clear();
                    if !shift && let Some(stack) = before {
                        eprintln!(
                            "Atomic survival craft: {} x{}",
                            stack.item.label(),
                            stack.count
                        );
                    }
                }
                Err(e) => *message = e,
            }
        }
    }
    let panel = layout.panel;
    draw_rectangle(
        panel.x,
        panel.y,
        panel.w,
        panel.h,
        Color::from_rgba(29, 31, 42, 247),
    );
    let caption = match (editor.side()==2,russian) {
        (true,true)=>"Инвентарь",(true,false)=>"Inventory",
        (false,true)=>"Верстак",(false,false)=>"Crafting Table",
    };
    draw_text_ex(caption,panel.x+14.*k,panel.y+19.*k,TextParams{font,font_size:(17.*k).round().max(1.) as u16,color:WHITE,..Default::default()});
    // The bundled bitmap font has no arrow glyph.
    let tip = panel.point() + vec2(201., 67.) * k;
    draw_rectangle(tip.x - 21. * k, tip.y - 1.5 * k, 15. * k, 3. * k, WHITE);
    draw_triangle(tip, tip + vec2(-7., 6.) * k, tip - vec2(7., 6.) * k, WHITE);
    let preview = editor.preview();
    let mut hovered = None;
    for (slot, r) in layout.slots() {
        let hover = r.contains(pointer);
        let color = if hover {
            Color::from_rgba(83, 87, 107, 255)
        } else {
            Color::from_rgba(54, 58, 77, 255)
        };
        draw_rectangle(r.x, r.y, r.w, r.h, color);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, k, Color::from_rgba(116, 119, 135, 255));
        if let Some(f)=receipt.as_mut(){
            let (rank,index,family,label)=match slot{
                InventorySlot::Hot(i)=>(0,Some(i),"hot","Hotbar slots"),
                InventorySlot::Bag(i)=>(1,Some(i),"bag","Inventory slots"),
                InventorySlot::Ingredient(i)=>(2,Some(i),"ingredient",if editor.side()==2{"2x2 Crafting input"}else{"3x3 Crafting input"}),
                InventorySlot::Output=>(3,None,"output","Craft result"),
                InventorySlot::Armor(s)=>(4,Some(s.index()),"armor","Equipment slots"),
            };
            f.slot(rank,index,family,label,r,"",false);
        }
        let stack = match slot {
            InventorySlot::Hot(i) => editor.hot[i],
            InventorySlot::Bag(i) => editor.bag[i],
            InventorySlot::Ingredient(i) => editor.ingredients[i / 3][i % 3],
            InventorySlot::Output => preview,
            InventorySlot::Armor(slot) => {
                if editor.equipped[slot.index()].is_none() {
                    draw_empty_armor_slot(slot, r, k, hover);
                }
                editor.equipped[slot.index()]
            }
        };
        if let Some(stack) = stack {
            if hover {
                hovered = Some(stack);
            }
            draw_stack(stack, r.center(), 18. * k, textures, icon);
        }
    }
    if let Some((slot, hint)) = layout.armor_hint(pointer) {
        let label = armor_slot_label(slot,russian);
        let padding = 3.*k;
        let size = (11.*k).round().max(1.) as u16;
        let measured = measure_text(label,font,size,1.);
        let scale = ((hint.w-2.*padding)/measured.width.max(1.))
            .min((hint.h-2.*k)/measured.height.max(1.)).clamp(0.01,1.);
        draw_rectangle(hint.x,hint.y,hint.w,hint.h,Color::from_rgba(17,19,29,255));
        draw_rectangle_lines(hint.x,hint.y,hint.w,hint.h,k,Color::from_rgba(116,119,135,255));
        draw_text_ex(label,hint.center().x-measured.width*scale/2.,
            hint.center().y+(measured.offset_y-measured.height/2.)*scale,
            TextParams{font,font_size:size,font_scale:scale,color:WHITE,..Default::default()});
    }
    // The left of the crafting grid contains no mouse targets. The preview
    // only reads a stack, never equipping, consuming or moving it.
    if let Some(stack) = editor.cursor().or(hovered).or(editor.hot[selected]) {
        let center = panel.point() + vec2(49., 62.) * k;
        let side = 68. * k;
        draw_rectangle(center.x-side/2., center.y-side/2., side, side,
            Color::from_rgba(19, 21, 32, 238));
        crate::motion::inspect(textures, stack.item, center, 60. * k);
    }
    if !message.is_empty() {
        draw_text(
            message,
            panel.x + 13. * k,
            panel.y + 107. * k,
            12. * k,
            LIGHTGRAY,
        );
    }
    if let Some(stack) = editor.cursor() {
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

fn craft_panel(
    station: Station,
    pointer: Vec2,
    click: bool,
    recipes: &[String],
    state: &Survival,
    grid_requested: &mut bool,
) -> Option<usize> {
    let w = (screen_width() - 20.).clamp(140., 588.);
    let h = if state.recipe_visible(5) {
        285.
    } else if state.recipe_visible(4) {
        250.
    } else {
        215.
    };
    let x = (screen_width() - w) / 2.;
    let y = ((screen_height() - h) / 2.).max(0.);
    draw_rectangle(x, y, w, h, Color::from_rgba(22, 24, 31, 248));
    let title = match station {
        Station::Hands => "Hand crafting",
        Station::Workbench => "Crafting table",
    };
    draw_text(title, x + 12., y + 26., 24., WHITE);
    if state.has_positional_grid() {
        let width = 128.0_f32.min(w * 0.43);
        let picker = Rect::new(x + w - width - 9., y + 6., width, 25.);
        let over = picker.contains(pointer);
        draw_rectangle(
            picker.x,
            picker.y,
            picker.w,
            picker.h,
            if over {
                Color::from_rgba(74, 81, 101, 255)
            } else {
                Color::from_rgba(42, 49, 60, 255)
            },
        );
        let caption = if station == Station::Workbench {
            "3x3 grid [G]"
        } else {
            "2x2 grid [G]"
        };
        draw_text(caption, picker.x + 7., picker.y + 17., 15., WHITE);
        *grid_requested = over && click || is_key_pressed(KeyCode::G);
    }
    draw_text(
        if state.recipe_visible(5) {
            "Click recipe or press 1-6 | E / Esc: close"
        } else if state.recipe_visible(4) {
            "Click recipe or press 1-5 | E / Esc: close"
        } else {
            "Click recipe or press 1-4 | E / Esc: close"
        },
        x + 12.,
        y + 46.,
        16.,
        LIGHTGRAY,
    );
    let mut recipe = None;
    for (i, key) in [
        KeyCode::Key1,
        KeyCode::Key2,
        KeyCode::Key3,
        KeyCode::Key4,
        KeyCode::Key5,
        KeyCode::Key6,
    ]
    .into_iter()
    .enumerate()
    {
        if !state.recipe_visible(i) {
            continue;
        }
        let r = &catalog().recipes[i];
        let available = (r.station == Station::Hands || station == Station::Workbench)
            && r.input
                .iter()
                .all(|&(item, n)| state.count(item) >= u16::from(n));
        let row = Rect::new(x + 10., y + 55. + 35. * i as f32, w - 20., 30.);
        let hovered = row.contains(pointer);
        draw_rectangle(
            row.x,
            row.y,
            row.w,
            row.h,
            if hovered {
                Color::from_rgba(57, 66, 79, 255)
            } else {
                Color::from_rgba(42, 49, 60, 255)
            },
        );
        let label = format!("{}  {}", i + 1, recipes[i]);
        draw_text(
            &label,
            row.x + 8.,
            row.y + 20.,
            15.,
            if available { WHITE } else { LIGHTGRAY },
        );
        // Unavailable buttons give a specific reason without consuming materials.
        if click && hovered || is_key_pressed(key) {
            recipe = Some(i);
        }
    }
    recipe
}

fn reserved_layout(width: f32, height: f32) -> (Rect, f32) {
    let k = ((width - 16.) / 560.)
        .min((height - 16.) / 300.)
        .clamp(0.25, 1.);
    let (w, h) = (560. * k, 300. * k);
    (Rect::new((width - w) / 2., (height - h) / 2., w, h), k)
}

fn reserved_cell(panel: Rect, k: f32, i: usize) -> Rect {
    Rect::new(
        panel.x + (16. + 69. * (i % 3) as f32) * k,
        panel.y + (70. + 69. * (i / 3) as f32) * k,
        64. * k,
        64. * k,
    )
}

fn reserved_confirm(panel: Rect, k: f32) -> Rect {
    Rect::new(panel.x + 250. * k, panel.y + 136. * k, 291. * k, 37. * k)
}

fn panel_button(rect: Rect, label: &str, pointer: Vec2, k: f32) {
    let hovered = rect.contains(pointer);
    draw_rectangle(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        if hovered {
            Color::from_rgba(76, 80, 105, 255)
        } else {
            Color::from_rgba(49, 57, 74, 255)
        },
    );
    draw_text(label, rect.x + 8. * k, rect.y + 24. * k, 17. * k, WHITE);
}

fn reserved_panel(
    grid: &mut ReservedGrid,
    state: &mut Survival,
    selected: &mut usize,
    pointer: Vec2,
    input: bool,
    message: &mut String,
) {
    let (panel, k) = reserved_layout(screen_width(), screen_height());
    draw_rectangle(
        panel.x,
        panel.y,
        panel.w,
        panel.h,
        Color::from_rgba(22, 24, 31, 250),
    );
    let x = panel.x + 16. * k;
    let y = panel.y;
    let title = if grid.station == Station::Workbench {
        "Workbench: 3x3"
    } else {
        "Hand crafting: 2x2"
    };
    draw_text(title, x, y + 27. * k, 23. * k, WHITE);
    draw_text(
        "A preview only until Craft. E / Esc closes safely.",
        x,
        y + 49. * k,
        16. * k,
        LIGHTGRAY,
    );
    let hotkeys = [
        KeyCode::Key1,
        KeyCode::Key2,
        KeyCode::Key3,
        KeyCode::Key4,
        KeyCode::Key5,
        KeyCode::Key6,
        KeyCode::Key7,
        KeyCode::Key8,
        KeyCode::Key9,
    ];
    let choice = Rect::new(panel.x + 250. * k, panel.y + 85. * k, 291. * k, 37. * k);
    let confirm = reserved_confirm(panel, k);
    if input {
        if let Some(i) = hotkeys.into_iter().position(is_key_pressed) {
            *selected = i;
        }
        if is_key_pressed(KeyCode::Tab) || is_key_pressed(KeyCode::Right) {
            grid.move_cursor(1, 0);
        }
        if is_key_pressed(KeyCode::Left) {
            grid.move_cursor(-1, 0);
        }
        if is_key_pressed(KeyCode::Down) {
            grid.move_cursor(0, 1);
        }
        if is_key_pressed(KeyCode::Up) {
            grid.move_cursor(0, -1);
        }
        let left = is_mouse_button_pressed(MouseButton::Left);
        let right = is_mouse_button_pressed(MouseButton::Right);
        if is_key_pressed(KeyCode::K) || left && choice.contains(pointer) {
            grid.switch_choice();
            message.clear();
        }
        let hit = (0..9)
            .find(|i| grid.contains_cell(*i) && reserved_cell(panel, k, *i).contains(pointer));
        if let Some(i) = hit.filter(|_| left || right) {
            grid.cursor = i;
        }
        if is_key_pressed(KeyCode::Delete) || right && hit.is_some() {
            grid.clear(grid.cursor);
            message.clear();
        } else if is_key_pressed(KeyCode::Space) || left && hit.is_some() {
            *message = match state.slots[*selected] {
                Some(stack) => match grid.reserve(grid.cursor, stack.item, state.count(stack.item))
                {
                    Ok(()) => String::new(),
                    Err(e) => e.into(),
                },
                None => "Selected hotbar slot is empty".into(),
            };
        }
        if is_key_pressed(KeyCode::Enter) || left && confirm.contains(pointer) {
            *message = match state.craft_reserved_shape(grid.shape, grid.station, grid.choice) {
                Ok(()) => {
                    let result = grid.choice.label();
                    let amount = grid.recipe().count;
                    eprintln!("Atomic crafting grid: crafted {result}");
                    grid.shape = [[None; 3]; 3];
                    if amount > 1 {
                        format!("Crafted {result} x{amount}")
                    } else {
                        format!("Crafted {result}")
                    }
                }
                Err(e) => e.into(),
            };
        }
    }

    for i in (0..9).filter(|i| grid.contains_cell(*i)) {
        let cell = reserved_cell(panel, k, i);
        draw_rectangle(
            cell.x,
            cell.y,
            cell.w,
            cell.h,
            if i == grid.cursor || cell.contains(pointer) {
                Color::from_rgba(76, 80, 105, 255)
            } else {
                Color::from_rgba(43, 48, 62, 255)
            },
        );
        if i == grid.cursor {
            draw_rectangle_lines(cell.x, cell.y, cell.w, cell.h, 2. * k, LIGHTGRAY);
        }
        if let Some(item) = grid.shape[i / 3][i % 3] {
            let label: String = item.label().chars().take(11).collect();
            draw_text(&label, cell.x + 3. * k, cell.y + 36. * k, 11. * k, WHITE);
        }
    }
    let right = panel.x + 250. * k;
    let selected_item = state.slots[*selected]
        .map(|s| s.item.label())
        .unwrap_or("Empty");
    draw_text(
        &format!("Hotbar [{}]: {selected_item}", selected.saturating_add(1)),
        right,
        y + 73. * k,
        16. * k,
        LIGHTGRAY,
    );
    let recipe = grid.recipe();
    let unpack = recipe.source == GridSource::Storage && !recipe.output.is_compacted();
    let prompt = if unpack {
        format!("Recipe [K]: {} x{}", recipe.output.label(), recipe.count)
    } else {
        format!("Recipe [K]: {}", recipe.output.label())
    };
    panel_button(choice, &prompt, pointer, k);
    panel_button(
        confirm,
        if unpack {
            "Unpack [Enter]"
        } else {
            "Craft [Enter]"
        },
        pointer,
        k,
    );
    draw_text(
        "1-9: choose hotbar ingredient",
        right,
        y + 197. * k,
        15. * k,
        LIGHTGRAY,
    );
    draw_text(
        "Click or Space: reserve one",
        right,
        y + 218. * k,
        15. * k,
        LIGHTGRAY,
    );
    draw_text(
        "Right click / Delete: clear",
        right,
        y + 239. * k,
        15. * k,
        LIGHTGRAY,
    );
    draw_text(
        "Tab/arrows: move cell focus",
        right,
        y + 260. * k,
        15. * k,
        LIGHTGRAY,
    );
    if !message.is_empty() {
        draw_text(message, x, y + 288. * k, 15. * k, WHITE);
    } else if recipe.source == GridSource::Storage {
        draw_text(
            "Workbench packs. Crafting grids unpack.",
            x,
            y + 288. * k,
            15. * k,
            LIGHTGRAY,
        );
    }
}

type FurnaceAction = (FurnaceSlot, bool);
const FURNACE_BUTTONS: [(FurnaceAction, KeyCode, &str); 5] = [
    (
        (FurnaceSlot::RawIron, true),
        KeyCode::Key1,
        "1  Add raw iron",
    ),
    ((FurnaceSlot::Coal, true), KeyCode::Key2, "2  Add coal"),
    (
        (FurnaceSlot::Ingot, false),
        KeyCode::Key3,
        "3  Take iron ingot",
    ),
    (
        (FurnaceSlot::RawIron, false),
        KeyCode::Key4,
        "4  Return raw iron",
    ),
    ((FurnaceSlot::Coal, false), KeyCode::Key5, "5  Return coal"),
];

fn furnace_layout(width: f32, height: f32) -> (Rect, f32) {
    let k = ((width - 16.) / 540.)
        .min((height - 16.) / 292.)
        .clamp(0.25, 1.);
    let (w, h) = (540. * k, 292. * k);
    (Rect::new((width - w) / 2., (height - h) / 2., w, h), k)
}

fn furnace_button(frame: Rect, scale: f32, ordinal: usize) -> Rect {
    Rect::new(
        frame.x + 14. * scale,
        frame.y + (103. + 33. * ordinal as f32) * scale,
        frame.w - 28. * scale,
        29. * scale,
    )
}

fn furnace_panel(
    cell: Cell,
    pointer: Vec2,
    input: bool,
    state: &Survival,
    message: &str,
) -> Option<FurnaceAction> {
    let f = state.furnace(cell)?;
    let rule = FurnaceRule::practice();
    let (frame, k) = furnace_layout(screen_width(), screen_height());
    let x = frame.x + 14. * k;
    let y = frame.y;
    draw_rectangle(
        frame.x,
        frame.y,
        frame.w,
        frame.h,
        Color::from_rgba(22, 24, 31, 250),
    );
    draw_text("Furnace", x, y + 26. * k, 24. * k, WHITE);
    let pockets = format!(
        "Raw iron: {}   Coal: {}   Ingots: {}",
        f.count(FurnaceSlot::RawIron),
        f.count(FurnaceSlot::Coal),
        f.count(FurnaceSlot::Ingot)
    );
    draw_text(&pockets, x, y + 47. * k, 17. * k, LIGHTGRAY);
    let meters = format!(
        "Cook: {}/{} ticks     Fuel: {} ticks",
        f.cooking(),
        rule.recipe_ticks(),
        f.burn()
    );
    draw_text(&meters, x, y + 67. * k, 16. * k, LIGHTGRAY);
    let width = frame.w - 28. * k;
    draw_rectangle(
        x,
        y + 76. * k,
        width,
        6. * k,
        Color::from_rgba(50, 56, 70, 255),
    );
    draw_rectangle(
        x,
        y + 76. * k,
        width * f32::from(f.cooking()) / f32::from(rule.recipe_ticks()),
        6. * k,
        Color::from_rgba(244, 179, 104, 255),
    );
    draw_text(
        "One item per action. E / Esc: close",
        x,
        y + 97. * k,
        15. * k,
        LIGHTGRAY,
    );
    let mut activate = None;
    for (i, ((slot, into), key, label)) in FURNACE_BUTTONS.into_iter().enumerate() {
        let button = furnace_button(frame, k, i);
        let got = match slot {
            FurnaceSlot::RawIron => state.count(Item::RawIron) > 0,
            FurnaceSlot::Coal => state.count(Item::Coal) > 0,
            FurnaceSlot::Ingot => false,
        };
        let available = if into {
            got && f.count(slot) < 64
        } else {
            f.count(slot) > 0
        };
        let hover = button.contains(pointer);
        draw_rectangle(
            button.x,
            button.y,
            button.w,
            button.h,
            if available && hover {
                Color::from_rgba(72, 81, 102, 255)
            } else if available {
                Color::from_rgba(50, 58, 75, 255)
            } else {
                Color::from_rgba(38, 42, 52, 255)
            },
        );
        draw_text(
            label,
            button.x + 9. * k,
            button.y + 19. * k,
            16. * k,
            if available { WHITE } else { GRAY },
        );
        if available
            && input
            && (is_key_pressed(key) || hover && is_mouse_button_pressed(MouseButton::Left))
        {
            activate = Some((slot, into));
        }
    }
    if !message.is_empty() {
        draw_text(message, x, y + 284. * k, 15. * k, LIGHTGRAY);
    }
    activate
}

/// Creates the first real survival save in a freshly reserved Atomic directory.
pub fn write_exploration_world(path:&std::path::Path, seed:i64)->Result<(),crate::Failure>{
    if path.try_exists()?{return Err("World already exists".into())}
    let (w,s)=Survival::for_exploration(seed)?;s.save(&w,path)
}
pub fn write_starter_world(path: &std::path::Path) -> Result<(), crate::Failure> {
    if path.try_exists()? {
        return Err(
            std::io::Error::new(std::io::ErrorKind::AlreadyExists, "World already exists").into(),
        );
    }
    let (world, state) = Survival::new_ordinary()?;
    state.save(&world, path)
}

pub async fn play(path: PathBuf, texture: Option<PathBuf>) {
    play_in_menu(path, texture, false, false, None).await
}

pub async fn play_in_menu(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    practice: bool,
    rules: Option<Arc<RuleSet>>,
) {
    play_with_view(
        path,
        texture,
        return_to_client,
        practice,
        rules,
        crate::ClientView::default(),
    )
    .await
}

pub async fn play_with_view(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    practice: bool,
    rules: Option<Arc<RuleSet>>,
    view: crate::ClientView,
) {
    play_with_art(
        path,
        texture,
        return_to_client,
        practice,
        rules,
        view,
        ArtInput::default(),
    )
    .await
}

pub async fn play_with_art(
    path: PathBuf,
    texture: Option<PathBuf>,
    return_to_client: bool,
    practice: bool,
    rules: Option<Arc<RuleSet>>,
    view: crate::ClientView,
    art: ArtInput,
) {
    play_with_art_and_font(path,texture,return_to_client,practice,rules,view,art,None).await
}

pub async fn play_with_art_and_font(
    path: PathBuf, texture: Option<PathBuf>, return_to_client: bool, practice: bool,
    rules: Option<Arc<RuleSet>>, view: crate::ClientView, art: ArtInput, ui_font: Option<&Font>,
) {
    play_with_profile(path, texture, return_to_client, practice, rules, view, art, ui_font, None).await
}

fn death_panel(view:crate::ClientView,font:Option<&Font>,ready:bool,error:&str,probe:bool)->(bool,bool,Option<serde_json::Value>) {
    set_default_camera();
    draw_rectangle(0.,0.,screen_width(),screen_height(),Color::from_rgba(38,9,26,200));
    let w=screen_width();let h=screen_height();
    let ru=view.russian && font.is_some();
    let text=|t:&str,y:f32,size:u16,col:Color|{
        let dims=measure_text(t,font,size,1.);
        let k=((w-20.)/dims.width.max(1.)).min(1.);
        draw_text_ex(t,(w-dims.width*k)/2.,y,TextParams{font,font_size:size,font_scale:k,color:col,..Default::default()});
    };
    text(if ru{"Вы погибли"}else{"You died"},h*0.34,44,WHITE);
    text(if ru{"Вещи остались на месте смерти"}else{"Your items stay where you died"},h*0.34+32.,19,LIGHTGRAY);
    let (mut go,mut leave)=(false,false);
    let mut controls=Vec::new();
    for (i,label) in [if ru{"Возродиться"}else{"Respawn"},if ru{"Сохранить и выйти в главное меню"}else{"Save and Quit to Title"}].into_iter().enumerate(){
        let r=Rect::new(w*0.5-(w*0.46).min(148.),h*0.50+i as f32*52.,(w*0.92).min(296.),42.);
        if probe {controls.push(serde_json::json!({"id":if i==0{"death.respawn"}else{"death.save_quit"},"label":label,"rect":[r.x,r.y,r.w,r.h],"enabled":ready}));}
        let hover=r.contains(Vec2::from(mouse_position()));let active=ready && hover;
        draw_rectangle(r.x,r.y,r.w,r.h,if active{Color::from_rgba(103,86,125,255)}else{Color::from_rgba(67,53,81,255)});
        draw_rectangle_lines(r.x,r.y,r.w,r.h,1.,Color::from_rgba(153,127,163,255));
        let dims=measure_text(label,font,19,1.);
        let k=((r.w-14.)/dims.width.max(1.)).min(1.);
        draw_text_ex(label,r.x+(r.w-dims.width*k)/2.,r.y+27.,TextParams{font,font_size:19,font_scale:k,color:if ready{WHITE}else{GRAY},..Default::default()});
        if ready && (hover && is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(if i==0{KeyCode::Enter}else{KeyCode::Escape})) {if i==0{go=true;}else{leave=true;}}
    }
    if !error.is_empty(){text(if ru{"Не удалось сохранить мир"}else{"Could not save the world"},h*0.50+132.,16,ORANGE);}
    (go,leave,probe.then(||serde_json::json!({"screen":"death","language":if ru{"ru"}else{"en"},"controls":controls})))
}

pub async fn play_with_profile(
    path: PathBuf, texture: Option<PathBuf>, return_to_client: bool, practice: bool,
    rules: Option<Arc<RuleSet>>, mut view: crate::ClientView, art: ArtInput, ui_font: Option<&Font>,
    skin: Option<&image::RgbaImage>,
) {
    // The ordinary world is locked to its 26.4 rules, not an optional 26.3 teaching file.
    let opening_started = std::time::Instant::now();
    let opening = if practice {
        Survival::open_mode(&path, true, rules)
    } else {
        Survival::open(&path)
    };
    let (mut world, mut state) = match opening {
        Ok(game) => game,
        Err(e) => {
            if !practice && std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1") {
                // Receipt for deliberately corrupted disposable test copies. Do
                // not print raw error details, user paths or file contents.
                eprintln!("Atomic GUI ordinary open rejected: validation failed");
            }
            app::error_screen(&e.to_string()).await;
            return;
        }
    };
    let mut message = String::new();
    let legacy = texture.and_then(|path| match read_texture(&path) {
        Ok(pixels) => Some(pixels),
        Err(_) => {
            message = "External texture unavailable; using Atomic grass".into();
            None
        }
    });
    let mut textures = if practice {
        GpuArt::new(&art, legacy.as_ref())
    } else {
        GpuArt::new_with_ordinary_shared(&art, legacy.as_ref())
    };
    let mut icon = hotbar::icon_mesh();
    let mut drop_sprites = Vec::new();
    if world.terrain.is_some(){textures.load_native_tiles();}
    let hud=world.terrain.is_some().then(crate::hud_hybrid264::Hud::load);
    let mut notice=crate::hud_hybrid264::Notice::default();
    let terrain_shader=world.terrain.is_some().then(crate::seeded_visual264::terrain_material);
    let mut geometry = app::SceneMesh::new(&world, &textures);
    let mut player = Player::for_opened_survival_world(&world);
    let (mut yaw,mut pitch)=crate::exploration264::opening_angles(&world,player.eye());
    let mut captured = !practice && return_to_client && !state.awaiting_respawn();
    let mut debug_overlay=false;
    let mut previous_death_frame=None;
    let mut gameplay_pointer=crate::gameplay_pointer::GameplayPointer::new(!practice,captured);
    let mut menu = None;
    let mut editor: Option<NormalCraft> = None;
    let mut thermal_editor: Option<normal_furnace_view::Editor> = None;
    if !practice {
        if let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            macroquad::rand::srand(now.as_nanos() as u64);
        }
    }
    let mut grid = ReservedGrid::default();
    let mut selected=state.selected_slot();
    let mut last_selection=state.has_saved_selected().then(get_time);
    let mut tick_carry = 0_f64;
    let mut previous_vitals=state.vitals();
    let mut previous_food_frame=None;
    let mut previous_visible_stack=None;
    let mut food_use=crate::survival::FoodUse::default();
    let in_hand = |state: &Survival, i: usize| state.slots[i].map(|s| Held::Stack(s.item));
    let mut avatar = crate::motion::Avatar::new(skin);
    let mut motion = Motion::new(player.position(), yaw, pitch, in_hand(&state, selected));
    motion.apply_view(view);
    let gui_probe = std::env::var("ATOMIC_GUI_PROBE").as_deref() == Ok("1");
    let mut previous_container=None;
    let hotbar_probe=gui_probe&&std::env::var("ATOMIC_TEST_HOTBAR").as_deref()==Ok("1");
    let mut previous_hotbar=None;
    let geo_world = !practice && world.deep_geology;
    let mut seed_label=world.terrain.as_ref().map(|t| if view.russian&&ui_font.is_some(){format!("Мир Atomic · сид {}",t.seed())}else{format!("Atomic world · seed {}",t.seed())});
    let mut previous_view=None;
    let sight_trace=gui_probe && world.terrain.is_some() && std::env::var("ATOMIC_TEST_SIGHT").as_deref()==Ok("1");
    let mut last_trace=-1f64;
    let walk_receipts = sight_trace && world.terrain.as_ref().is_some_and(|t|t.seed()==2792);
    let mut previous_forward=false;
    let mut report_geo_frame = gui_probe && geo_world;
    let mut probe=crate::exploration264::FrameProbe::new(&world);
    let mut dead_since=None::<f64>;
    let mut clear_input=false;
    let recipes: Vec<_> = catalog().recipes.iter().map(recipe_label).collect();
    // The collision/render delta remains bounded. Ordinary streamed worlds
    // use a separate 20Hz elapsed service clock for actual world ticks.
    let mut world_clock=WorldClock::default();
    let mut sampled=Instant::now();
    let mut clock_trace_elapsed=Duration::ZERO;
    let mut clock_trace_ticks=0u64;
    let mut clock_trace_frames=0u64;
    let mut clock_trace_discarded=0u64;
    loop {
        if state.awaiting_respawn() {
            geometry.poll(&mut world,&textures,player.position().to_array());
            let start=*dead_since.get_or_insert_with(||{
                gameplay_pointer.set(false);
                if gui_probe {eprintln!("Atomic death screen: pending");}
                get_time()
            });
            // No world, inventory, movement, mouse-look or hotbar update on a death screen.
            // The new press requirement + short delay prevents the killing click becoming Respawn.
            let flat=vec3(yaw.sin(),0.,-yaw.cos());
            let camera=view.camera(player.eye(),flat*pitch.cos()+Vec3::Y*pitch.sin());
            clear_background(Color::from_rgba(96,115,140,255));
            crate::seeded_visual264::between(&camera,geometry.iter(),terrain_shader.as_ref());
            app::draw_gates(&world,&textures);
            crate::motion::draw_drops(state.drops.iter().map(|d|(d.cell,d.item)).chain(state.death_drops()),&textures,&camera,&mut drop_sprites);
            crate::seeded_visual264::water_after_entities(&camera,geometry.iter(),terrain_shader.as_ref());
            let (go,leave,receipt)=death_panel(view,ui_font,get_time()-start>=1.,&message,gui_probe);
            // Present the death view before a modal respawn can move the world
            // and its active geometry to a different streaming rectangle.
            next_frame().await;
            geometry.presented(&world,player.position().to_array(),player.flying);
            if let Some(receipt)=receipt && previous_death_frame.as_ref()!=Some(&receipt){
                eprintln!("Atomic menu frame: {receipt}");
                previous_death_frame=Some(receipt);
            }
            if leave {
                match state.save(&world,&path) { Ok(())=>return,Err(e)=>message=format!("Save failed: {e}") }
            } else if go {
                // Save as dead before switching. A failed second write leaves the previous
                // dead save and all pending stacks intact, so the action may be retried.
                let old_life=state.respawn_checkpoint(&world);
                if let Some((p,y,a))=state.respawn(&mut world) {
                    match state.save(&world,&path) {
                        Ok(())=>{
                            player=p; yaw=y; pitch=a; selected=state.selected_slot(); tick_carry=0.; world_clock=WorldClock::default(); message.clear();
                            last_selection=None; motion.reset(player.position(),yaw,pitch,in_hand(&state,selected));
                            clear_input=true; captured=true; gameplay_pointer.set(true);
                            previous_vitals=state.vitals();dead_since=None;
                            if gui_probe {eprintln!("Atomic respawn: saved feet={:?} health=20 food=20",player.position());}
                        }
                        Err(e)=>{state.undo_respawn(&mut world,old_life);message=format!("Save failed: {e}");}
                    }
                }
            }
            // If respawn (or its rollback) explicitly recentered the world,
            // consume that delta before any subsequent death or gameplay view.
            if go {geometry.poll(&mut world,&textures,player.position().to_array());}
            // Modal death and synchronous respawn relocation never accrue debt.
            sampled=Instant::now();
            continue;
        }
        previous_death_frame=None;
        if clear_input {
            // Discard mouse delta and held gameplay inputs until released, after the UI click.
            // Keep drawing and the ordinary tick clock running even if an old key is stuck.
            clear_input=crate::controls264::ACTIONS.iter().any(|(a,_)|crate::controls264::active().down(*a))
                || is_key_down(KeyCode::Enter) || is_mouse_button_down(MouseButton::Left);
        }
        let pause_requested = view.pause_menu.is_some() && (return_to_client || !practice)
            && menu.is_none()
            && (!captured || !practice)
            && is_key_pressed(KeyCode::Escape);
        if !pause_requested && (return_to_client || !practice)
            && menu.is_none()
            && (!captured || !practice)
            && is_key_pressed(KeyCode::Escape)
        {
            food_use.cancel();
            gameplay_pointer.set(false);
            match crate::client_nav::ask_return(view).await {
                crate::client_nav::ReturnChoice::Stay => {}
                crate::client_nav::ReturnChoice::Leave => return,
                crate::client_nav::ReturnChoice::Save => {player.remember(&mut world,yaw,pitch);match state.save(&world, &path) {
                    Ok(()) => return,
                    Err(e) => message = format!("Save failed: {e}"),
                }},
            }
            view=view.resumed();
            if view.pause_menu.is_some(){motion.apply_view(view);}
            seed_label=world.terrain.as_ref().map(|t| if view.russian&&ui_font.is_some(){format!("Мир Atomic · сид {}",t.seed())}else{format!("Atomic world · seed {}",t.seed())});
            gameplay_pointer.set(captured);
            motion.reset(player.position(), yaw, pitch, in_hand(&state, selected));
            if !practice {
                sampled=Instant::now();
                continue;
            }
        }
        let mut switched = clear_input || pause_requested;
        let dt = if pause_requested {0.} else {get_frame_time().clamp(0., 0.1)};
        tick_carry += f64::from(dt) * 20.;
        let motion_ticks = tick_carry as u16;
        tick_carry -= f64::from(motion_ticks);
        let now=Instant::now();
        let elapsed=now.saturating_duration_since(sampled);
        sampled=now;
        let stream_clock=!practice && world.is_streaming();
        let ticks=if stream_clock {world_clock.elapsed(elapsed,!pause_requested)}else{motion_ticks};
        if stream_clock && gui_probe && !pause_requested {
            clock_trace_elapsed+=elapsed;
            clock_trace_ticks+=u64::from(ticks);
            clock_trace_frames+=1;
            if elapsed>Duration::from_secs(2){clock_trace_discarded+=1;}
            if clock_trace_elapsed>=Duration::from_secs(1) {
                eprintln!("Atomic world clock: {}",serde_json::json!({
                    "elapsed_ms":clock_trace_elapsed.as_secs_f64()*1000.,"ticks":clock_trace_ticks,
                    "frames":clock_trace_frames,"suspensions":clock_trace_discarded,
                    "container_open":menu.is_some(),
                }));
                clock_trace_elapsed=Duration::ZERO;clock_trace_ticks=0;clock_trace_frames=0;clock_trace_discarded=0;
            }
        }
        let escape = !pause_requested && is_key_pressed(KeyCode::Escape);
        use crate::controls264::Action as Bind;
        let binds=crate::controls264::active();
        let e=!clear_input && binds.pressed(Bind::Inventory);
        if let Some((_, resume)) = menu {
            if escape || e {
                let closing = editor
                    .as_ref()
                    .map_or(Ok(()), |active| active.close(&mut state))
                    .and_then(|_| {
                        thermal_editor
                            .as_mut()
                            .map_or(Ok(()), |active| active.close(&mut state))
                    });
                if let Err(e) = closing {
                    message = e;
                    switched = true;
                } else {
                    if editor.take().is_some() {
                        eprintln!("Atomic survival inventory: closed");
                    }
                    thermal_editor.take();
                    menu = None;
                    grid = ReservedGrid::default();
                    captured = resume;
                    gameplay_pointer.set(captured);
                    switched = true;
                }
            }
        } else if escape && captured {
            captured = false;
            gameplay_pointer.set(false);
            switched = true;
        } else if !pause_requested && is_key_pressed(KeyCode::Enter) && !captured && !state.vitals_dead() {
            captured = true;
            gameplay_pointer.set(true);
            switched = true;
        }
        let (mx, my) = mouse_position();
        let pointer = vec2(mx, my);
        let click = is_mouse_button_pressed(MouseButton::Left);
        let bar = BarLayout::new(vec2(screen_width(), screen_height()));
        if captured && !switched {
            let d = mouse_delta_position();
            yaw = (yaw - d.x * screen_width() * 0.0016).rem_euclid(std::f32::consts::TAU);
            pitch = (pitch + d.y * screen_height() * 0.0016).clamp(-1.54, 1.54);
        }
        let flat = vec3(yaw.sin(), 0., -yaw.cos());
        let look = flat * pitch.cos() + Vec3::Y * pitch.sin();
        if captured && !switched && !e {
            let dir = flat * binds.axis(Bind::Forward,Bind::Back)
                + flat.cross(Vec3::Y) * binds.axis(Bind::Right,Bind::Left);
            if practice {
                player.tick(&world, dir, binds.pressed(Bind::Jump), dt);
            } else {
                if world.is_streaming(){state.advance_vitals_player_actions(&mut player,&world,dir,binds.sample(Bind::Jump),get_frame_time());}
                else{state.advance_vitals_player(&mut player,&world,dir,binds.pressed(Bind::Jump),dt);}
                // Read-only input probe in an opted-in QA world. The GPU may
                // take longer than an entire synthetic tap between two frames.
                // Record the actual consumed key and its post-physics feet;
                // never enqueue a movement, alter dt, or move the character.
                if walk_receipts {
                    let forward=binds.down(Bind::Forward);
                    if forward || previous_forward {
                        let p=player.position();
                        eprintln!("Atomic walk input: {} {:.4} {:.4} {:.4}", u8::from(forward),p.x,p.y,p.z);
                    }
                    previous_forward=forward;
                }
            }
        }
        if world.is_streaming() && !(captured&&!switched&&!e) {player.suspend_v2_input();}
        geometry.poll(&mut world,&textures,player.position().to_array());
        // Multi-tick hitches may contain the exact -20/reset boundary.
        // When tracing, retain each real air transition, not a lossy sample
        // at the end of the batch. Calling the same one-tick routine does
        // not add a tick or alter its fixed wet/health domain.
        let mut tick_air=|batch| {
            let air_before=state.air_supply();
            state.tick_air(&world,&player,batch);
            if gui_probe && air_before!=state.air_supply(){
                if let Some(air)=state.air_supply(){
                    eprintln!("Atomic survival air: supply={air} submerged={} health={:.4}",
                        state.air_meter(&world,&player).is_some(),state.vitals().map_or(0.,|v|v.health));
                }
            }
        };
        if stream_clock && gui_probe {for _ in 0..ticks {tick_air(1);}}
        else {tick_air(ticks);}
        if state.has_death_lifecycle() {
            state.tick_vitals(ticks);
            if state.vitals_dead() {
                let mut loose=editor.take().map(|e|e.surrender(&mut state)).unwrap_or_default();
                if let Some(stack)=thermal_editor.take().and_then(|e|e.cursor()) {loose.push(stack);}
                if state.record_death(player.position(),loose) {
                    food_use.cancel();
                    player.remember(&mut world,yaw,pitch);
                    captured=false; gameplay_pointer.set(false);menu=None;grid=ReservedGrid::default();
                    message.clear();
                    if let Err(e)=state.save(&world,&path){message=format!("Save failed: {e}");}
                    if gui_probe {eprintln!("Atomic death recorded: feet={:?} stacks={} xp_sites={}",player.position(),state.death_drops().count(),state.death_xp_sites().count());}
                    continue;
                }
            }
        }
        if state.vitals_dead() {
            captured=false;
            gameplay_pointer.set(false);
            message="Death recorded. Respawn is not implemented; Esc to save/return.".into();
        }
        let eye = player.eye();
        let slab_target = if practice {
            None
        } else {
            ordinary_target(&world, eye.to_array().map(f64::from), look.to_array().map(f64::from))
        };
        let target = if practice {
            hit(&world, eye.to_array(), look.to_array(), 5.)
        } else {
            slab_target.map(|s| {
                (
                    s.cell,
                    s.hit.face.map(|f| {
                        let mut c = s.cell;
                        c[f.axis] += if f.positive { 1 } else { -1 };
                        c
                    }),
                )
            })
        };
        if sight_trace && last_trace+0.24<get_time() && menu.is_none() && captured {
            last_trace=get_time();
            let foot=player.position();let cell=target.map(|(c,_)|c).unwrap_or([i32::MIN;3]);
            eprintln!("Atomic sight: {:.4} {:.4} {:.4} {:.5} {:.5} {} {} {}",foot.x,foot.y,foot.z,yaw,pitch,cell[0],cell[1],cell[2]);
            if let Some((a,Some(n)))=target {
                eprintln!("Atomic placement ray: slot={selected} item={} anchor={},{},{} neighbor={},{},{}",state.slots[selected].map_or("empty", |v|v.item.label()),a[0],a[1],a[2],n[0],n[1],n[2]);
            }
        }
        let normal_station = if !practice && menu.is_none() && !switched && !state.vitals_dead() {
            if e {
                Some(Station::Hands)
            } else if captured
                && binds.pressed(Bind::Use)
                && target.is_some_and(|(c, _)| world.material(c) == Some(Material::CraftingTable))
            {
                Some(Station::Workbench)
            } else {
                None
            }
        } else {
            None
        };
        let normal_furnace = if !practice
            && menu.is_none()
            && !switched
            && captured
            && !e
            && binds.pressed(Bind::Use)
        {
            target
                .map(|(cell, _)| cell)
                .filter(|c| state.thermal.contains_key(c))
        } else {
            None
        };
        if let Some(cell) = normal_furnace {
            thermal_editor = Some(normal_furnace_view::Editor::new(cell));
            menu = Some((Overlay::NormalFurnace, captured));
            captured = false;
            gameplay_pointer.set(false);
            switched = true;
            message.clear();
            eprintln!("Atomic normal furnace: opened {cell:?}");
            if let Some(f) = state.thermal.get(&cell) {
                if f.station() != crate::thermal264::Station::Furnace {
                    eprintln!("Atomic normal station: {:?} opened {cell:?}", f.station());
                }
            }
        } else if let Some(station) = normal_station {
            editor = Some(NormalCraft::new(&state, station));
            menu = Some((Overlay::NormalInventory, captured));
            captured = false;
            gameplay_pointer.set(false);
            switched = true;
            message.clear();
            eprintln!("Atomic survival inventory: {station:?}");
        } else if practice && menu.is_none() && !switched && e {
            let overlay = match target {
                Some((cell, _)) if state.furnace(cell).is_some() => {
                    eprintln!("Atomic furnace: opened");
                    message.clear();
                    Overlay::Furnace(cell)
                }
                Some((cell, _)) if world.material(cell) == Some(Material::CraftingTable) => {
                    Overlay::Craft(Station::Workbench)
                }
                _ => Overlay::Craft(Station::Hands),
            };
            menu = Some((overlay, captured));
            captured = false;
            gameplay_pointer.set(false);
            switched = true;
        }
        if menu.is_none() && !switched {
            let next = bar.select(
                selected,
                captured,
                |k| binds.slot_pressed(k),
                mouse_wheel().1,
                click.then_some(pointer),
            );
            if next != selected {
                selected = next;
                state.remember_selected(&world,selected);
                last_selection = Some(get_time());
            }
        }
        let active = captured && !switched && menu.is_none();
        // Existing block interactions have priority over beginning food use.
        use crate::survival::FoodUseResult;
        let food_before=state.vitals();
        let food_result=food_use.advance(&mut state, selected,
            active && !practice && !player.flying && !binds.down(Bind::Attack),
            binds.pressed(Bind::Use) && !target.is_some_and(|(cell,_)|world.gate(cell).is_some()),
            binds.down(Bind::Use),ticks);
        match food_result {
            FoodUseResult::Eating{item,remaining,total} => {
                if binds.pressed(Bind::Use) && gui_probe {
                    eprintln!("Atomic survival food start: {} duration={total}",item.label());
                }
                message=format!("Eating {}: {}/{} ticks",item.label(),total-remaining,total);
            }
            FoodUseResult::Eaten{item,remainder}=>{
                if gui_probe {
                    eprintln!("Atomic survival food complete: {} remainder={}",item.label(),remainder.map_or("none",|i|i.label()));
                    if let (Some(before),Some(after))=(food_before,state.vitals()) {
                        eprintln!("Atomic survival food transaction: item={} before_health={:.6} before_food={} before_saturation={:.6} before_exhaustion={:.6} after_health={:.6} after_food={} after_saturation={:.6} after_exhaustion={:.6}",
                            item.label(),before.health,before.food,before.saturation,before.exhaustion,
                            after.health,after.food,after.saturation,after.exhaustion);
                    }
                }
                message=format!("Ate {}",item.label());
            }
            FoodUseResult::Full=>message="Food level already full".into(),
            FoodUseResult::Cancelled=>{
                if gui_probe {eprintln!("Atomic survival food cancelled");}
                if message.starts_with("Eating ") {message.clear();}
            }
            FoodUseResult::Idle=>{}
        }
        // Recovery flight has no physical support or normal jump context.
        let held = active && (practice || !player.flying) && !food_result.handled() && binds.down(Bind::Attack);
        if active && !practice {
            avatar.controls(binds);
            if is_key_pressed(KeyCode::F3){debug_overlay=!debug_overlay;}
        }
        if active && view.legacy_bobbing_shortcut(practice,binds) && is_key_pressed(KeyCode::F7) {
            motion.bobbing = !motion.bobbing;
            message = if motion.bobbing { "View bobbing on" } else { "View bobbing off" }.into();
        }
        let supported = active && dry_grounded(&player, &world);
        let grounded = !held || practice || supported;
        // Observe the exact pre-edit ray only in native acceptance probes.
        let observed_break = if gui_probe && !practice && held {
            target.and_then(|(cell, _)| world.block_at(cell).map(|m| (cell, crate::ordinary_hud264::target_key(m))))
        } else {
            None
        };
        let existing_drops = state.drops.len();
        let work = if pause_requested { Mining::Idle } else { state.mine_with_grounded(
            &mut world,
            target.map(|(cell, _)| cell),
            held,
            selected,
            ticks,
            grounded,
        ) };
        // Read-only witness for native seed-2 armor, seed-42 pointer and seed-2792 food:
        // compare actual game button edges to the driver's OS pointer receipt.
        // Neither observation nor its successful receipt enables gameplay input.
        if sight_trace && world.terrain.as_ref().is_some_and(|t|matches!(t.seed(),2|42|2792))
            && (is_mouse_button_pressed(MouseButton::Right) || is_mouse_button_released(MouseButton::Right)
             || is_mouse_button_pressed(MouseButton::Left) || is_mouse_button_released(MouseButton::Left)) {
            eprintln!("Atomic native pointer edge: left_pressed={} left_released={} left_down={} right_pressed={} right_released={} right_down={} bind_attack_pressed={} bind_attack_down={} bind_use_pressed={} bind_use_down={} captured={captured} switched={switched} active={active} slot={selected} held={} food_handled={} target={target:?} mining={work:?}",
                is_mouse_button_pressed(MouseButton::Left),is_mouse_button_released(MouseButton::Left),is_mouse_button_down(MouseButton::Left),
                is_mouse_button_pressed(MouseButton::Right),is_mouse_button_released(MouseButton::Right),is_mouse_button_down(MouseButton::Right),
                binds.pressed(Bind::Attack),binds.down(Bind::Attack),binds.pressed(Bind::Use),binds.down(Bind::Use),held,food_result.handled());
        }
        let mut action = match &work {
            Mining::Progress(..) => MotionAction::Mining,
            Mining::Broken => MotionAction::Broken,
            Mining::Idle if active && binds.pressed(Bind::Attack) && target.is_none() => MotionAction::Miss,
            _ => MotionAction::Idle,
        };
        let mut changed_cell=None;
        let (edited, progress) = match work {
            Mining::Progress(a, b) => (false, f32::from(a) / f32::from(b)),
            Mining::Broken => {
                if let Some((cell, key)) = observed_break {
                    eprintln!("Atomic GUI ordinary broken: {key} at {cell:?}");
                }
                changed_cell=target.map(|(c,_)|c);
                (true, 0.)
            },
            Mining::Failed(e) => {
                message = e;
                (false, 0.)
            }
            Mining::Idle => {
                let click = captured && !switched && !food_result.handled() && binds.pressed(Bind::Use);
                let mut changed = false;
                if click && let Some((anchor, prev)) = target {
                    if world.gate(anchor).is_some() {
                        message = match world.use_gate(anchor, player.body()) {
                            Some(open) => {
                                action = MotionAction::Used;
                                eprintln!(
                                    "Atomic gate: {} at {anchor:?}",
                                    if open { "open" } else { "closed" }
                                );
                                if open {
                                    "Gate open".into()
                                } else {
                                    "Gate closed".into()
                                }
                            }
                            None => "Step clear before closing the gate".into(),
                        };
                    } else if state.slots[selected].is_some_and(|s| s.item == Item::CobblestoneSlab)
                    {
                        changed_cell=slab_target.and_then(|select|crate::slab_practice::plan(&world,select).map(|(c,_)|c));
                        changed = slab_target.is_some_and(|select| {
                            state.place_slab(&mut world, select, selected, player.body())
                        });
                        if changed {
                            eprintln!("Atomic survival: slab placed");
                            message = "Cobblestone slab placed".into();
                        }
                    } else if let Some(cell) = prev {
                        changed_cell=Some(cell);
                        if state.slots[selected].is_some_and(|s| s.item == Item::OakFenceGate) {
                            changed = state.place_gate(
                                &mut world,
                                cell,
                                anchor,
                                selected,
                                look.to_array(),
                                player.body(),
                            );
                            if changed {
                                eprintln!("Atomic gate: placed at {cell:?}");
                                message = "Gate placed; right click to open".into();
                            }
                        } else {
                            let item=state.slots[selected].map(|v|v.item);
                            changed = player.can_place(cell)
                                && state.place_against(&mut world, cell, anchor, selected);
                            if sight_trace {eprintln!("Atomic ordinary placement: slot={selected} item={} anchor={anchor:?} cell={cell:?} changed={changed}", item.map_or("empty",|i|i.label()));}
                        }
                    }
                }
                if changed {
                    action = MotionAction::Placed;
                }
                (changed, 0.)
            }
        };
        if edited {
            // A successful edit always has a real target; in the legacy
            // path refresh is unchanged even if no cell is available.
            let cells=changed_cell.into_iter().collect::<Vec<_>>();
            geometry.edit(&world,&textures,&cells);
        }
        if !state.has_death_lifecycle() {state.tick_vitals(ticks);}
        if gui_probe && let Some(v)=state.vitals() {
            if previous_vitals.is_none_or(|p|p.health!=v.health || p.food!=v.food) {
                eprintln!("Atomic survival vitals: health={:.4} food={} saturation={:.4} exhaustion={:.4}",v.health,v.food,v.saturation,v.exhaustion);
            }
            previous_vitals=Some(v);
        }
        let produced = state.tick_furnaces(ticks);
        if produced != 0 {
            eprintln!("Atomic furnace: produced {produced}");
            message = format!("Smelted {produced} iron ingot(s)");
        }
        let smelted = state.tick_thermal(ticks);
        if smelted != 0 {
            eprintln!("Atomic normal furnace: produced {smelted}");
            message = format!("Smelted {smelted} item(s)");
        }
        let taken = if pause_requested {0} else if !state.vitals_dead() && editor.is_none() && thermal_editor.is_none() {
            if practice {
                state.pickup(player.position().to_array(), ticks)
            } else {
                state.pickup_existing(player.position().to_array(), ticks, existing_drops)
            }
        } else if !state.vitals_dead() && !practice {
            state.advance_ground_drops(player.position().to_array(), ticks, existing_drops, false)
        } else {
            0
        };
        let (lost_items,lost_xp)=state.tick_death_sites(player.position(),ticks,editor.is_none() && thermal_editor.is_none());
        let taken=taken.saturating_add(lost_items);
        if lost_xp>0 {message=format!("Picked up {lost_xp} XP");}
        if taken > 0 {
            if gui_probe && !practice {
                eprintln!("Atomic GUI ordinary pickup: {taken}");
            }
            message = format!("Picked up {taken}");
        }
        if !pause_requested && practice && editor.is_none() && thermal_editor.is_none() && is_key_pressed(KeyCode::F5) {
            // Optional read-only native acceptance telemetry, from exactly the ray used for mining.
            // No simulation state, timing or input changes; never log names or profile paths.
            if practice && gui_probe {
                let p = player.position();
                let aimed = target
                    .and_then(|(cell, _)| world.material(cell))
                    .map_or("air", |m| m.catalog_id());
                eprintln!(
                    "Atomic GUI mine ray: {aimed} feet {:.4},{:.4},{:.4}",
                    p.x, p.y, p.z
                );
            } else if gui_probe {
                let aimed = target.and_then(|(cell, _)| world.block_at(cell))
                    .map_or("air", crate::ordinary_hud264::target_key);
                eprintln!("Atomic GUI ordinary ray: {aimed} target {target:?}");
            }
            message = match state.save(&world, &path) {
                Ok(()) => {
                    if world.has_gates() {
                        let p = player.position();
                        eprintln!("Atomic gate: saved feet {:.4},{:.4},{:.4}", p.x, p.y, p.z);
                    }
                    "Survival saved".into()
                }
                Err(e) => format!("Save failed: {e}"),
            };
        }

        clear_background(Color::from_rgba(110, 150, 178, 255));
        let food_pose=match food_result {
            FoodUseResult::Eating{item,remaining,total}=>Some(crate::motion::FoodPose{item,remaining,total}),
            _=>None,
        };
        let pose = motion.advance_using(MotionInput {
            feet: player.position(), yaw, pitch, flying: player.flying, grounded: supported,
            active, held: in_hand(&state, selected), action, ticks: motion_ticks, alpha: tick_carry,
        },food_pose);
        let (camera, first_person) = avatar.camera(&world, pose, view, eye, look);
        crate::seeded_visual264::between(&camera,geometry.iter(),terrain_shader.as_ref());
        app::draw_gates(&world, &textures);
        crate::motion::draw_drops(state.drops.iter().map(|d|(d.cell,d.item)).chain(state.death_drops()), &textures, &camera, &mut drop_sprites);
        for cell in state.death_xp_sites() {
            // A collectible, saved XP award at the real death site, not a HUD-only credit.
            let at=Vec3::from_array(cell.map(|c|c as f32))+vec3(0.5,0.6,0.5);
            draw_sphere(at,0.13,None,Color::from_rgba(139,238,48,255));
        }
        if terrain_shader.is_some() && !first_person {avatar.draw(pose, &textures, false);}
        crate::seeded_visual264::water_after_entities(&camera,geometry.iter(),terrain_shader.as_ref());
        if let Some((cell, _)) = target {
            app::draw_target_outline(&world, cell);
        }
        if terrain_shader.is_none() || first_person {avatar.draw(pose, &textures, first_person);}
        set_default_camera();
        let center = vec2(screen_width() / 2., screen_height() / 2.);
        if first_person {
            if let Some(h)=&hud{h.crosshair(center,bar.ui_scale())}else{
            draw_line(center.x - 6., center.y, center.x + 6., center.y, 2., WHITE);
            draw_line(center.x, center.y - 6., center.x, center.y + 6., 2., WHITE);}
        }
        if progress > 0. {
            draw_rectangle(center.x - 45., center.y + 15., 90., 4., BLACK);
            draw_rectangle(center.x - 45., center.y + 15., 90. * progress, 4., WHITE);
        }
        if practice {
        draw_rectangle(
            10.,
            10.,
            (screen_width() - 20.).clamp(60., 630.),
            76.,
            Color::from_rgba(18, 23, 31, 213),
        );
        let hint = if !practice && return_to_client {
            "LMB mine | RMB use | E inventory | Esc: pause / save"
        } else if !captured && menu.is_none() {
            if return_to_client {
                "Enter: play | Esc: game menu | E: craft"
            } else {
                "Enter: play | Esc: free cursor | E: craft"
            }
        } else {
            "Hold LMB: mine | RMB: place | E: craft | F5: save"
        };
        draw_text(hint, 20., 31., 19., WHITE);
        if let Some((cell, kind)) =
            target.and_then(|(cell, _)| world.material(cell).map(|k| (cell, k)))
        {
            let state_id = world.state_id(cell);
            let def = catalog().state(kind.catalog_id(), state_id).unwrap();
            let label = if def.fallback {
                format!("{} [Atomic placeholder texture]", kind.label())
            } else {
                if state_id == "default" {
                    kind.label().into()
                } else {
                    format!("{} [{state_id}]", kind.label())
                }
            };
            let label = if let Some(s) = world.slab(cell) {
                format!("Cobblestone slab ({s:?})")
            } else if kind == Material::IronOre {
                format!("{label} | stone pickaxe or better")
            } else {
                label
            };
            draw_text(&label, 20., 53., 16., LIGHTGRAY);
        }
        if let Some(crate::BlockAt::Shared(cube)) =
            target.and_then(|(cell, _)| world.block_at(cell))
        {
            let label = crate::ordinary_hud264::label(cube, view.russian && ui_font.is_some());
            draw_hud_line(&label,"",53.,LIGHTGRAY,ui_font);
        }
        let remaining = state.slots[selected]
            .filter(|s| catalog().item(s.item).durability > 0)
            .map(|s| catalog().item(s.item).durability - s.wear);
        let note = if !message.is_empty() {
            message.as_str()
        } else if let Some(label)=seed_label.as_deref(){ label } else if geo_world {
            if view.russian && ui_font.is_some() {
                if world.ore_geology {"Недра Atomic · сид 42. Камень, руда и туф."} else {"Под землёй: гранит, диорит и андезит. Генератор Atomic, сид 42."}
            } else {
                if world.ore_geology {"Atomic geology · seed 42. Stone, ores and tuff underground."} else {"Underground: granite, diorite and andesite. Atomic generator, seed 42."}
            }
        } else if state.slots.iter().all(Option::is_none) {
            "Collect wood: hold the left mouse button on a log."
        } else { "" };
        let compact=if message.is_empty()&&seed_label.is_some(){seed_label.as_deref().unwrap()}else if geo_world && message.is_empty() {
            if view.russian && ui_font.is_some() {"Геология Atomic · сид 42"} else {"Atomic geology · seed 42"}
        } else {""};
        draw_hud_line(note,compact,74.,WHITE,ui_font);
        if let Some(n) = remaining {
            let tool = state.slots[selected].expect("active tool").item.label();
            draw_text(&format!("{tool}: {n} uses"), 20., 107., 17., WHITE);
        }
        if practice {
            draw_text(
                "Ore practice: stone row, coal left / iron right. A / D to a fresh lane.",
                20.,
                132.,
                16.,
                WHITE,
            );
        }
        } else {
            notice.draw(crate::client_nav::debug::notice(&message,view.russian&&ui_font.is_some()),ui_font);
            if debug_overlay && menu.is_none(){
                crate::client_nav::debug::draw(view,ui_font,&world,player.position(),target.map(|(c,_)|c),false,&message);
            }
        }
        let alpha = last_selection.map_or(0., |t| {
            ((1.65 - (get_time() - t)) / 0.25).clamp(0., 1.) as f32
        });
        let label = state.slots[selected].map(|s| s.item.label());
        if let (Some(h),Some(v))=(hud.as_ref(),state.vitals()){
            h.survival_meters(vec2(screen_width(),screen_height()),bar.ui_scale(),v.health,v.food);
            h.armor_meter(vec2(screen_width(),screen_height()),bar.ui_scale(),crate::armor264::points(editor.as_ref().map_or(&state.equipped, |e|&e.equipped)));
        }
        if let (Some(h),Some(air))=(hud.as_ref(),state.air_meter(&world,&player)){
            h.air_meter(vec2(screen_width(),screen_height()),bar.ui_scale(),air);
        }
        bar.draw_contents(
            selected,
            (!captured && menu.is_none()).then_some(pointer),
            label,
            None,
            alpha,
            hud.as_ref().map(|h|(h,Some(state.experience_total))),
            |i, p, size| {
                if let Some(stack) = state.slots[i] {
                    if let Some(h)=&hud{
                        draw_stack_picture(stack,p,size,&textures,&mut icon);
                        h.stack(stack.count,stack.wear,catalog().item(stack.item).durability,p,size);
                    }else{draw_stack(stack,p,size,&textures,&mut icon)}
                }
            },
        );
        // Snapshot the exact bar already submitted, before an inventory
        // overlay may process its own click and mutate slots for next frame.
        let hotbar_frame=hotbar_probe.then(||serde_json::json!({
            "mode":"survival","selected":selected,"slots":state.slots,
            "held":state.slots[selected],"label":label,"tooltip_visible":label.is_some()&&alpha>0.,
            "language":if view.russian&&ui_font.is_some(){"ru"}else{"en"}
        }));
        let mut container_frame=None;
        match menu {
            Some((Overlay::NormalFurnace, _)) => {
                if let Some(active) = thermal_editor.as_mut() {
                    container_frame=active.draw(
                        &mut state,
                        pointer,
                        !switched,
                        &textures,
                        &mut icon,
                        &mut message,
                        view.russian&&ui_font.is_some(),
                        ui_font,gui_probe&&!practice,
                    );
                }
            }
            Some((Overlay::NormalInventory, _)) => {
                if let Some(active) = editor.as_mut() {
                    container_frame=normal_inventory_panel(
                        active,
                        pointer,
                        !switched,
                        &textures,
                        &mut icon,
                        &mut message,
                        selected,
                        view.russian&&ui_font.is_some(),
                        ui_font,gui_probe&&!practice,
                    );
                }
            }
            Some((Overlay::Craft(station), resume)) => {
                let mut open_grid = false;
                let quick = craft_panel(
                    station,
                    pointer,
                    click && !switched,
                    &recipes,
                    &state,
                    &mut open_grid,
                );
                if open_grid && !switched {
                    grid = ReservedGrid::for_station(station);
                    menu = Some((Overlay::ReservedGrid, resume));
                    message.clear();
                    eprintln!("Atomic crafting grid: opened");
                    eprintln!("Atomic crafting grid station: {station:?}");
                } else if let Some(i) = quick
                    && !switched
                {
                    message = match state.craft(i, station) {
                        Ok(()) => {
                            if catalog().recipes[i].output == Item::Furnace {
                                eprintln!("Atomic furnace: crafted");
                            }
                            format!(
                                "Made {} x{}",
                                catalog().recipes[i].output.label(),
                                catalog().recipes[i].amount
                            )
                        }
                        Err(e) => e.into(),
                    };
                }
            }
            Some((Overlay::Furnace(cell), _)) => {
                if let Some((slot, into)) =
                    furnace_panel(cell, pointer, !switched, &state, &message)
                {
                    message = match state.furnace_transfer(cell, slot, into) {
                        Ok(()) => {
                            eprintln!("Atomic furnace: transferred {slot:?} into={into}");
                            String::new()
                        }
                        Err(e) => e.into(),
                    };
                }
            }
            Some((Overlay::ReservedGrid, _)) => {
                reserved_panel(
                    &mut grid,
                    &mut state,
                    &mut selected,
                    pointer,
                    !switched,
                    &mut message,
                );
            }
            None => {}
        }
        if pause_requested {
            food_use.cancel();
            gameplay_pointer.set(false);
            match crate::client_nav::ask_return(view).await {
                crate::client_nav::ReturnChoice::Stay => {}
                crate::client_nav::ReturnChoice::Leave => return,
                crate::client_nav::ReturnChoice::Save => {player.remember(&mut world,yaw,pitch);match state.save(&world, &path) {
                    Ok(()) => return,
                    Err(e) => message = format!("Save failed: {e}"),
                }},
            }
            view=view.resumed();
            if view.pause_menu.is_some(){motion.apply_view(view);}
            seed_label=world.terrain.as_ref().map(|t| if view.russian&&ui_font.is_some(){format!("Мир Atomic · сид {}",t.seed())}else{format!("Atomic world · seed {}",t.seed())});
            gameplay_pointer.set(captured);
            motion.reset(player.position(), yaw, pitch, in_hand(&state, selected));
            if !practice {
                sampled=Instant::now();
                continue;
            }
        }
        next_frame().await;
        if let Some(f)=hotbar_frame {crate::hotbar_save264::publish(&mut previous_hotbar,f);}
        geometry.presented(&world,player.position().to_array(),player.flying);
        if gui_probe {
            #[cfg(feature="candidate-dry-jump264")]
            if !practice && captured { player.publish_dry_candidate_presented(); }
            crate::container_probe264::publish(&mut previous_container,container_frame);
            if !practice { view.presented("survival",&camera,view.russian&&ui_font.is_some(),motion.bobbing,&mut previous_view); }
            let held_frame=pose.visible_first_person_stack(first_person,&textures);
            if held_frame!=previous_visible_stack {
                if let Some(item)=held_frame {
                    eprintln!("Atomic first-person carried sprite presented: item={}",item.label());
                }
                previous_visible_stack=held_frame;
            }
            let consumed_frame=pose.visible_food(first_person,&textures);
            if consumed_frame!=previous_food_frame {
                if let Some(f)=consumed_frame {
                    eprintln!("Atomic first-person food pose presented: item={} remaining={} total={}",f.item.label(),f.remaining,f.total);
                } else if previous_food_frame.is_some() {
                    eprintln!("Atomic first-person food pose ended");
                }
                previous_food_frame=consumed_frame;
            }
        }
        probe.observe(player.position().to_array());
        if report_geo_frame {
            // This measures the game load and first submitted frame on the
            // actual runner, not display scanout, player GPU speed or FPS.
            report_geo_frame=false;
            eprintln!("Atomic GUI ordinary frame ready: geology v{}",if world.terrain.is_some() {17} else if world.stochastic_ore_geology {16} else if world.ore_geology {15} else {14});
            eprintln!("Atomic GUI geology host: load-through-first-frame={}ms meshes={}",opening_started.elapsed().as_millis(),geometry.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_geology_spawn_ray_and_bare_dig_enter_new_rock_layer() {
        let (mut w,mut s)=Survival::new_ordinary().unwrap();
        let mut p=Player::spawn(&w);
        let default_look=vec3(0.,(-0.55_f32).sin(),-(-0.55_f32).cos());
        assert_eq!(ordinary_target(&w,p.eye().to_array().map(f64::from),default_look.to_array().map(f64::from)).map(|r|r.cell),Some([0,2,4]));
        let look=vec3(0.,(-1.54_f32).sin(),-(-1.54_f32).cos());
        let ray=|p:&Player,w:&crate::World|ordinary_target(w,p.eye().to_array().map(f64::from),look.to_array().map(f64::from)).map(|r|r.cell);
        let cover=[0,0,5]; let stone=[0,-1,5];
        assert_eq!(ray(&p,&w),Some(cover));
        let grounded=dry_grounded(&p,&w); assert!(grounded);
        assert!(matches!(s.mine_with_grounded(&mut w,Some(cover),true,0,100,grounded),Mining::Broken));
        for _ in 0..40 { p.tick_ordinary(&w,Vec3::ZERO,false,0.05); }
        let grounded=dry_grounded(&p,&w);assert!(grounded);
        assert_eq!(ray(&p,&w),Some(stone));
        assert_eq!(w.material(stone),Some(crate::Material::Stone));
        assert!(matches!(s.mine_with_grounded(&mut w,Some(stone),true,0,200,grounded),Mining::Broken));
        assert!(!w.solid(cover)&&!w.solid(stone));
        assert!(s.slots.iter().chain(s.storage.iter()).all(Option::is_none));
        // New generated dry surface now yields one verified dirt item;
        // bare stone must not create another drop.
        assert_eq!(s.drops.len(),1);
        assert_eq!((s.drops[0].cell,s.drops[0].item,s.drops[0].count),
            (cover,crate::catalog::Item::Named("minecraft:dirt"),1));
        assert_eq!(s.pickup(p.position().to_array(),9),0);
        assert_eq!(s.pickup(p.position().to_array(),1),1);
        assert_eq!(s.count(crate::catalog::Item::Named("minecraft:dirt")),1);
        assert!(s.drops.is_empty());
    }
    #[test]
    fn exact_dry_mining_contact_is_real_ground_not_airborne() {
        let world = crate::World::starter();
        let mut player = Player::spawn(&world);
        assert!(dry_grounded(&player, &world));
        player.tick_ordinary(&world, Vec3::ZERO, true, 0.05);
        assert!(!dry_grounded(&player, &world));
        for _ in 0..50 {
            player.tick_ordinary(&world, Vec3::ZERO, false, 0.05);
        }
        assert!(dry_grounded(&player, &world));
    }

    #[test]
    fn reserved_layout_keeps_nine_cell_hits_and_confirmation_separate() {
        for (w, h) in [(320., 210.), (550., 420.), (1280., 720.), (1920., 1080.)] {
            let (panel, k) = reserved_layout(w, h);
            assert!(
                panel.x >= 0. && panel.y >= 0. && panel.x + panel.w <= w && panel.y + panel.h <= h
            );
            let cells: Vec<_> = (0..9).map(|i| reserved_cell(panel, k, i)).collect();
            let confirm = reserved_confirm(panel, k);
            assert!(panel.contains(vec2(confirm.x + confirm.w / 2., confirm.y + confirm.h / 2.)));
            for (i, b) in cells.iter().enumerate() {
                let center = vec2(b.x + b.w / 2., b.y + b.h / 2.);
                assert!(panel.contains(center) && !confirm.contains(center));
                assert!(
                    cells
                        .iter()
                        .enumerate()
                        .all(|(j, q)| q.contains(center) == (i == j))
                );
            }
        }
    }

    #[test]
    fn reservation_is_positional_and_cannot_repeat_an_unowned_slot() {
        let mut grid = ReservedGrid::default();
        assert_eq!(grid.choice, Item::StonePickaxe);
        grid.reserve(0, Item::Cobblestone, 1).unwrap();
        assert!(grid.reserve(1, Item::Cobblestone, 1).is_err());
        assert_eq!(grid.shape[0][0], Some(Item::Cobblestone));
        assert_eq!(grid.shape[0][1], None);
        grid.reserve(0, Item::Cobblestone, 1).unwrap();
        grid.clear(0);
        grid.reserve(8, Item::Cobblestone, 1).unwrap();
        assert_eq!(grid.shape[2][2], Some(Item::Cobblestone));
    }

    #[test]
    fn hand_grid_keeps_focus_inside_two_by_two_and_does_not_expose_workbench_recipes() {
        let mut grid = ReservedGrid::for_station(Station::Hands);
        assert_eq!(grid.choice, Item::Coal);
        for cell in 0..9 {
            assert_eq!(grid.contains_cell(cell), [0, 1, 3, 4].contains(&cell));
        }
        assert!(grid.reserve(2, Item::CoalBlock, 1).is_err());
        grid.reserve(4, Item::CoalBlock, 1).unwrap();
        assert_eq!(grid.shape[1][1], Some(Item::CoalBlock));
        assert!(!grid.contains_cell(33));
        grid.move_cursor(1, 0);
        assert_eq!(grid.cursor, 1);
        grid.move_cursor(1, 0);
        assert_eq!(grid.cursor, 3);
        grid.move_cursor(0, -1);
        assert_eq!(grid.cursor, 0);
        grid.move_cursor(-1, 0);
        assert_eq!(grid.cursor, 4);
        grid.switch_choice();
        assert_eq!(grid.choice, Item::IronIngot);
        grid.switch_choice();
        assert_eq!(grid.choice, Item::RawIron);
        grid.switch_choice();
        assert_eq!(grid.choice, Item::Coal);
    }

    #[test]
    fn workbench_keeps_old_recipe_order_then_displays_only_registered_storage_routes() {
        let mut grid = ReservedGrid::default();
        for expected in [
            Item::StonePickaxe,
            Item::Furnace,
            Item::OakFenceGate,
            Item::CoalBlock,
            Item::IronBlock,
            Item::RawIronBlock,
            Item::Coal,
            Item::IronIngot,
            Item::RawIron,
        ] {
            assert_eq!(grid.choice, expected);
            grid.switch_choice();
        }
        assert_eq!(grid.choice, Item::StonePickaxe);
        grid.move_cursor(-1, 0);
        assert_eq!(grid.cursor, 8);
        grid.move_cursor(0, 1);
        assert_eq!(grid.cursor, 2);
    }

    #[test]
    fn furnace_actions_fit_and_hit_separately_at_small_and_large_sizes() {
        for (w, h) in [(320., 210.), (550., 420.), (1280., 720.), (1920., 1080.)] {
            let (panel, k) = furnace_layout(w, h);
            assert!(
                panel.x >= 0. && panel.y >= 0. && panel.x + panel.w <= w && panel.y + panel.h <= h
            );
            let buttons: Vec<_> = (0..5).map(|i| furnace_button(panel, k, i)).collect();
            for (i, b) in buttons.iter().enumerate() {
                let center = vec2(b.x + b.w / 2., b.y + b.h / 2.);
                assert!(panel.contains(center) && b.y + b.h <= panel.y + panel.h);
                assert!(
                    buttons
                        .iter()
                        .enumerate()
                        .all(|(j, q)| q.contains(center) == (i == j))
                );
            }
        }
    }
}

#[cfg(test)]
mod normal_inventory_hit_tests {
    use super::*;
    use crate::normal_crafting::Slot as InventorySlot;

    #[test]
    fn standard_inventory_positions_reached_by_mouse_include_only_the_active_grid() {
        for (w, h) in [(1000., 680.), (1920., 1080.), (320., 220.)] {
            for side in [2, 3] {
                let layout = NormalLayout::new(w, h, side, true);
                let rows = layout.slots();
                assert_eq!(rows.len(), 36 + side * side + 1 + if side==2 { 4 } else { 0 });
                assert!(rows.iter().all(|(item, r)| r.x >= 0.0
                    && r.y >= 0.0
                    && r.right() <= w
                    && r.bottom() <= h
                    && layout.target(r.center()) == Some(*item)));
                assert!(
                    rows.iter()
                        .all(|(a, r)| rows.iter().all(|(b, s)| a == b || !r.overlaps(s)))
                );
                assert_eq!(
                    rows.iter().any(|(s, _)| *s == InventorySlot::Ingredient(2)),
                    side == 3
                );
                assert_ne!(layout.target(vec2(0., 0.)), Some(InventorySlot::Output));
            }
        }
    }
}

#[cfg(test)]
#[path = "fresh_geo_controls_tests.rs"]
mod fresh_geo_controls_tests;
#[cfg(test)]
#[path = "ordinary_ore_fuel_tests.rs"]
mod ordinary_ore_fuel_tests;

#[cfg(test)]
mod interaction_boundary_tests {
    use super::*;
    use crate::{World, geometry::SlabKind};

    #[test]
    fn ordinary_reach_faces_at_positive_and_negative_coordinates() {
        // Independent expected distance from an exact horizontal or vertical axis.
        for (c, sign) in [([6, 3, 5], 1.), ([-7, 3,-6], -1.)] {
            for slab in [false,true] {
                let mut w=World::starter();
                if slab { assert!(w.put_slab(c,SlabKind::Bottom)); }
                else { assert!(w.place(c,Material::Stone)); }
                let face=f64::from(c[0])+if sign>0. {0.}else{1.};
                for distance in [4.49,4.5,4.51,4.75,5.] {
                    let eye=[face-sign*distance,f64::from(c[1])+0.25,f64::from(c[2])+0.5];
                    let sight=[sign,0.,0.];
                    let actual=ordinary_target(&w,eye,sight);
                    assert_eq!(actual.map(|h|h.cell),(distance<=4.5).then_some(c),"horizontal {c:?} slab={slab} distance {distance}");
                    // A legacy arbitrary-length ray still sees this target.
                    assert_eq!(crate::slab_practice::select(&w,eye,sight,5.).map(|h|h.cell),Some(c));
                }
                let face_y=f64::from(c[1])+if slab {0.5}else{1.};
                for distance in [4.49,4.5,4.51,4.75,5.] {
                    let eye=[f64::from(c[0])+0.5,face_y+distance,f64::from(c[2])+0.5];
                    let sight=[0.,-1.,0.];
                    assert_eq!(ordinary_target(&w,eye,sight).map(|h|h.cell),(distance<=4.5).then_some(c),"top {c:?} slab={slab} distance {distance}");
                }
            }
        }
    }
    #[test]
    fn grounded_ordinary_frame_ray_rejects_far_edit_and_persists_near_edit() {
        let d=tempfile::tempdir().unwrap();
        let path=d.path().join("ordinary-ray.json");
        let mut w=World::starter();
        let c=[0,2,0];
        assert!(w.place(c,Material::Wood));
        let mut s=Survival::new();
        s.slots[0]=Some(Stack{item:Item::Planks,count:1,wear:0});
        s.save(&w,&path).unwrap();
        let before=std::fs::read(&path).unwrap();
        let mut p=Player::spawn(&w);
        assert_eq!(p.position(),vec3(0.5,1.,5.5));
        let aim=|w:&World,p:&Player|ordinary_target(w,p.eye().to_array().map(f64::from),[0.,0.,-1.]);
        assert_eq!(aim(&w,&p).unwrap().cell,c);
        for _ in 0..2 {p.tick_ordinary(&w,Vec3::Z,false,0.05);}
        assert!(dry_grounded(&p,&w));
        assert!((4.5..5.).contains(&(p.eye().z-1.)));
        assert!(crate::slab_practice::select(&w,p.eye().to_array().map(f64::from),[0.,0.,-1.],5.).is_some());
        let target=aim(&w,&p);
        assert!(target.is_none());
        let hud=target.and_then(|t|w.block_at(t.cell)).map(crate::ordinary_hud264::target_key);
        assert_eq!(hud,None);
        // Exactly the frame's pre-edit selection; no idle tick can remove, place,
        // consume an item or create a drop when the target is out of range.
        assert_eq!(s.mine_with_grounded(&mut w,target.map(|t|t.cell),true,1,200,true),Mining::Idle);
        assert!(w.solid(c)&&!w.solid([0,2,1]));
        assert_eq!(s.count(Item::Planks),1);
        assert!(s.drops.is_empty());
        s.save(&w,&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(),before);
        for _ in 0..4 {p.tick_ordinary(&w,-Vec3::Z,false,0.05);}
        let target=aim(&w,&p).unwrap();
        assert_eq!(target.cell,c);
        assert_eq!(crate::ordinary_hud264::target_key(w.block_at(c).unwrap()),"atomic:wood");
        let face=target.hit.face.unwrap();
        let mut neighbor=target.cell;
        neighbor[face.axis]+=if face.positive{1}else{-1};
        assert_eq!(neighbor,[0,2,1]);
        assert!(p.can_place(neighbor)&&s.place_against(&mut w,neighbor,c,0));
        assert_eq!(s.count(Item::Planks),0);
        let target=aim(&w,&p).unwrap();
        assert_eq!(target.cell,neighbor);
        assert_eq!(s.mine_with_grounded(&mut w,Some(target.cell),true,1,200,true),Mining::Broken);
        assert!(!w.solid(neighbor)&&w.solid(c));
        s.save(&w,&path).unwrap();
        let bytes=std::fs::read(&path).unwrap();
        let (w,s)=Survival::open(&path).unwrap();
        assert!(!w.solid(neighbor)&&w.solid(c));
        assert_eq!(s.drops.len(),1);
        s.save(&w,&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(),bytes);
    }

}

#[cfg(test)]
#[path="seeded_armor_route_tests.rs"]
mod seeded_armor_route_tests;

#[cfg(test)]
mod v2_far_interaction_contract {
    use super::*;
    use crate::{World, geometry::SlabKind};

    #[test]
    fn v2_far_ordinary_target_exact_reach_partial_and_resident_bounds() {
        let mut w=World::for_exploration(42).unwrap();
        for (eye_x,sign,z) in [(2049.5,1.,2049),(-2049.5,-1.,-2049),(8191.5,-1.,8191),(-8191.5,1.,-8192)] {
            w.terrain.as_mut().unwrap().recenter_for_teleport([eye_x as f32,150.,z as f32+0.5]).unwrap();
            let face=eye_x+sign*4.5;
            let c=[face as i32-i32::from(sign<0.),150,z];
            // A real placed partial shape in naturally empty upper air, for exact boundary math.
            assert!(!w.solid(c));assert!(w.put_cobblestone_slab(c,SlabKind::Bottom));
            for distance in [4.49,4.5,4.51] {
                let eye=[face-sign*distance,150.25,z as f64+0.5];
                let actual=ordinary_target(&w,eye,[sign,0.,0.]);
                assert_eq!(actual.map(|h|h.cell),(distance<=4.5).then_some(c),"far shape {c:?} distance={distance}");
                if let Some(h)=actual{assert!((h.hit.distance-distance).abs()<1e-9);}
            }
            assert!(ordinary_target(&w,[eye_x,150.75,z as f64+0.5],[sign,0.,0.]).is_none(),"open slab half must not be picked");
            let [xmin,zmin,xmax,zmax]=w.terrain.as_ref().unwrap().resident_bounds();
            // The signed window is half-open, including exact world minima,
            // and rejects nonfinite input before any integer conversion.
            assert!(w.ray_origin_valid([xmin as f64,150.25,zmin as f64]));
            assert!(w.ray_origin_valid([xmax as f64-0.00001,150.25,zmax as f64-0.00001]));
            assert!(ordinary_target(&w,[eye_x,150.25,z as f64+0.5],[f64::NAN,0.,0.]).is_none());
            for bad in [[xmin as f64-0.5,150.25,z as f64+0.5],[xmax as f64,150.25,z as f64+0.5],[eye_x,150.25,zmin as f64-0.5],[eye_x,150.25,zmax as f64],[f64::NAN,150.25,z as f64+0.5],[eye_x,f64::NAN,z as f64+0.5]]{
                assert!(ordinary_target(&w,bad,[sign,0.,0.]).is_none(),"invalid origin {bad:?}");
            }
            assert!(w.set(c,false));
        }
    }

    #[test]
    fn v2_far_slab_plan_uses_resident_signed_world_not_practice_bounds() {
        let mut w=World::for_exploration(42).unwrap();
        w.terrain.as_mut().unwrap().recenter_for_teleport([2049.,-10.,-2049.]).unwrap();
        // Find native cave air directly above a valid resident support below y=1.
        let c=(2040..2060).flat_map(|x|(-2060..-2040).flat_map(move|z|(-90..0).map(move|y|[x,y,z])))
            .find(|&c|!w.solid(c)&&w.shape([c[0],c[1]-1,c[2]]).is_some()).expect("native underground air/support");
        let anchor=[c[0],c[1]-1,c[2]];
        let eye=[c[0] as f64+0.5,c[1] as f64+0.25,c[2] as f64+0.5];
        // Construct the authentic outline hit using the same world shape; isolates the plan bug
        // from the separate ray-origin guard so both failures can be witnessed independently.
        let hit=w.shape(anchor).unwrap().clip(eye,[0.,-1.,0.],4.5).unwrap();
        let target=crate::slab_practice::Selected{cell:anchor,hit};
        assert_eq!(crate::slab_practice::plan(&w,target),Some((c,SlabKind::Bottom)));
    }

    #[test]
    fn v2_far_ordinary_survival_signed_walk_mine_pick_place_and_reopen() {
        let temp=tempfile::tempdir().unwrap();
        // Independently surveyed against native donor IDs/states. These are
        // naturally generated grass lanes; no placed test block, item or drop.
        for (name,seed,start,goal,mine_cell,anchor,placed,yaw) in [
            ("positive",11,[1018.5,6.,188.5],[1028.5f32,6.,188.5],[1028,5,189],[1028,5,187],[1028,6,187],std::f32::consts::FRAC_PI_2),
            ("negative",2792,[-1017.5,20.,-39.5],[-1027.5f32,20.,-39.5],[-1028,19,-39],[-1028,19,-41],[-1028,20,-41],-std::f32::consts::FRAC_PI_2),
        ] {
            let (mut w,state)=Survival::for_exploration(seed).unwrap();
            w.terrain.as_mut().unwrap().recenter_for_teleport(start).unwrap();
            let start_x=start[0].floor() as i32;
            let goal_x=goal[0].floor() as i32;
            let z=start[2].floor() as i32;
            let y=start[1] as i32;
            for x in start_x.min(goal_x)..=start_x.max(goal_x) {
                assert_eq!(w.material([x,y-1,z]),Some(Material::Grass));
                assert!(w.collision_boxes([x,y-1,z]).into_iter().any(|a|a.is_some()));
                for dy in 0..3 { assert!(w.block_at([x,y+dy,z]).is_none(),"clear natural lane {name} {x} {z}"); }
            }
            assert_eq!(w.material(mine_cell),Some(Material::Grass));
            assert_eq!(w.material(anchor),Some(Material::Grass));
            assert!(!w.solid(placed));
            assert!(state.slots.iter().all(Option::is_none));
            assert!(state.drops.is_empty());
            let p=Player::at_world_spawn(&w,Vec3::from_array(start)).expect("collision-backed supported saved pose");
            p.remember(&mut w,yaw,0.);
            let path=temp.path().join(format!("{name}-world.json"));
            state.save(&w,&path).unwrap();
            // Optional QA export of the actual canonical starting save only.
            // Ordinary body motion and transactions happen on independent temp files.
            if let Some(dir)=std::env::var_os("ATOMIC_TEST_FAR_FIXTURE_DIR") {
                let dir=std::path::PathBuf::from(dir);std::fs::create_dir_all(&dir).unwrap();
                std::fs::copy(&path,dir.join(format!("{name}-world.json"))).unwrap();
            }
            drop(w);drop(state);
            let (mut w,mut state)=Survival::open(&path).unwrap();
            let mut p=Player::for_opened_world(&w);
            assert_eq!(p.position().to_array(),start);
            let sign=(goal[0]-start[0]).signum();
            let mut walked=0;
            while (p.position().x-goal[0]).abs()>0.13 && walked<100 {
                p.tick_ordinary(&w,vec3(sign,0.,0.),false,0.05);
                let _=w.poll_stream_window(p.position().to_array());
                assert!(dry_grounded(&p,&w),"natural route {name} lost support: {:?}",p.position());
                assert!((p.position().y-start[1]).abs()<0.001);
                assert!((p.position().z-start[2]).abs()<0.001);
                walked+=1;
            }
            assert!(walked>0&&(p.position().x-goal[0]).abs()<=0.13,"actual walk stopped {name}: {:?}",p.position());
            assert!(p.position().x.abs()>1024.);
            let aim=|w:&World,p:&Player,c:Cell|{
                let eye=p.eye().to_array().map(f64::from);
                let point=[f64::from(c[0])+0.5,f64::from(c[1])+0.8,f64::from(c[2])+0.5];
                ordinary_target(w,eye,std::array::from_fn(|i|point[i]-eye[i]))
            };
            let target=aim(&w,&p,mine_cell).expect("ordinary physical eye ray to natural grass");
            assert_eq!(target.cell,mine_cell);assert!(target.hit.distance<=4.5);
            let required=crate::ordinary_loot264::plain_harvest_plan("minecraft:grass_block",None).unwrap().ticks as u16;
            let grounded=dry_grounded(&p,&w);assert!(grounded);
            assert_eq!(state.mine_with_grounded(&mut w,Some(target.cell),true,0,required-1,grounded),Mining::Progress(required-1,required));
            assert!(w.solid(mine_cell));
            assert_eq!(state.mine_with_grounded(&mut w,Some(target.cell),true,0,1,grounded),Mining::Broken);
            assert!(!w.solid(mine_cell));assert_eq!(state.drops.len(),1);
            assert_eq!(state.count(Item::Named("minecraft:dirt")),0);
            assert_eq!(state.pickup(p.position().to_array(),10),1);
            assert_eq!(state.count(Item::Named("minecraft:dirt")),1);
            let slot=state.slots.iter().position(|s|s.is_some_and(|s|s.item==Item::Named("minecraft:dirt"))).unwrap();
            let target=aim(&w,&p,anchor).expect("ordinary ray to distinct placement support");
            assert_eq!(target.cell,anchor);
            let f=target.hit.face.unwrap();let mut dest=target.cell;dest[f.axis]+=if f.positive{1}else{-1};
            assert_eq!(dest,placed);assert!(p.can_place(dest));
            assert!(state.place_against(&mut w,dest,anchor,slot));
            assert_eq!(w.material(placed),Some(Material::Dirt));assert_eq!(state.count(Item::Named("minecraft:dirt")),0);
            p.remember(&mut w,yaw,0.);
            state.save(&w,&path).unwrap();let bytes=std::fs::read(&path).unwrap();
            drop(w);drop(state);
            let (w,state)=Survival::open(&path).unwrap();
            let opened=Player::for_opened_world(&w);
            assert_eq!(opened.position(),p.position());assert!(!w.solid(mine_cell));assert_eq!(w.material(placed),Some(Material::Dirt));
            assert_eq!(state.count(Item::Named("minecraft:dirt")),0);
            assert_eq!(aim(&w,&opened,placed).unwrap().cell,placed);
            state.save(&w,&path).unwrap();assert_eq!(std::fs::read(&path).unwrap(),bytes);
            eprintln!("V2 far actual ordinary {name}: seed={seed} start={start:?} goal={goal:?} ticks={walked} feet={:?} grass={mine_cell:?} anchor={anchor:?} placed={placed:?} mine_ticks={required}",p.position());
        }
    }

    #[test]
    fn v2_far_halo_anchor_cannot_select_mine_place_or_consume() {
        let mut w=World::for_exploration(42).unwrap();
        w.terrain.as_mut().unwrap().recenter_for_teleport([2049.,150.,2049.]).unwrap();
        let [xmin,_,_,_]=w.terrain.as_ref().unwrap().resident_bounds();
        let anchor=[xmin+31,150,2049];let dest=[xmin+32,150,2049];
        assert!(w.place(anchor,Material::Wood));assert!(!w.solid(dest));
        w.terrain.as_mut().unwrap().recenter_for_teleport([2081.,150.,2049.]).unwrap();
        assert!(w.solid(anchor));assert!(!w.terrain.as_ref().unwrap().resident_contains(anchor));
        assert!(w.terrain.as_ref().unwrap().resident_contains(dest));
        let eye=[dest[0] as f64+0.5,150.5,2049.5];
        assert!(ordinary_target(&w,eye,[-1.,0.,0.]).is_none());
        assert!(crate::hit(&w,eye.map(|v|v as f32),[-1.,0.,0.],4.5).is_none());
        let selected=crate::slab_practice::Selected{cell:anchor,hit:w.shape(anchor).unwrap().clip(eye,[-1.,0.,0.],4.5).unwrap()};
        assert!(crate::slab_practice::plan(&w,selected).is_none());
        let mut state=Survival::new();state.slots[0]=Some(Stack{item:Item::Planks,count:1,wear:0});
        assert_eq!(state.mine_with_grounded(&mut w,Some(anchor),true,0,200,true),Mining::Idle);
        assert!(!state.place_against(&mut w,dest,anchor,0));
        assert_eq!(state.count(Item::Planks),1);assert!(state.drops.is_empty());
        assert!(!w.place_against(dest,anchor,Material::Wood));
        assert!(!w.set(anchor,false));assert!(w.solid(anchor));assert!(!w.solid(dest));
    }

}
