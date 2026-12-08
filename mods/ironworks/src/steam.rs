//! Steam: a boiler multiblock that grows with the layers stacked on it, steam pipes, and a steam
//! engine that turns steam back into electricity.
//!
//! - The **boiler** stands on a 3 x 3 firebox: firebox bricks with the **boiler base** (the
//!   controller) in the middle of the front. On it go full 3 x 3 layers of iron **boiler
//!   vessels**, 1 to 8 of them; each layer holds more steam and boils more at once. Built (or
//!   built from the blueprint book), it is brought to life with the forge hammer. Layers added or
//!   taken off later count at once; the bottom layer has to stay.
//! - It burns solid fuel (anything that burns in a furnace) or creosote, and boils water from
//!   water source blocks around or under the firebox, or from water buckets.
//! - Steam leaves the boiler base through steam pipes (or steam cables) to whatever takes steam:
//!   the steam engine, or the steam fist in the boiler's own charging slot.

use std::collections::{HashSet, VecDeque};

use weft_sdk::*;

use crate::TAB;
use crate::cable::carries_steam;
use crate::multiblock::{self, CREOSOTE_BUCKET, Expect, Kind, fits, put, ratio, set_lit, status_line};

pub static BOILER: Block = Block::named("boiler");
pub static VESSEL: Block = Block::named("boiler_vessel");
pub static FIREBOX: Block = Block::named("boiler_firebox");
pub static STEAM_ENGINE: Block = Block::named("steam_engine");
static BOILER_MENU: Menu = Menu::named("boiler");
static ENGINE_MENU: Menu = Menu::named("steam_engine");
static WATER: Block = Block::named("base:water");
static BUCKET: Item = Item::named("base:bucket");
static WATER_BUCKET: Item = Item::named("base:water_bucket");
use base_api::FUEL;

pub const KIND: Kind = Kind { controller: &BOILER, menu: &BOILER_MENU, layout: boiler_layout };

/// The tallest boiler: layers of vessels stacked on the firebox.
pub const MAX_LAYERS: u32 = 8;
/// Steam each layer holds, and boils per tick while the fire burns.
const STEAM_PER_LAYER: u32 = 16_000;
const BOIL_PER_LAYER: u32 = 20;
/// Water the base holds; what one water source next to it gives per tick.
const WATER_TANK: u32 = 16_000;
const WATER_PER_SOURCE: u32 = 40;
const BUCKET_MB: u32 = 1_000;
const CREOSOTE_TANK: u32 = 8_000;
/// Fire (fuel ticks) from one millibucket of creosote: a bucket burns as long as five coal.
const FIRE_PER_CREOSOTE_MB: u32 = 8;
/// Steam pushed into the pipes per tick at most, and how far the pipes reach.
const PIPE_RATE: u32 = 200;
const PIPE_REACH: usize = 256;
/// The engine: steam it holds, uses per tick at most, and energy per millibucket.
const ENGINE_TANK: u32 = 8_000;
const ENGINE_USE: u32 = 40;
const EU_PER_MB: i64 = 2;
/// Steam per tick that the charging slot puts into a steam fist.
const CHARGE_RATE: u32 = 20;

value! {
    #[derive(Default)]
    pub struct Boiler {
        pub formed: u32,
        pub layers: u32,
        pub fire: u32,
        pub fire_max: u32,
        pub water: u32,
        pub creosote: u32,
        pub steam: u32,
        pub boiling: u32,
    }
}
value! {
    /// Steam a machine takes from pipes.
    #[derive(Default)]
    pub struct SteamTank { pub stored: u32, pub capacity: u32 }
}
value! {
    #[derive(Default)]
    pub struct Engine { pub running: u32, pub power: u32 }
}
static BOILER_STATE: Component<Boiler> = Component::named("ironworks:boiler");
pub static STEAM: Component<SteamTank> = Component::named("ironworks:steam");
static ENGINE_STATE: Component<Engine> = Component::named("ironworks:steam_engine");

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// A cell `across` to the right, `depth` behind the front and `up` above the controller.
fn cell(ctrl: [i32; 3], front: Dir, across: i32, depth: i32, up: i32) -> [i32; 3] {
    let o = front.offset();
    let r = [-o[2], 0, o[0]];
    [ctrl[0] + r[0] * across - o[0] * depth, ctrl[1] + up, ctrl[2] + r[2] * across - o[2] * depth]
}

