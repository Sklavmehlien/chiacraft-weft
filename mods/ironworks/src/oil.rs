//! Oil: crude oil under the ground, a nodding rig to pump it, an oil still to make diesel of it,
//! and a diesel generator to burn that.
//!
//! - **Oil fields**: about one chunk in seven has a field of crude oil deep under it, from half a
//!   million to two million millibuckets. Some show it with a **seep**: a small black pool of
//!   crude at the surface. A drained field still gives a trickle.
//! - **Nodding rig** (multiblock): the wellhead (the controller) in front, a base three blocks
//!   long behind it, and an A-frame two blocks tall on the middle of the base. Formed, a steel
//!   walking beam sits on the frame and nods while it pumps. It runs on electricity and pumps
//!   the field under the wellhead's chunk into its crude tank; liquid pipes carry the crude away.
//! - **Oil still**: heats crude oil with electricity into diesel, leaving lumps of bitumen.
//! - **Diesel generator**: burns diesel for a lot of electricity.

use weft_sdk::*;

use crate::TAB;
use crate::fluids::{self, BUCKET_MB, CRUDE, CRUDE_ID, DIESEL_ID, IN, OUT, TANKS, Tanks};
use crate::multiblock::{self, Expect, Kind, fits, put, ratio, set_lit, status_line};

pub static RIG: Block = Block::named("nodding_rig");
pub static RIG_BASE: Block = Block::named("rig_base");
pub static RIG_FRAME: Block = Block::named("rig_frame");
static RIG_MENU: Menu = Menu::named("nodding_rig");
static RIG_BODY: Entity = Entity::named("nodding_rig_beam");
pub const KIND: Kind = Kind { controller: &RIG, menu: &RIG_MENU, layout: rig_layout };

pub static STILL: Block = Block::named("oil_still");
static STILL_MENU: Menu = Menu::named("oil_still");
pub static GENERATOR: Block = Block::named("diesel_generator");
static GENERATOR_MENU: Menu = Menu::named("diesel_generator");
pub static BITUMEN: Item = Item::named("bitumen");
pub static ASPHALT: Block = Block::named("asphalt");

/// The rig: electricity per tick, crude per tick from a full field, and from a drained one.
const RIG_EU: i64 = 48;
const RIG_PUMP: u32 = 15;
const RIG_TRICKLE: u32 = 2;
const RIG_TANK: u32 = 16 * BUCKET_MB;
/// The still: crude it takes per tick, diesel it gives, electricity, and crude per bitumen.
const STILL_CRUDE: u32 = 10;
const STILL_DIESEL: u32 = 8;
const STILL_EU: i64 = 32;
const CRUDE_PER_BITUMEN: u32 = 2 * BUCKET_MB;
/// The generator: diesel per tick, and electricity from it.
const GEN_DIESEL: u32 = 1;
const GEN_EU: i64 = 200;

value! {
    #[derive(Default)]
    pub struct Rig { pub formed: u32, pub field: u32, pub drained: u32, pub pumping: u32, pub rate: u32, pub known: u32 }
}
value! {
    #[derive(Default)]
    pub struct Still { pub running: u32, pub to_bitumen: u32 }
}
value! {
    #[derive(Default)]
    pub struct Generator { pub running: u32, pub power: u32 }
}
pub static RIG_STATE: Component<Rig> = Component::named("ironworks:nodding_rig");
pub static STILL_STATE: Component<Still> = Component::named("ironworks:oil_still");
pub static GEN_STATE: Component<Generator> = Component::named("ironworks:diesel_generator");
/// Whether the beam nods now (not saved: set again after loading).
static NODDING: Component<u32> = Component::named("ironworks:nodding");

// ---------------------------------------------------------------------------------------------
// Oil fields

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn chunk_hash(seed: u64, cx: i32, cz: i32) -> u64 {
    mix(seed ^ 0x0117_F1E1D ^ mix((cx as u32 as u64) << 32 | cz as u32 as u64))
}

/// The crude oil (mB) under chunk (`cx`, `cz`) of a world with `seed`; 0: none.
pub fn field(seed: u64, cx: i32, cz: i32) -> u32 {
    let h = chunk_hash(seed, cx, cz);
    if h % 7 != 0 {
        return 0;
    }
    500_000 + ((h >> 8) % 1_500_000) as u32
}

/// Whether the field of a chunk shows at the surface.
fn seeps(seed: u64, cx: i32, cz: i32) -> bool {
    field(seed, cx, cz) > 0 && (chunk_hash(seed, cx, cz) >> 40) % 3 != 0
}

