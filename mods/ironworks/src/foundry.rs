//! The foundry: a brick basin full of molten metal you can see.
//!
//! Shape (5 wide, 5 deep, 3 tall), the controller in the middle of the front's bottom row:
//! - bottom: 5 x 5 foundry bricks (the electric foundry: its middle 3 x 3 are heating coils)
//! - two layers of wall around a 3 x 3 pool, open at the top; the three front blocks over the
//!   controller of both layers are windows
//!
//! Metal goes in solid through the input slots and melts, or arrives liquid through metal channels
//! from a blast or arc furnace's drain. Heat costs in two stages: melting solid metal takes a lot
//! (fuel burns 4x as fast, or 48 EU/t), keeping what is molten liquid takes little (1x, 4 EU/t).
//! So metal poured in hot from a furnace is the cheap way to fill it, and the electric foundry
//! melts twice as fast. Gold and silver mix into electrum, copper and gold into rose gold, copper
//! and tin (seven to one, as real bronze) into bronze, while it is hot. A pouring spout on its
//! wall casts the metal at the bottom of the pool.

use weft_sdk::*;

use crate::TAB;
use crate::metals::{self, ALLOYS, METALS};
use crate::multiblock::{self, Expect, Kind, ratio, set_lit, status_line};

pub static FOUNDRY: Block = Block::named("foundry");
pub static ELECTRIC_FOUNDRY: Block = Block::named("electric_foundry");
pub static FOUNDRY_BRICKS: Block = Block::named("foundry_bricks");
pub static FOUNDRY_WINDOW: Block = Block::named("foundry_window");
pub static HEATING_COIL: Block = Block::named("heating_coil");
static FOUNDRY_MENU: Menu = Menu::named("foundry");
static ELECTRIC_MENU: Menu = Menu::named("electric_foundry");

pub const KIND: Kind = Kind { controller: &FOUNDRY, menu: &FOUNDRY_MENU, layout: fuel_layout };
pub const ELECTRIC_KIND: Kind = Kind { controller: &ELECTRIC_FOUNDRY, menu: &ELECTRIC_MENU, layout: electric_layout };

/// Millibuckets the pool holds: 54 ingots.
pub const CAPACITY: u32 = 5_400;
/// Fuel ticks burnt per tick while melting, and while only keeping it molten.
const MELT_BURN: u32 = 4;
const KEEP_BURN: u32 = 1;
/// Energy per tick while melting, and while only keeping it molten.
const MELT_EU: i64 = 48;
const KEEP_EU: i64 = 4;
/// Ticks to melt a millibucket in the fuel foundry (an ingot: 5 s); the electric one is twice
/// as fast.
const TICKS_PER_MB: u32 = 1;
/// About half the millibuckets of each alloy that form in a tick.
const ALLOY_RATE: u32 = 2;
const SLOTS: usize = 6;
/// Ticks between two looks at the pool's blocks.
const POOL_EVERY: u64 = 5;
/// Heat, in degrees, of an ordinary fire (coal, wood ...), of a coke fire, and of the heating
/// coils.
const FIRE_HEAT: u32 = 1200;
const COKE_HEAT: u32 = 1600;
const ELECTRIC_HEAT: u32 = 1800;
/// The name of each molten metal, by index.
const MOLTEN_KEYS: [&str; 9] = [
    "ironworks.molten.iron",
    "ironworks.molten.gold",
    "ironworks.molten.copper",
    "ironworks.molten.silver",
    "ironworks.molten.steel",
    "ironworks.molten.electrum",
    "ironworks.molten.rose_gold",
    "ironworks.molten.tin",
    "ironworks.molten.bronze",
];

/// How hot `item` burns.
fn fuel_heat(item: u32) -> u32 {
    let name = item_name(item);
    if name == "ironworks:coke" || name == "ironworks:coke_block" { COKE_HEAT } else { FIRE_HEAT }
}