/// The 3 x 3 cells of the layer `up` above the controller.
fn layer(ctrl: [i32; 3], front: Dir, up: i32) -> impl Iterator<Item = [i32; 3]> {
    (0..=2).flat_map(move |depth| (-1..=1).map(move |across| cell(ctrl, front, across, depth, up)))
}

/// What it takes to form: the firebox and the first layer of vessels (more layers count later).
fn boiler_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    let mut cells: Vec<_> = layer(ctrl, front, 0)
        .filter(|p| *p != ctrl)
        .map(|p| (p, Expect::Block(&FIREBOX)))
        .collect();
    cells.extend(layer(ctrl, front, 1).map(|p| (p, Expect::Block(&VESSEL))));
    cells
}

/// A block a steam pipe joins: a boiler base, or a machine that takes steam.
pub fn steam_block(w: &World, p: [i32; 3], state: u32) -> bool {
    if BOILER.is(state) {
        return true;
    }
    let id = w.block_entity(p);
    id != 0 && w.component(id, &STEAM).is_some()
}

pub fn register(r: &mut Registry) {
    r.block(&FIREBOX)
        .texture("boiler_firebox")
        .hardness(3.5)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);
    r.block(&VESSEL)
        .textures("boiler_vessel_top", "boiler_vessel", "boiler_vessel_top")
        .on_use(multiblock::use_part)
        .hardness(3.5)
        .mineable("pickaxe")
        .needs_tool(0)
        .tab(&TAB);
    boiler(r);
    engine(r);
}

fn tank_text(ui: &mut Ui, key: &'static str, f: impl Fn(&Boiler) -> (u32, u32) + Send + Sync + 'static) {
    ui.text_bind(move |c, out| {
        let (a, b) = f(&c.menu_component(&BOILER_STATE).unwrap_or_default());
        out.set(key, &[Arg::Int(a as i64), Arg::Int(b as i64)]);
    });
}

