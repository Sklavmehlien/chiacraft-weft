//! Power from moving water, two ways:
//!
//! - The **water turbine** is for a tall waterfall with little water: it reads the falling water
//!   standing on top of it, and the taller that column, the more it makes.
//! - The **water wheel generator** is for a lot of slow water: an axle runs out of its back with
//!   water wheels on it, each turning in a 5 x 5 disk of moving water. The more moving water around
//!   a wheel, the faster it spins and the more power it gives. The iron generator drives up to 2
//!   wheels, the steel one up to 5.
//!
//! Still (source) water pushes nothing; only flowing and falling water counts.

use weft_sdk::*;

use crate::TAB;

pub static TURBINE: Block = Block::named("water_turbine");
pub static WHEEL_GENERATOR: Block = Block::named("wheel_generator");
pub static STEEL_WHEEL_GENERATOR: Block = Block::named("steel_wheel_generator");
pub static AXLE: Block = Block::named("axle");
pub static WATER_WHEEL: Block = Block::named("water_wheel");
/// The big spinning wheel drawn around a water wheel block: a model, not blocks.
static WHEEL_BODY: Entity = Entity::named("water_wheel_body");
static WATER: Block = Block::named("base:water");
static TURBINE_MENU: Menu = Menu::named("water_turbine");
static WHEEL_MENU: Menu = Menu::named("wheel_generator");

/// Energy per block of falling water above a turbine, and the tallest column that counts.
const TURBINE_PER_BLOCK: u32 = 2;
const TURBINE_MAX_HEAD: u32 = 32;
/// Energy per moving water block around a wheel.
const WHEEL_PER_WATER: u32 = 1;
/// How far the axle may reach from the generator.
const AXLE_REACH: i32 = 16;
/// How often (ticks) the water is looked at again.
const SURVEY_EVERY: u64 = 20;

value! {
    #[derive(Default)]
    pub struct Turbine { pub head: u32, pub power: u32 }
}
value! {
    #[derive(Default)]
    pub struct WheelGen { pub wheels: u32, pub max_wheels: u32, pub water: u32, pub power: u32 }
}
static TURBINE_STATE: Component<Turbine> = Component::named("ironworks:turbine");
static WHEEL_STATE: Component<WheelGen> = Component::named("ironworks:wheel_generator");
/// A wheel body's spin: 0 still, 1 slow, 2 turning, 3 fast.
static SPIN: Component<u32> = Component::named("ironworks:spin");

pub fn register(r: &mut Registry) {
    axle_and_wheel(r);
    turbine(r);
    wheel_generators(r);
}

// ---------------------------------------------------------------------------------------------
// Water

/// How much `state` pushes: 1 for flowing or falling water, 0 for anything else.
fn moving_water(state: u32) -> bool {
    WATER.is(state) && state != WATER.id()
}

/// Falling water (a waterfall's column), as opposed to water spreading on the ground.
fn falling_water(state: u32) -> bool {
    WATER.is(state) && state.wrapping_sub(WATER.id()) >= 8
}

fn at(p: [i32; 3]) -> [f64; 3] {
    [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5]
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn energy_bar(ui: &mut Ui) {
    ui.text_bind(|c, out| {
        let e = c.menu_component(&ENERGY).unwrap_or_default();
        out.set("ironworks.energy", &[Arg::Int(e.stored), Arg::Int(e.capacity)]);
    });
    ui.progress_bind("ironworks_energy", S::default().size(80.0, 8.0), |c| {
        c.menu_component(&ENERGY)
            .map_or(0.0, |e| if e.capacity > 0 { e.stored as f32 / e.capacity as f32 } else { 0.0 })
    });
}

/// Adds `power` per tick for `ticks` ticks, as far as there is room.
fn charge(w: &World, id: u64, power: u32, ticks: u32) {
    if let Some(e) = w.energy_mut(id) {
        e.stored = (e.stored + power as i64 * ticks as i64).min(e.capacity);
    }
}

// ---------------------------------------------------------------------------------------------
// Turbine

fn turbine(r: &mut Registry) {
    r.entity_component(&TURBINE_STATE, Turbine::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&TURBINE_STATE, tick_turbines);
    r.machine(&TURBINE, &TURBINE_MENU)
        .block(|b| {
            b.prop("spinning", ["false", "true"])
                .states(|p, s| {
                    let top = if p.is("spinning", "true") { "water_turbine_top_spin" } else { "water_turbine_top" };
                    s.textures(top, "water_turbine_side", "water_turbine_bottom")
                })
                .hardness(3.5)
                .mineable("pickaxe")
                .needs_tool(0)
                .tab(&TAB)
        })
        .attach(&TURBINE_STATE)
        .attach_with(&ENERGY, Energy { stored: 0, capacity: 8_000, max_in: 0, max_out: 256 })
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                energy_bar(ui);
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&TURBINE_STATE).unwrap_or_default();
                    out.set("ironworks.turbine.status", &[Arg::Int(s.head as i64), Arg::Int(s.power as i64)]);
                });
                ui.player_inventory(true);
            });
        });
}