/// Small pools of crude oil at the surface over some oil fields.
fn seep(g: &mut Gen) {
    let Some(&cols) = g.columns() else { return };
    let [ox, oy, oz] = g.origin();
    let (cx, cz) = (ox.div_euclid(16), oz.div_euclid(16));
    let seed = g.seed();
    if !seeps(seed, cx, cz) {
        return;
    }
    let h = chunk_hash(seed, cx, cz);
    // The middle of the pool, away from the chunk's edges.
    let (mx, mz) = (4 + ((h >> 12) % 8) as i32, 4 + ((h >> 16) % 8) as i32);
    let height = cols[(mz * 16 + mx) as usize].height;
    let y = height - oy;
    if !(1..15).contains(&y) {
        return;
    }
    let oil = CRUDE.id();
    let water = Block::named("base:water").id();
    let mut cells = Vec::new();
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let r = dx * dx + dz * dz;
            let keep = r <= 1 || (r <= 4 && (h >> (20 + (dx + 2 + (dz + 2) * 5) as u64)) & 1 == 1);
            if keep {
                cells.push((mx + dx, mz + dz));
            }
        }
    }
    let solid = |g: &mut Gen, x: i32, yy: i32, z: i32| {
        let s = g.get(x as usize, yy as usize, z as usize);
        s != 0 && s != water && s != oil
    };
    let mut placed = Vec::new();
    for &(x, z) in &cells {
        if cols[(z * 16 + x) as usize].height != height {
            continue;
        }
        if !solid(g, x, y, z) || !solid(g, x, y - 1, z) || g.get(x as usize, y as usize + 1, z as usize) != 0 {
            continue;
        }
        // Held in on every side by ground or more of the pool.
        let held = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(ax, az)| {
            let (nx, nz) = (x + ax, z + az);
            cells.contains(&(nx, nz)) && cols[(nz * 16 + nx) as usize].height == height || solid(g, nx, y, nz)
        });
        if held {
            placed.push((x, z));
        }
    }
    for (x, z) in placed {
        g.set(x as usize, y as usize, z as usize, oil);
    }
}

// ---------------------------------------------------------------------------------------------
// Nodding rig

/// A cell `back` behind the controller, `up` above it.
fn cell(ctrl: [i32; 3], front: Dir, back: i32, up: i32) -> [i32; 3] {
    let o = front.offset();
    [ctrl[0] - o[0] * back, ctrl[1] + up, ctrl[2] - o[2] * back]
}

fn rig_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    vec![
        (cell(ctrl, front, 1, 0), Expect::Block(&RIG_BASE)),
        (cell(ctrl, front, 2, 0), Expect::Block(&RIG_BASE)),
        (cell(ctrl, front, 3, 0), Expect::Block(&RIG_BASE)),
        (cell(ctrl, front, 2, 1), Expect::Block(&RIG_FRAME)),
        (cell(ctrl, front, 2, 2), Expect::Block(&RIG_FRAME)),
    ]
}

/// Where the beam turns: on top of the frame.
fn pivot(ctrl: [i32; 3], front: Dir) -> [f64; 3] {
    let p = cell(ctrl, front, 2, 3);
    [p[0] as f64 + 0.5, p[1] as f64, p[2] as f64 + 0.5]
}

/// The walking beam, its +z toward the wellhead: the beam on its bearing, the horsehead over the
/// well with the rod down to it, the counterweight at the back, and the crank under it.
fn beam_model() -> Model {
    // Boxes are relative to their part's pivot. The beam turns about the bearing's top (y 3), the
    // crank about its shaft (y -26, z -16, over the base block behind the frame).
    let parts = vec![
        Part::new("bearing", [0.0, 0.0, 0.0])
            .cube([-3.0, 0.0, -3.0], [6.0, 3.0, 6.0], [96.0, 64.0])
            // The gearbox on the base, carrying the crank shaft.
            .cube([-4.0, -32.0, -20.0], [8.0, 9.0, 8.0], [68.0, 88.0]),
        Part::new("beam", [0.0, 3.0, 0.0])
            .cube([-2.0, 0.0, -22.0], [4.0, 4.0, 52.0], [0.0, 0.0])
            // The horsehead: a curved head stepped out over the well.
            .cube([-3.0, -1.0, 27.0], [6.0, 8.0, 6.0], [0.0, 64.0])
            .cube([-3.5, -7.0, 28.0], [7.0, 6.0, 7.0], [24.0, 64.0])
            .cube([-3.0, -13.0, 27.0], [6.0, 6.0, 6.0], [52.0, 64.0])
            // The wireline and rod down to the wellhead's top (y -35 here is the controller's top, 2 blocks down), off the head's face.
            .cube([-0.5, -35.0, 35.5], [1.0, 28.5, 1.0], [52.0, 80.0])
            // The equalizer under the tail and the two pitman arms down to the crank.
            .cube([-8.5, -2.5, -18.0], [17.0, 3.0, 3.0], [68.0, 80.0])
            .cube([7.5, -29.0, -17.0], [1.0, 27.0, 1.0], [60.0, 80.0])
            .cube([-8.5, -29.0, -17.0], [1.0, 27.0, 1.0], [60.0, 80.0]),
        Part::new("crank", [0.0, -26.0, -16.0])
            // The two crank arms with their counterweights, and the shaft through the gearbox.
            .cube([5.0, -5.0, -2.5], [2.0, 6.5, 5.0], [0.0, 80.0])
            .cube([-7.0, -5.0, -2.5], [2.0, 6.5, 5.0], [0.0, 80.0])
            .cube([-5.0, -1.0, -1.0], [10.0, 2.0, 2.0], [24.0, 80.0]),
    ];
    Model::from(parts).uv(128, 128)
}