value! {
    #[derive(Default)]
    pub struct Foundry {
        pub formed: u32,
        pub hot: u32,
        pub melting: u32,
        pub burn: u32,
        pub burn_max: u32,
        pub total: u32,
        pub metals: [u32; 9],
        pub progress: [u32; 6],
        pub progress_max: [u32; 6],
        pub heat: u32,
        pub fuel_heat: u32,
        pub too_cold: u32,
    }
}
pub static FOUNDRY_STATE: Component<Foundry> = Component::named("ironworks:foundry");

fn right_of(front: Dir) -> [i32; 3] {
    let o = front.offset();
    [-o[2], 0, o[0]]
}

/// A cell `across` to the right, `depth` behind the front and `up` above the controller.
fn cell(ctrl: [i32; 3], front: Dir, across: i32, depth: i32, up: i32) -> [i32; 3] {
    let (o, r) = (front.offset(), right_of(front));
    [ctrl[0] + r[0] * across - o[0] * depth, ctrl[1] + up, ctrl[2] + r[2] * across - o[2] * depth]
}

fn layout(ctrl: [i32; 3], front: Dir, floor: &'static Block) -> Vec<([i32; 3], Expect)> {
    let mut cells = Vec::with_capacity(74);
    for up in 0..=2 {
        for depth in 0..=4 {
            for across in -2..=2 {
                let p = cell(ctrl, front, across, depth, up);
                if p == ctrl {
                    continue;
                }
                let inside = across.abs() <= 1 && (1..=3).contains(&depth);
                let want = if up == 0 {
                    Expect::Block(if inside { floor } else { &FOUNDRY_BRICKS })
                } else if inside {
                    Expect::Air
                } else if depth == 0 && across.abs() <= 1 {
                    Expect::Block(&FOUNDRY_WINDOW)
                } else {
                    Expect::Block(&FOUNDRY_BRICKS)
                };
                cells.push((p, want));
            }
        }
    }
    cells
}

fn fuel_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    layout(ctrl, front, &FOUNDRY_BRICKS)
}

fn electric_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    layout(ctrl, front, &HEATING_COIL)
}

/// The pool's cells: `row` 0 (lower) or 1.
fn pool(ctrl: [i32; 3], front: Dir, row: i32) -> Vec<[i32; 3]> {
    let mut v = Vec::with_capacity(9);
    for depth in 1..=3 {
        for across in -1..=1 {
            v.push(cell(ctrl, front, across, depth, 1 + row));
        }
    }
    v
}

pub fn register(r: &mut Registry) {
    r.block(&FOUNDRY_BRICKS)
        .texture("foundry_bricks")
        .sound_group("base:block.stone")
        .hardness(3.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);
    r.block(&FOUNDRY_WINDOW)
        .texture("foundry_window")
        .cutout()
        .cull_same()
        .sound_group("base:block.glass")
        .hardness(2.0)
        .mineable("pickaxe")
        .on_use(multiblock::use_part)
        .tab(&TAB);
    r.block(&HEATING_COIL)
        // Only for the picture: the electric foundry it heats is running (its top glows).
        .prop("lit", ["false", "true"])
        .states(|p, s| {
            let top = if p.is("lit", "true") { "heating_coil_top" } else { "heating_coil_top_off" };
            s.textures(top, "heating_coil", "foundry_bricks")
        })
        .sound_group("base:block.stone")
        .hardness(3.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);

    r.entity_component(&FOUNDRY_STATE, Foundry::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&FOUNDRY_STATE, tick_foundries);

    r.machine(&FOUNDRY, &FOUNDRY_MENU)
        .block(|b| multiblock::controller_block(b, "foundry_bricks", "foundry_front", [15, 8, 3]))
        .group("input", Slots::grid(3, 2).tooltip("ironworks.foundry.input_slot"))
        .group("fuel", Slots::single().tooltip("ironworks.foundry.fuel_slot"))
        .attach(&FOUNDRY_STATE)
        .screen(|ui| screen(ui, false));
    r.machine(&ELECTRIC_FOUNDRY, &ELECTRIC_MENU)
        .block(|b| multiblock::controller_block(b, "foundry_bricks", "electric_foundry_front", [15, 8, 3]))
        .group("input", Slots::grid(3, 2).tooltip("ironworks.foundry.input_slot"))
        .attach(&FOUNDRY_STATE)
        .attach_with(&ENERGY, Energy { stored: 0, capacity: 32_000, max_in: 512, max_out: 0 })
        .screen(|ui| screen(ui, true));
}