fn boiler(r: &mut Registry) {
    r.entity_component(&BOILER_STATE, Boiler::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&BOILER_STATE, tick_boilers);
    r.machine(&BOILER, &BOILER_MENU)
        .block(|b| multiblock::controller_block(b, "boiler_firebox", "boiler_front", [14, 8, 3]))
        .group("fuel", Slots::single().tooltip("ironworks.boiler.fuel_slot"))
        .group("bucket_in", Slots::single().limit(1).tooltip("ironworks.boiler.bucket_slot"))
        .group("bucket_out", Slots::single().output())
        .group("charge", Slots::single().limit(1).tooltip("ironworks.boiler.charge_slot"))
        .attach(&BOILER_STATE)
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(3.0).stretch(), |ui| {
                ui.title();
                status_line(ui, |c| c.menu_component(&BOILER_STATE).is_some_and(|s| s.formed != 0));
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&BOILER_STATE).unwrap_or_default();
                    out.set("ironworks.boiler.layers", &[Arg::Int(s.layers as i64), Arg::Int(MAX_LAYERS as i64)]);
                });
                ui.row(S::row().gap(6.0), |ui| {
                    ui.spacer();
                    ui.column(S::col().gap(2.0), |ui| {
                        ui.group("fuel");
                        ui.progress_bind_dir("ironworks_flame", S::default().size(14.0, 14.0), abi::ui_dir::UP, |c| {
                            c.menu_component(&BOILER_STATE).map_or(0.0, |s| ratio(s.fire, s.fire_max))
                        });
                    });
                    ui.column(S::col().gap(2.0), |ui| {
                        ui.group("bucket_in");
                        ui.group("bucket_out");
                    });
                    ui.progress_bind_dir("ironworks_water", S::default().size(12.0, 44.0), abi::ui_dir::UP, |c| {
                        c.menu_component(&BOILER_STATE).map_or(0.0, |s| ratio(s.water, WATER_TANK))
                    });
                    ui.progress_bind_dir("ironworks_tank", S::default().size(12.0, 44.0), abi::ui_dir::UP, |c| {
                        c.menu_component(&BOILER_STATE).map_or(0.0, |s| ratio(s.creosote, CREOSOTE_TANK))
                    });
                    ui.progress_bind_dir("ironworks_steam", S::default().size(12.0, 44.0), abi::ui_dir::UP, |c| {
                        c.menu_component(&BOILER_STATE)
                            .map_or(0.0, |s| ratio(s.steam, s.layers * STEAM_PER_LAYER))
                    });
                    ui.column(S::col().gap(2.0), |ui| {
                        ui.group("charge");
                    });
                    ui.spacer();
                });
                tank_text(ui, "ironworks.boiler.water", |s| (s.water, WATER_TANK));
                tank_text(ui, "ironworks.boiler.creosote", |s| (s.creosote, CREOSOTE_TANK));
                tank_text(ui, "ironworks.boiler.steam", |s| (s.steam, s.layers * STEAM_PER_LAYER));
                ui.player_inventory(true);
            });
        });
}

fn engine(r: &mut Registry) {
    r.entity_component(&ENGINE_STATE, Engine::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.entity_component(&STEAM, SteamTank::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&ENGINE_STATE, tick_engines);
    r.machine(&STEAM_ENGINE, &ENGINE_MENU)
        .block(|b| {
            b.facing(Facings::HORIZONTAL, Toward::Player)
                .prop("running", ["false", "true"])
                .states(|p, s| {
                    let mut f = ["steam_engine_side"; 6];
                    f[Dir::Up.face() as usize] = "steam_engine_top";
                    f[p.facing().face() as usize] =
                        if p.is("running", "true") { "steam_engine_front_running" } else { "steam_engine_front" };
                    s.faces(f)
                })
                .hardness(3.5)
                .mineable("pickaxe")
                .needs_tool(0)
                .tab(&TAB)
        })
        .attach(&ENGINE_STATE)
        .attach_with(&STEAM, SteamTank { stored: 0, capacity: ENGINE_TANK })
        .attach_with(&ENERGY, Energy { stored: 0, capacity: 20_000, max_in: 0, max_out: 512 })
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                ui.text_bind(|c, out| {
                    let e = c.menu_component(&ENERGY).unwrap_or_default();
                    out.set("ironworks.energy", &[Arg::Int(e.stored), Arg::Int(e.capacity)]);
                });
                ui.progress_bind("ironworks_energy", S::default().size(80.0, 8.0), |c| {
                    c.menu_component(&ENERGY)
                        .map_or(0.0, |e| if e.capacity > 0 { e.stored as f32 / e.capacity as f32 } else { 0.0 })
                });
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&STEAM).unwrap_or_default();
                    out.set("ironworks.engine.steam", &[Arg::Int(s.stored as i64), Arg::Int(s.capacity as i64)]);
                });
                ui.progress_bind("ironworks_steam_bar", S::default().size(80.0, 8.0), |c| {
                    c.menu_component(&STEAM).map_or(0.0, |s| ratio(s.stored, s.capacity))
                });
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&ENGINE_STATE).unwrap_or_default();
                    out.set("ironworks.engine.status", &[Arg::Int(s.power as i64)]);
                });
                ui.player_inventory(true);
            });
        });
}