fn bodies(w: &World, ctrl: [i32; 3], front: Dir) -> Vec<u64> {
    w.near(pivot(ctrl, front), 0.75, Some(&RIG_BODY))
}

fn remove_beam(w: &World, ctrl: [i32; 3]) {
    let p = [ctrl[0] as f64 + 0.5, ctrl[1] as f64 + 0.5, ctrl[2] as f64 + 0.5];
    for id in w.near(p, 5.0, Some(&RIG_BODY)) {
        w.remove(id);
    }
}

fn rig(r: &mut Registry) {
    r.block(&RIG_BASE)
        .textures("rig_base_top", "rig_base", "rig_base")
        .hardness(4.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);
    r.block(&RIG_FRAME)
        .states(|_, s| {
            let f = ("rig_frame", [-1.0, 0.0, 0.0, 0.0]);
            s.texture("rig_frame")
                .model_box_faces([2.0, 0.0, 2.0], [14.0, 16.0, 14.0], [f; 6])
                .collision([2.0, 0.0, 2.0], [14.0, 16.0, 14.0])
                .selection([2.0, 0.0, 2.0], [14.0, 16.0, 14.0])
        })
        .cutout()
        .not_solid()
        .hardness(4.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);

    r.entity_component(&NODDING, 0, 0);
    r.entity(&RIG_BODY)
        .size(0.25, 0.25)
        .kinematic()
        .invulnerable()
        .unpushable()
        .no_egg()
        .attach(&NODDING)
        .model(beam_model())
        .animations("nodding_rig_beam");

    r.entity_component(&RIG_STATE, Rig::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&RIG_STATE, tick_rigs);
    r.machine(&RIG, &RIG_MENU)
        .block(|b| {
            multiblock::controller_block(b, "rig_base", "nodding_rig_front", [0, 0, 0])
                .on_use(fluids::use_bucket)
                .on_broken(|w, c| remove_beam(w, c.pos))
        })
        .attach(&RIG_STATE)
        .attach_with(&TANKS, Tanks::of(&[(OUT, CRUDE_ID, RIG_TANK)]))
        .attach_with(&ENERGY, Energy { stored: 0, capacity: 16_000, max_in: 512, max_out: 0 })
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                status_line(ui, |c| c.menu_component(&RIG_STATE).is_some_and(|s| s.formed != 0));
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&RIG_STATE).unwrap_or_default();
                    if s.known == 0 {
                        out.set("ironworks.rig.unknown", &[]);
                    } else if s.field == 0 {
                        out.set("ironworks.rig.none", &[Arg::Int(RIG_TRICKLE as i64)]);
                    } else if s.drained >= s.field {
                        out.set("ironworks.rig.drained", &[Arg::Int(RIG_TRICKLE as i64)]);
                    } else {
                        out.set("ironworks.rig.field", &[Arg::Int(((s.field - s.drained) / BUCKET_MB) as i64)]);
                    }
                });
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&RIG_STATE).unwrap_or_default();
                    out.set("ironworks.rig.rate", &[Arg::Int(s.rate as i64)]);
                });
                fluids::gauge(ui, 0);
                energy_bar(ui);
                ui.player_inventory(true);
            });
        });
}