/// Blocks of falling water standing on top of the turbine at `pos`.
fn head_above(w: &World, pos: [i32; 3]) -> u32 {
    let mut head = 0;
    while head < TURBINE_MAX_HEAD {
        match w.get_loaded(add(pos, [0, head as i32 + 1, 0])) {
            Some(s) if falling_water(s) => head += 1,
            _ => break,
        }
    }
    head
}

fn tick_turbines(b: &mut SystemBatch<Turbine>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        if ticks > 1 || (w.time() + id) % SURVEY_EVERY == 0 {
            s.head = head_above(&w, pos);
            s.power = s.head * TURBINE_PER_BLOCK;
            let want = if s.power > 0 { "true" } else { "false" };
            if w.prop(pos, "spinning") != Some(want) {
                w.set_prop(pos, "spinning", want);
            }
        }
        if s.power > 0 {
            charge(&w, id, s.power, ticks);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Axle, wheel and the wheel's body

fn axis_of(w: &World, pos: [i32; 3]) -> Option<&'static str> {
    w.prop(pos, "axis")
}

/// An axle or wheel lies along the way the player looks when placing it.
fn place_along(place: &Place, p: &mut Props) {
    p.set("axis", if place.horizontal() % 2 == 1 { "x" } else { "z" });
}

fn rod(axis_x: bool, thick: f32) -> ([f32; 3], [f32; 3]) {
    let (lo, hi) = (8.0 - thick, 8.0 + thick);
    if axis_x { ([0.0, lo, lo], [16.0, hi, hi]) } else { ([lo, lo, 0.0], [hi, hi, 16.0]) }
}

fn axle_and_wheel(r: &mut Registry) {
    r.block(&AXLE)
        .prop("axis", ["x", "z"])
        .placement(place_along)
        .states(|p, s| {
            let (lo, hi) = rod(p.is("axis", "x"), 1.5);
            s.texture("axle").model_box(lo, hi).collision(lo, hi)
        })
        .hardness(1.5)
        .mineable("axe")
        .tab(&TAB);

    // The hub sits on the axle; the wheel itself is a body around it, turned to the axle.
    r.block(&WATER_WHEEL)
        .prop("axis", ["x", "z"])
        .placement(place_along)
        .states(|p, s| {
            let x = p.is("axis", "x");
            let (lo, hi) = rod(x, 1.5);
            let hub = ([4.0; 3], [12.0; 3]);
            s.texture("water_wheel_hub")
                .model_box(lo, hi)
                .model_box(hub.0, hub.1)
                .collision(hub.0, hub.1)
        })
        .hardness(2.0)
        .mineable("axe")
        .on_placed(|w, change| spawn_body(w, change.pos))
        .on_broken(|w, change| remove_body(w, change.pos))
        .tab(&TAB);

    r.entity_component(&SPIN, 0, component_flags::SAVE);
    r.entity(&WHEEL_BODY)
        .size(0.25, 0.25)
        .kinematic()
        .invulnerable()
        .unpushable()
        .no_egg()
        .attach(&SPIN)
        .model(wheel_model())
        .animations("water_wheel_body");
}

/// A wooden wheel five blocks across: a rim of eight boards, four spokes through the middle and a
/// paddle at the end of each spoke, all turning about the model's z axis (the axle).
fn wheel_model() -> Model {
    use std::f32::consts::{FRAC_PI_4, FRAC_PI_8};
    let mut parts = vec![Part::new("wheel", [0.0, 0.0, 0.0])];
    for k in 0..4 {
        parts.push(
            Part::new(&format!("spoke{k}"), [0.0, 0.0, 0.0])
                .rotation(0.0, 0.0, k as f32 * FRAC_PI_4)
                .cube([-36.0, -1.5, -1.5], [72.0, 3.0, 3.0], [0.0, 0.0])
                .cube([30.0, -1.0, -7.0], [8.0, 2.0, 14.0], [0.0, 0.0])
                .cube([-38.0, -1.0, -7.0], [8.0, 2.0, 14.0], [0.0, 0.0])
                .child_of(0),
        );
    }
    for k in 0..8 {
        parts.push(
            Part::new(&format!("rim{k}"), [0.0, 0.0, 0.0])
                .rotation(0.0, 0.0, k as f32 * FRAC_PI_4 + FRAC_PI_8)
                .cube([-15.0, 33.0, -2.0], [30.0, 4.0, 4.0], [0.0, 0.0])
                .child_of(0),
        );
    }
    Model::from(parts).uv(256, 256)
}

fn spawn_body(w: &World, pos: [i32; 3]) {
    let id = w.spawn(&WHEEL_BODY, [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5]);
    if let (Some(mut st), Some(axis)) = (w.entity(id), axis_of(w, pos)) {
        // The model's axle is its z axis; turned a quarter it lies along x.
        st.yaw = if axis == "x" { std::f32::consts::FRAC_PI_2 } else { 0.0 };
        w.set_entity(id, &st);
    }
}

fn remove_body(w: &World, pos: [i32; 3]) {
    for id in w.near(at(pos), 0.75, Some(&WHEEL_BODY)) {
        w.remove(id);
    }
}

/// Sets how fast the wheel at `pos` turns, from the water around it.
fn spin(w: &World, pos: [i32; 3], water: u32) {
    let speed = match water {
        0 => 0,
        1..=7 => 1,
        8..=15 => 2,
        _ => 3,
    };
    for id in w.near(at(pos), 0.75, Some(&WHEEL_BODY)) {
        let Some(now) = w.component_mut(id, &SPIN) else { continue };
        if *now == speed {
            continue;
        }
        *now = speed;
        match speed {
            0 => w.play_animation(id, "", false),
            1 => w.play_animation(id, "spin_slow", true),
            2 => w.play_animation(id, "spin", true),
            _ => w.play_animation(id, "spin_fast", true),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Wheel generators

fn wheel_generators(r: &mut Registry) {
    r.entity_component(&WHEEL_STATE, WheelGen::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&WHEEL_STATE, tick_wheel_generators);
    for (block, side, max) in [(&WHEEL_GENERATOR, "wheel_generator", 2u32), (&STEEL_WHEEL_GENERATOR, "steel_wheel_generator", 5u32)] {
        let back = format!("{side}_back");
        let back_running = format!("{side}_back_running");
        r.machine(block, &WHEEL_MENU)
            .block(move |b| {
                b.facing(Facings::HORIZONTAL, Toward::Player)
                    // Only for the picture: the shaft turns in the back face while it makes power.
                    .prop("running", ["false", "true"])
                    .states(move |p, s| {
                        let mut f = [side; 6];
                        f[p.facing().opposite().face() as usize] =
                            if p.is("running", "true") { back_running.as_str() } else { back.as_str() };
                        s.faces(f)
                    })
                    .hardness(3.5)
                    .mineable("pickaxe")
                    .needs_tool(0)
                    .tab(&TAB)
            })
            .attach_with(&WHEEL_STATE, WheelGen { max_wheels: max, ..WheelGen::default() })
            .attach_with(&ENERGY, Energy { stored: 0, capacity: 20_000, max_in: 0, max_out: 512 })
            .screen(|ui| {
                ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                    ui.title();
                    energy_bar(ui);
                    ui.text_bind(|c, out| {
                        let s = c.menu_component(&WHEEL_STATE).unwrap_or_default();
                        out.set(
                            "ironworks.wheel.status",
                            &[Arg::Int(s.wheels as i64), Arg::Int(s.max_wheels as i64), Arg::Int(s.water as i64), Arg::Int(s.power as i64)],
                        );
                    });
                    ui.player_inventory(true);
                });
            });
    }
}

/// Follows the axle out of the generator's back: the wheels on it (up to `max`) and the moving
/// water around each, setting each wheel spinning to match.
fn survey(w: &World, pos: [i32; 3], max: u32) -> (u32, u32) {
    let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) else { return (0, 0) };
    let step = front.opposite().offset();
    let axis = if step[0] != 0 { "x" } else { "z" };
    let (mut wheels, mut water) = (0, 0);
    let mut p = pos;
    for _ in 0..AXLE_REACH {
        p = add(p, step);
        let Some(state) = w.get_loaded(p) else { break };
        let on_axle = (AXLE.is(state) || WATER_WHEEL.is(state)) && axis_of(w, p) == Some(axis);
        if !on_axle {
            break;
        }
        if WATER_WHEEL.is(state) {
            if wheels >= max {
                spin(w, p, 0);
                continue;
            }
            wheels += 1;
            let around = water_around(w, p, axis == "x");
            water += around;
            spin(w, p, around);
        }
    }
    (wheels, water)
}

/// Moving water in the 5 x 5 disk across the axle at `hub` (the hub itself left out).
fn water_around(w: &World, hub: [i32; 3], axis_x: bool) -> u32 {
    let mut n = 0;
    for a in -2..=2 {
        for b in -2..=2 {
            if (a == 0 && b == 0) || (a * a + b * b > 6) {
                continue;
            }
            let p = if axis_x { add(hub, [0, a, b]) } else { add(hub, [b, a, 0]) };
            if w.get_loaded(p).is_some_and(moving_water) {
                n += 1;
            }
        }
    }
    n
}

fn tick_wheel_generators(b: &mut SystemBatch<WheelGen>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        if ticks > 1 || (w.time() + id) % SURVEY_EVERY == 0 {
            let (wheels, water) = survey(&w, st.block_pos(), s.max_wheels.max(1));
            s.wheels = wheels;
            s.water = water;
            s.power = water * WHEEL_PER_WATER;
            let want = if s.power > 0 { "true" } else { "false" };
            let pos = st.block_pos();
            if w.prop(pos, "running") != Some(want) {
                w.set_prop(pos, "running", want);
            }
        }
        if s.power > 0 {
            charge(&w, id, s.power, ticks);
        }
    }
}