fn screen(ui: &mut Ui, electric: bool) {
    ui.panel("panel", S::col().pad(7.0).gap(3.0).stretch(), |ui| {
        ui.title();
        status_line(ui, |c| c.menu_component(&FOUNDRY_STATE).is_some_and(|s| s.formed != 0));
        if electric {
            ui.text_bind(|c, out| {
                let e = c.menu_component(&ENERGY).unwrap_or_default();
                out.set("ironworks.energy", &[Arg::Int(e.stored), Arg::Int(e.capacity)]);
            });
            ui.progress_bind("ironworks_energy", S::default().size(80.0, 8.0), |c| {
                c.menu_component(&ENERGY).map_or(0.0, |e| if e.capacity > 0 { e.stored as f32 / e.capacity as f32 } else { 0.0 })
            });
        }
        ui.row(S::row().gap(6.0), |ui| {
            ui.spacer();
            ui.group("input");
            ui.recipe_arrow_bind(|c| {
                c.menu_component(&FOUNDRY_STATE).map_or(0.0, |s| {
                    (0..SLOTS).map(|i| ratio(s.progress[i], s.progress_max[i])).fold(0.0, f32::max)
                })
            });
            if !electric {
                ui.column(S::col().gap(2.0), |ui| {
                    ui.group("fuel");
                    ui.progress_bind_dir("ironworks_flame", S::default().size(14.0, 14.0), abi::ui_dir::UP, |c| {
                        c.menu_component(&FOUNDRY_STATE).map_or(0.0, |s| ratio(s.burn, s.burn_max))
                    });
                });
            }
            ui.progress_bind_dir("ironworks_metal", S::default().size(14.0, 44.0), abi::ui_dir::UP, |c| {
                c.menu_component(&FOUNDRY_STATE).map_or(0.0, |s| ratio(s.total, CAPACITY))
            });
            ui.spacer();
        });
        ui.text_bind(|c, out| {
            let s = c.menu_component(&FOUNDRY_STATE).unwrap_or_default();
            let key = if s.hot == 0 {
                "ironworks.foundry.cold"
            } else if s.melting != 0 {
                "ironworks.foundry.melting"
            } else {
                "ironworks.foundry.keeping"
            };
            out.set(key, &[Arg::Int(s.total as i64), Arg::Int(CAPACITY as i64)]);
        });
        ui.text_bind(|c, out| {
            let s = c.menu_component(&FOUNDRY_STATE).unwrap_or_default();
            if s.too_cold > 0 {
                let i = s.too_cold as usize - 1;
                out.set("ironworks.foundry.too_cold", &[Arg::Key(MOLTEN_KEYS[i]), Arg::Int(METALS[i].melt as i64)]);
            } else {
                out.set("ironworks.foundry.heat", &[Arg::Int(s.heat as i64)]);
            }
        });
        for (i, m) in METALS.iter().enumerate() {
            let key: &'static str = Box::leak(format!("ironworks.molten.{}", m.name).into_boxed_str());
            ui.text_bind(move |c, out| {
                let s = c.menu_component(&FOUNDRY_STATE).unwrap_or_default();
                if s.metals[i] > 0 {
                    out.set("ironworks.foundry.metal", &[Arg::Key(key), Arg::Int(s.metals[i] as i64)]);
                } else {
                    out.set("ironworks.hud.blank", &[]);
                }
            });
        }
        ui.player_inventory(true);
    });
}