fn energy_bar(ui: &mut Ui) {
    ui.text_bind(|c, out| {
        let e = c.menu_component(&ENERGY).unwrap_or_default();
        out.set("ironworks.energy", &[Arg::Int(e.stored), Arg::Int(e.capacity)]);
    });
    ui.progress_bind("ironworks_energy", S::default().size(80.0, 8.0), |c| {
        c.menu_component(&ENERGY).map_or(0.0, |e| if e.capacity > 0 { e.stored as f32 / e.capacity as f32 } else { 0.0 })
    });
}

fn tick_rigs(b: &mut SystemBatch<Rig>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) else { continue };
        if s.known == 0 {
            s.field = field(w.seed(), pos[0].div_euclid(16), pos[2].div_euclid(16));
            s.known = 1;
        }
        s.formed = multiblock::formed_now(&w, KIND, id, pos, ticks) as u32;
        if s.formed == 0 {
            s.pumping = 0;
            s.rate = 0;
            remove_beam(&w, pos);
            set_lit(&w, pos, false);
            continue;
        }
        let per_tick = if s.drained < s.field { RIG_PUMP } else { RIG_TRICKLE };
        let room = w.component(id, &TANKS).map_or(0, |t| t.cap[0].saturating_sub(t.amount[0]));
        let power = w.energy(id).map_or(0, |e| e.stored);
        let n = ticks.min((power / RIG_EU) as u32).min(room / per_tick);
        if n > 0 {
            let mut got = per_tick * n;
            if s.drained < s.field {
                got = got.min(s.field - s.drained).max(RIG_TRICKLE * n);
                s.drained = (s.drained + got).min(s.field);
            }
            if let Some(e) = w.energy_mut(id) {
                e.stored -= RIG_EU * n as i64;
            }
            fluids::insert_out(&w, id, CRUDE_ID, got);
        }
        s.pumping = (n > 0) as u32;
        s.rate = if n > 0 { per_tick } else { 0 };
        set_lit(&w, pos, n > 0);

        // The beam: there while formed, nodding while it pumps.
        let mut beams = bodies(&w, pos, front);
        if beams.is_empty() {
            let at = pivot(pos, front);
            beams.push(w.spawn(&RIG_BODY, at));
        }
        for body in beams {
            multiblock::face_body(&w, body, front);
            let Some(now) = w.component_mut(body, &NODDING) else { continue };
            if *now != s.pumping + 1 {
                *now = s.pumping + 1;
                w.play_animation(body, if s.pumping != 0 { "nod" } else { "" }, true);
            }
        }
        if n > 0 && ticks == 1 && w.time() % 40 == 0 {
            w.spawn_particles(&Particle::named("core:smoke"), [pos[0] as f64 + 0.5, pos[1] as f64 + 1.1, pos[2] as f64 + 0.5])
                .count(2)
                .spread(0.1)
                .speed(0.02);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Oil still and diesel generator

/// A machine block facing the player, its front showing whether it runs.
fn machine_block<'r>(b: BlockBuilder<'r>, name: &'static str) -> BlockBuilder<'r> {
    b.facing(Facings::HORIZONTAL, Toward::Player)
        .prop("running", ["false", "true"])
        .states(move |p, s| {
            let side: &'static str = Box::leak(format!("{name}_side").into_boxed_str());
            let top: &'static str = Box::leak(format!("{name}_top").into_boxed_str());
            let front: &'static str = Box::leak(
                if p.is("running", "true") { format!("{name}_front_running") } else { format!("{name}_front") }.into_boxed_str(),
            );
            let mut f = [side; 6];
            f[Dir::Up.face() as usize] = top;
            f[p.facing().face() as usize] = front;
            s.faces(f)
        })
        .hardness(3.5)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(fluids::use_bucket)
        .tab(&TAB)
}

fn set_running(w: &World, pos: [i32; 3], on: bool) {
    let want = if on { "true" } else { "false" };
    if w.prop(pos, "running") != Some(want) {
        w.set_prop(pos, "running", want);
    }
}