/// Full layers of vessels stacked on the firebox, from the bottom.
fn count_layers(w: &World, ctrl: [i32; 3], front: Dir) -> u32 {
    let mut n = 0;
    while n < MAX_LAYERS
        && layer(ctrl, front, n as i32 + 1).all(|p| w.get_loaded(p).is_some_and(|s| VESSEL.is(s)))
    {
        n += 1;
    }
    n
}

/// Water source blocks around the firebox or under it.
fn water_sources(w: &World, ctrl: [i32; 3], front: Dir) -> u32 {
    let mut around = Vec::with_capacity(21);
    for depth in -1..=3 {
        for across in -2i32..=2 {
            let inside = (0..=2).contains(&depth) && (-1..=1).contains(&across);
            let corner = (depth == -1 || depth == 3) && across.abs() == 2;
            if !inside && !corner {
                around.push(cell(ctrl, front, across, depth, 0));
            }
        }
    }
    around.extend(layer(ctrl, front, -1));
    around.into_iter().filter(|p| w.get_loaded(*p) == Some(WATER.id())).count() as u32
}

/// Water and creosote buckets go into their tanks and come back out empty.
fn pour(inv: &Inventory, s: &mut Boiler) {
    let (bucket_in, bucket_out) = (inv.group("bucket_in"), inv.group("bucket_out"));
    let (full, empties) = (bucket_in.get(0), bucket_out.get(0));
    if full.is_empty() || !fits(empties, ItemStack::new(BUCKET.id(), 1)) {
        return;
    }
    let tank = if full.item == WATER_BUCKET.id() && s.water + BUCKET_MB <= WATER_TANK {
        &mut s.water
    } else if full.item == CREOSOTE_BUCKET.id() && s.creosote + BUCKET_MB <= CREOSOTE_TANK {
        &mut s.creosote
    } else {
        return;
    };
    *tank += BUCKET_MB;
    bucket_in.set(0, full.shrink(1));
    bucket_out.set(0, put(empties, ItemStack::new(BUCKET.id(), 1)));
}

/// Lights the fire again from the fuel slot, else from the creosote tank.
fn refuel(inv: &Inventory, s: &mut Boiler) -> bool {
    let fuel = inv.group("fuel");
    let stack = fuel.get(0);
    if let Some(ticks) = (!stack.is_empty()).then(|| FUEL.on_item(stack.item)).flatten().filter(|t| *t > 0) {
        fuel.set(0, stack.shrink(1));
        s.fire = ticks;
        s.fire_max = ticks;
        return true;
    }
    if s.creosote >= 25 {
        s.creosote -= 25;
        s.fire = 25 * FIRE_PER_CREOSOTE_MB;
        s.fire_max = s.fire;
        return true;
    }
    false
}

fn tick_boilers(b: &mut SystemBatch<Boiler>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let inv = w.inventory(id);
        let front = w.prop(pos, "facing").and_then(Dir::from_name).unwrap_or(Dir::North);
        s.formed = multiblock::formed_now(&w, KIND, id, pos, ticks) as u32;
        if s.formed == 0 {
            s.layers = 0;
        } else if ticks > 1 || (w.time() + id) % 20 == 0 || s.layers == 0 {
            s.layers = count_layers(&w, pos, front);
        }
        pour(&inv, s);
        let cap = s.layers * STEAM_PER_LAYER;
        s.steam = s.steam.min(cap);
        let sources = water_sources(&w, pos, front);
        let mut boiled = 0;
        // Catching up runs tick by tick, but no further than a few minutes.
        for _ in 0..ticks.min(6_000) {
            s.water = (s.water + sources * WATER_PER_SOURCE).min(WATER_TANK);
            let boil = (s.layers * BOIL_PER_LAYER).min(s.water).min(cap - s.steam);
            if boil == 0 {
                break;
            }
            if s.fire == 0 && !refuel(&inv, s) {
                break;
            }
            s.fire = s.fire.saturating_sub(s.layers.max(1));
            s.water -= boil;
            s.steam += boil;
            boiled += boil;
        }
        s.boiling = (boiled > 0) as u32;
        set_lit(&w, pos, s.fire > 0 && boiled > 0);
        charge_fist(&inv, s, ticks);
        if s.steam > 0 {
            send_steam(&w, pos, s, ticks);
        }
        if boiled > 0 && ticks == 1 && w.time() % 10 == 0 {
            let top = cell(pos, front, 0, 1, s.layers as i32 + 1);
            w.spawn_particles(&Particle::named("core:poof"), [top[0] as f64 + 0.5, top[1] as f64 + 0.1, top[2] as f64 + 0.5])
                .count(2)
                .spread(0.2)
                .speed(0.05);
        }
    }
}