fn tick_foundries(b: &mut SystemBatch<Foundry>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let electric = ELECTRIC_FOUNDRY.is(w.get(pos));
        let k = if electric { ELECTRIC_KIND } else { KIND };
        let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) else { continue };
        let was = s.formed;
        s.formed = multiblock::formed_now(&w, k, id, pos, ticks) as u32;
        if s.formed == 0 {
            s.hot = 0;
            s.melting = 0;
            if was != 0 || (w.time() + id) % 20 == 0 {
                show_pool(&w, pos, front, &[0; 9]);
            }
            light(&w, pos, front, false);
            continue;
        }
        let inv = w.inventory(id);
        let input = inv.group("input");
        // The heat it can reach: the coils, the fire burning, or the fire the fuel would light.
        let reach = if electric {
            ELECTRIC_HEAT
        } else if s.burn > 0 {
            s.fuel_heat
        } else {
            let fuel = inv.group("fuel").get(0);
            if fuel.is_empty() { 0 } else { fuel_heat(fuel.item) }
        };
        // What melts and fits: slots whose metal has room and is not too hot for it.
        let mut room = CAPACITY.saturating_sub(s.total);
        let mut meltable = [None; SLOTS];
        s.too_cold = 0;
        for (i, slot) in meltable.iter_mut().enumerate() {
            let stack = input.get(i as u32);
            if let Some((m, mb)) = (!stack.is_empty()).then(|| metals::melts(stack.item)).flatten() {
                if METALS[m].melt > reach {
                    if s.too_cold == 0 {
                        s.too_cold = m as u32 + 1;
                    }
                    continue;
                }
                if mb <= room {
                    room -= mb;
                    *slot = Some((m, mb));
                }
            }
        }
        let melting = meltable.iter().any(Option::is_some);
        let keeping = s.total > 0;
        // Heat, in two stages: melting costs four times what keeping it molten does.
        let hot = if !melting && !keeping {
            false
        } else if electric {
            let cost = if melting { MELT_EU } else { KEEP_EU } * ticks as i64;
            match w.energy_mut(id) {
                Some(e) if e.stored >= cost => {
                    e.stored -= cost;
                    true
                }
                _ => false,
            }
        } else {
            let mut need = if melting { MELT_BURN } else { KEEP_BURN } * ticks;
            while need > 0 {
                if s.burn == 0 && !refuel(&inv, s) {
                    break;
                }
                let n = need.min(s.burn);
                s.burn -= n;
                need -= n;
            }
            need == 0
        };
        s.hot = hot as u32;
        s.heat = if !hot { 0 } else if electric { ELECTRIC_HEAT } else { s.fuel_heat };
        s.melting = (hot && melting) as u32;
        if hot {
            let speed = if electric { 2 } else { 1 };
            for (i, slot) in meltable.iter().enumerate() {
                let Some((m, mb)) = *slot else {
                    s.progress[i] = 0;
                    s.progress_max[i] = 0;
                    continue;
                };
                s.progress_max[i] = mb * TICKS_PER_MB;
                s.progress[i] += ticks * speed;
                if s.progress[i] >= s.progress_max[i] {
                    let stack = input.get(i as u32);
                    input.set(i as u32, stack.shrink(1));
                    s.metals[m] += mb;
                    s.progress[i] = 0;
                }
            }
            for al in &ALLOYS {
                // In steps of one part each way (a millibucket a part), about `2 * ALLOY_RATE` of
                // alloy a tick.
                let whole = al.parts + al.other_parts;
                let n = (s.metals[al.one] / al.parts)
                    .min(s.metals[al.other] / al.other_parts)
                    .min((2 * ALLOY_RATE * ticks / whole).max(1));
                if n > 0 {
                    s.metals[al.one] -= n * al.parts;
                    s.metals[al.other] -= n * al.other_parts;
                    s.metals[al.into] += n * whole;
                }
            }
        }
        s.total = s.metals.iter().sum();
        if (w.time() + id) % POOL_EVERY == 0 || ticks > 1 {
            show_pool(&w, pos, front, &s.metals);
        }
        light(&w, pos, front, hot);
    }
}

/// Lights the controller, and an electric foundry's heating coils with it (their glow only).
fn light(w: &World, pos: [i32; 3], front: Dir, on: bool) {
    let was = w.prop(pos, "lit") == Some("true");
    set_lit(w, pos, on);
    if was != on && ELECTRIC_FOUNDRY.is(w.get(pos)) {
        for (p, _) in electric_layout(pos, front) {
            if HEATING_COIL.is(w.get(p)) {
                set_lit(w, p, on);
            }
        }
    }
}