fn still(r: &mut Registry) {
    r.item(&BITUMEN).texture("bitumen").tab(&TAB);
    r.block(&ASPHALT).texture("asphalt").hardness(1.5).mineable("pickaxe").sound_group("base:block.stone").tab(&TAB);
    r.entity_component(&STILL_STATE, Still::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&STILL_STATE, tick_stills);
    r.machine(&STILL, &STILL_MENU)
        .block(|b| machine_block(b, "oil_still"))
        .group("output", Slots::single().output())
        .attach(&STILL_STATE)
        .attach_with(&TANKS, Tanks::of(&[(IN, CRUDE_ID, 8 * BUCKET_MB), (OUT, DIESEL_ID, 8 * BUCKET_MB)]))
        .attach_with(&ENERGY, Energy { stored: 0, capacity: 16_000, max_in: 512, max_out: 0 })
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                fluids::gauge(ui, 0);
                fluids::gauge(ui, 1);
                ui.row(S::row().gap(6.0), |ui| {
                    ui.spacer();
                    ui.recipe_arrow_bind(|c| c.menu_component(&STILL_STATE).map_or(0.0, |s| ratio(s.to_bitumen, CRUDE_PER_BITUMEN)));
                    ui.group("output");
                    ui.spacer();
                });
                energy_bar(ui);
                ui.player_inventory(true);
            });
        });
}

fn tick_stills(b: &mut SystemBatch<Still>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let t = w.component(id, &TANKS).copied().unwrap_or_default();
        let crude = t.amount[0];
        let room = t.cap[1].saturating_sub(t.amount[1]);
        let power = w.energy(id).map_or(0, |e| e.stored);
        let out = w.inventory(id).group("output");
        let bitumen = ItemStack::new(BITUMEN.id(), 1);
        let n = if fits(out.get(0), bitumen) {
            ticks.min(crude / STILL_CRUDE).min(room / STILL_DIESEL).min((power / STILL_EU) as u32)
        } else {
            0
        };
        if n > 0 {
            if let Some(t) = w.component_mut(id, &TANKS) {
                t.amount[0] -= STILL_CRUDE * n;
                t.amount[1] += STILL_DIESEL * n;
            }
            if let Some(e) = w.energy_mut(id) {
                e.stored -= STILL_EU * n as i64;
            }
            s.to_bitumen += STILL_CRUDE * n;
            if s.to_bitumen >= CRUDE_PER_BITUMEN {
                s.to_bitumen -= CRUDE_PER_BITUMEN;
                out.set(0, put(out.get(0), bitumen));
            }
            if ticks == 1 && w.time() % 10 == 0 {
                w.spawn_particles(&Particle::named("core:poof"), [pos[0] as f64 + 0.5, pos[1] as f64 + 1.05, pos[2] as f64 + 0.5])
                    .count(1)
                    .spread(0.12)
                    .speed(0.03);
            }
        }
        s.running = (n > 0) as u32;
        set_running(&w, pos, n > 0);
    }
}

fn generator(r: &mut Registry) {
    r.entity_component(&GEN_STATE, Generator::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&GEN_STATE, tick_generators);
    r.machine(&GENERATOR, &GENERATOR_MENU)
        .block(|b| machine_block(b, "diesel_generator"))
        .attach(&GEN_STATE)
        .attach_with(&TANKS, Tanks::of(&[(IN, DIESEL_ID, 8 * BUCKET_MB)]))
        .attach_with(&ENERGY, Energy { stored: 0, capacity: 40_000, max_in: 0, max_out: 1_024 })
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                fluids::gauge(ui, 0);
                energy_bar(ui);
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&GEN_STATE).unwrap_or_default();
                    out.set("ironworks.engine.status", &[Arg::Int(s.power as i64)]);
                });
                ui.player_inventory(true);
            });
        });
}

fn tick_generators(b: &mut SystemBatch<Generator>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let diesel = w.component(id, &TANKS).map_or(0, |t| t.amount[0]);
        let room = w.energy(id).map_or(0, |e| e.capacity - e.stored).max(0);
        let n = ticks.min(diesel / GEN_DIESEL).min((room / GEN_EU) as u32);
        if n > 0 {
            if let Some(t) = w.component_mut(id, &TANKS) {
                t.amount[0] -= GEN_DIESEL * n;
            }
            if let Some(e) = w.energy_mut(id) {
                e.stored = (e.stored + GEN_EU * n as i64).min(e.capacity);
            }
            if ticks == 1 && w.time() % 4 == 0 {
                w.spawn_particles(&Particle::named("core:smoke"), [pos[0] as f64 + 0.5, pos[1] as f64 + 1.05, pos[2] as f64 + 0.5])
                    .count(1)
                    .spread(0.08)
                    .speed(0.05);
            }
        }
        s.running = (n > 0) as u32;
        s.power = if n > 0 && ticks > 0 { (GEN_EU * n as i64 / ticks as i64) as u32 } else { 0 };
        set_running(&w, pos, n > 0);
    }
}

pub fn register(r: &mut Registry) {
    r.decorate(seep).dimension(&base_api::OVERWORLD);
    rig(r);
    still(r);
    generator(r);
}
