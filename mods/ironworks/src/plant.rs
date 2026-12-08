//! The creosote power plant: a combustion engine that burns creosote from the coke oven, the way
//! creosote oil was once burned as cheap heavy fuel.
//!
//! Shape (3 wide, 3 deep, 4 tall), the controller in the middle of the bottom layer's front:
//! - bottom layer: 3 x 3 plant casing
//! - second layer: two rows of plant casing in front, three creosote tanks along the back
//! - on the middle tank: a chimney two bricks tall (plain bricks)

use weft_sdk::*;

use crate::TAB;
use crate::multiblock::{self, Expect, Kind, fits, put, ratio, set_lit, status_line};

pub static POWER_PLANT: Block = Block::named("creosote_power_plant");
pub static PLANT_CASING: Block = Block::named("plant_casing");
pub static CREOSOTE_TANK: Block = Block::named("creosote_tank");
static BRICKS: Block = Block::named("base:bricks");
static PLANT_MENU: Menu = Menu::named("creosote_power_plant");
static BUCKET: Item = Item::named("base:bucket");
use crate::multiblock::CREOSOTE_BUCKET;

pub const KIND: Kind = Kind { controller: &POWER_PLANT, menu: &PLANT_MENU, layout: plant_layout };

/// Millibuckets the plant holds.
const TANK: u32 = 24_000;
const BUCKET_MB: u32 = 1_000;
/// Energy made per tick, and millibuckets burnt for it.
const PER_TICK: i64 = 160;
const BURN_MB: u32 = 1;

value! {
    #[derive(Default)]
    pub struct Plant { pub formed: u32, pub fuel: u32, pub running: u32 }
}
static PLANT_STATE: Component<Plant> = Component::named("ironworks:plant");

/// A cell `across` to the right, `depth` behind the front and `up` above the controller.
fn cell(ctrl: [i32; 3], front: Dir, across: i32, depth: i32, up: i32) -> [i32; 3] {
    let o = front.offset();
    let r = [-o[2], 0, o[0]];
    [ctrl[0] + r[0] * across - o[0] * depth, ctrl[1] + up, ctrl[2] + r[2] * across - o[2] * depth]
}

fn plant_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    let mut cells = Vec::with_capacity(19);
    for depth in 0..=2 {
        for across in -1..=1 {
            let p = cell(ctrl, front, across, depth, 0);
            if p != ctrl {
                cells.push((p, Expect::Block(&PLANT_CASING)));
            }
            let upper = if depth == 2 { &CREOSOTE_TANK } else { &PLANT_CASING };
            cells.push((cell(ctrl, front, across, depth, 1), Expect::Block(upper)));
        }
    }
    cells.push((cell(ctrl, front, 0, 2, 2), Expect::Block(&BRICKS)));
    cells.push((cell(ctrl, front, 0, 2, 3), Expect::Block(&BRICKS)));
    cells
}

pub fn register(r: &mut Registry) {
    r.block(&PLANT_CASING)
        .texture("plant_casing")
        .hardness(5.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);
    r.block(&CREOSOTE_TANK)
        .textures("creosote_tank_top", "creosote_tank", "creosote_tank_top")
        .hardness(3.0)
        .mineable("pickaxe")
        .on_use(multiblock::use_part)
        .tab(&TAB);

    r.entity_component(&PLANT_STATE, Plant::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&PLANT_STATE, tick_plants);
    r.machine(&POWER_PLANT, &PLANT_MENU)
        .block(|b| multiblock::controller_block(b, "plant_casing", "creosote_power_plant_front", [15, 9, 3]))
        .group("fuel_in", Slots::single().tooltip("ironworks.plant.fuel_slot"))
        .group("bucket_out", Slots::single().output())
        .attach(&PLANT_STATE)
        .attach_with(&ENERGY, Energy { stored: 0, capacity: 80_000, max_in: 0, max_out: 2_048 })
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                status_line(ui, |c| c.menu_component(&PLANT_STATE).is_some_and(|s| s.formed != 0));
                ui.text_bind(|c, out| {
                    let e = c.menu_component(&ENERGY).unwrap_or_default();
                    out.set("ironworks.energy", &[Arg::Int(e.stored), Arg::Int(e.capacity)]);
                });
                ui.progress_bind("ironworks_energy", S::default().size(80.0, 8.0), |c| {
                    c.menu_component(&ENERGY)
                        .map_or(0.0, |e| if e.capacity > 0 { e.stored as f32 / e.capacity as f32 } else { 0.0 })
                });
                ui.row(S::row().gap(8.0), |ui| {
                    ui.spacer();
                    ui.column(S::col().gap(2.0), |ui| {
                        ui.group("fuel_in");
                        ui.group("bucket_out");
                    });
                    ui.progress_bind_dir("ironworks_tank", S::default().size(12.0, 44.0), abi::ui_dir::UP, |c| {
                        c.menu_component(&PLANT_STATE).map_or(0.0, |s| ratio(s.fuel, TANK))
                    });
                    ui.spacer();
                });
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&PLANT_STATE).unwrap_or_default();
                    let key = if s.running != 0 { "ironworks.plant.running" } else { "ironworks.plant.idle" };
                    out.set(key, &[Arg::Int(s.fuel as i64), Arg::Int(TANK as i64), Arg::Int(PER_TICK)]);
                });
                ui.player_inventory(true);
            });
        });
}

/// Creosote buckets in the fuel slot are poured into the tank and come back out empty.
fn pour(inv: &Inventory, s: &mut Plant) {
    let (fuel_in, bucket_out) = (inv.group("fuel_in"), inv.group("bucket_out"));
    let (full, empties) = (fuel_in.get(0), bucket_out.get(0));
    let empty = ItemStack::new(BUCKET.id(), 1);
    if !full.is_empty() && full.item == CREOSOTE_BUCKET.id() && s.fuel + BUCKET_MB <= TANK && fits(empties, empty) {
        fuel_in.set(0, full.shrink(1));
        bucket_out.set(0, put(empties, empty));
        s.fuel += BUCKET_MB;
    }
}

fn tick_plants(b: &mut SystemBatch<Plant>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        pour(&w.inventory(id), s);
        s.formed = multiblock::formed_now(&w, KIND, id, pos, ticks) as u32;
        let room = w.energy(id).map_or(0, |e| e.capacity - e.stored).max(0);
        let n = if s.formed == 0 { 0 } else { (ticks as i64).min((s.fuel / BURN_MB) as i64).min(room / PER_TICK).max(0) };
        if n > 0 {
            s.fuel -= n as u32 * BURN_MB;
            if let Some(e) = w.energy_mut(id) {
                e.stored = (e.stored + n * PER_TICK).min(e.capacity);
            }
        }
        s.running = (n > 0) as u32;
        set_lit(&w, pos, n > 0);
        if n > 0 && ticks == 1 && w.time() % 8 == 0 {
            if let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) {
                let top = cell(pos, front, 0, 2, 4);
                w.spawn_particles(&Particle::named("core:smoke"), [top[0] as f64 + 0.5, top[1] as f64 + 0.1, top[2] as f64 + 0.5])
                    .count(3)
                    .spread(0.15)
                    .speed(0.08);
            }
        }
    }
}