/// Lights the fire again from the fuel slot.
fn refuel(inv: &Inventory, s: &mut Foundry) -> bool {
    let fuel = inv.group("fuel");
    if fuel.len() == 0 {
        return false;
    }
    let stack = fuel.get(0);
    if let Some(t) = (!stack.is_empty()).then(|| base_api::FUEL.on_item(stack.item)).flatten().filter(|t| *t > 0) {
        fuel.set(0, use_one(stack));
        s.fuel_heat = fuel_heat(stack.item);
        s.burn = t;
        s.burn_max = t;
        return true;
    }
    false
}

/// The metal at height `px` (sixteenths from the pool's floor) in a pool of `metals`, layered in
/// their order, the first at the bottom.
fn metal_at(metals: &[u32; 9], px: f32) -> Option<usize> {
    let mut top = 0.0;
    for (i, &mb) in metals.iter().enumerate() {
        top += mb as f32 * 32.0 / CAPACITY as f32;
        if mb > 0 && px < top {
            return Some(i);
        }
    }
    metals.iter().rposition(|&mb| mb > 0)
}

/// Fills the pool's cells with molten metal up to how full it is: each row shows the metal at
/// its surface.
fn show_pool(w: &World, ctrl: [i32; 3], front: Dir, metals: &[u32; 9]) {
    let total: u32 = metals.iter().sum();
    let height = total as f32 * 32.0 / CAPACITY as f32;
    for row in 0..2 {
        let top = (height - 16.0 * row as f32).clamp(0.0, 16.0);
        let want = if top <= 0.0 {
            0
        } else {
            let px = (16.0 * row as f32 + top - 0.5).max(0.0);
            let level = (top.ceil() as u32).max(1);
            metal_at(metals, px).map_or(0, |m| metals::molten(m, level))
        };
        for p in pool(ctrl, front, row) {
            let now = w.get(p);
            // Only the pool's own blocks and air are touched.
            if now != want && (now == 0 || metals::MOLTEN.is(now)) {
                w.set(p, want);
            }
        }
    }
}

/// The formed foundry whose structure holds `pos` (any of its blocks): its entity.
pub fn foundry_at(w: &World, pos: [i32; 3]) -> u64 {
    let id = multiblock::item_owner(w, pos);
    if id != 0 && w.component(id, &FOUNDRY_STATE).is_some() { id } else { 0 }
}

/// Pours `mb` of `metal` into the foundry `id`; how much fit.
pub fn fill(w: &World, id: u64, metal: usize, mb: u32) -> u32 {
    let Some(s) = w.component_mut(id, &FOUNDRY_STATE) else { return 0 };
    if s.formed == 0 {
        return 0;
    }
    let n = mb.min(CAPACITY.saturating_sub(s.total));
    s.metals[metal] += n;
    s.total += n;
    n
}

/// Room left in the foundry `id`.
pub fn room(w: &World, id: u64) -> u32 {
    w.component(id, &FOUNDRY_STATE).filter(|s| s.formed != 0).map_or(0, |s| CAPACITY.saturating_sub(s.total))
}

/// The metal at the bottom of the hot foundry `id`'s pool and how much of it there is.
pub fn bottom(w: &World, id: u64) -> Option<(usize, u32)> {
    let s = w.component(id, &FOUNDRY_STATE)?;
    if s.formed == 0 || s.hot == 0 {
        return None;
    }
    s.metals.iter().position(|&mb| mb > 0).map(|m| (m, s.metals[m]))
}

/// Takes up to `mb` of `metal` out of the foundry `id`; how much it took.
pub fn drain(w: &World, id: u64, metal: usize, mb: u32) -> u32 {
    let Some(s) = w.component_mut(id, &FOUNDRY_STATE) else { return 0 };
    let n = mb.min(s.metals[metal]);
    s.metals[metal] -= n;
    s.total -= n;
    n
}