/// A steam fist in the charging slot takes steam from the boiler.
fn charge_fist(inv: &Inventory, s: &mut Boiler, ticks: u32) {
    let slot = inv.group("charge");
    let fist = slot.get(0);
    if fist.is_empty() || crate::fist::capacity(fist.item).is_none() {
        return;
    }
    let missing = crate::fist::missing(&fist);
    let give = missing.min(s.steam).min(CHARGE_RATE * ticks);
    if give > 0 {
        s.steam -= give;
        slot.set(0, crate::fist::filled(fist, give));
    }
}

/// Pushes steam through the pipes leaving the base at `pos` to every machine that takes steam,
/// shared evenly.
fn send_steam(w: &World, pos: [i32; 3], s: &mut Boiler, ticks: u32) {
    let mut seen = HashSet::from([pos]);
    let mut queue = VecDeque::from([pos]);
    let mut takers = Vec::new();
    while let Some(p) = queue.pop_front() {
        if seen.len() > PIPE_REACH {
            break;
        }
        for d in Dir::ALL {
            let n = add(p, d.offset());
            if !seen.insert(n) {
                continue;
            }
            let Some(state) = w.get_loaded(n) else { continue };
            if carries_steam(state) {
                queue.push_back(n);
            } else if p != pos || carries_steam(w.get(p)) {
                // Machines join through a pipe, not by touching the base.
                let id = w.block_entity(n);
                if id != 0 && w.component(id, &STEAM).is_some() {
                    takers.push(id);
                }
            }
        }
    }
    if takers.is_empty() {
        return;
    }
    let mut left = s.steam.min(PIPE_RATE * ticks);
    let share = (left / takers.len() as u32).max(1);
    for id in takers {
        if let Some(t) = w.component_mut(id, &STEAM) {
            let give = share.min(left).min(t.capacity.saturating_sub(t.stored));
            t.stored += give;
            left -= give;
            s.steam -= give;
        }
    }
}

fn tick_engines(b: &mut SystemBatch<Engine>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let room = w.energy(id).map_or(0, |e| e.capacity - e.stored).max(0);
        let stored = w.component(id, &STEAM).map_or(0, |t| t.stored);
        let used = (ENGINE_USE * ticks).min(stored).min((room / EU_PER_MB) as u32);
        if used > 0 {
            if let Some(t) = w.component_mut(id, &STEAM) {
                t.stored -= used;
            }
            if let Some(e) = w.energy_mut(id) {
                e.stored = (e.stored + used as i64 * EU_PER_MB).min(e.capacity);
            }
        }
        s.running = (used > 0) as u32;
        s.power = if ticks > 0 { used / ticks * EU_PER_MB as u32 } else { 0 };
        let want = if used > 0 { "true" } else { "false" };
        if w.prop(pos, "running") != Some(want) {
            w.set_prop(pos, "running", want);
        }
        if used > 0 && ticks == 1 && w.time() % 6 == 0 {
            w.spawn_particles(&Particle::named("core:poof"), [pos[0] as f64 + 0.5, pos[1] as f64 + 1.1, pos[2] as f64 + 0.5])
                .count(1)
                .spread(0.15)
                .speed(0.04);
        }
    }
}
