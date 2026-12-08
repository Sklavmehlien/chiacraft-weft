//! The Bessemer converter: a pear-shaped iron vessel on trunnions that turns molten iron into
//! molten steel by blowing air through it. No fuel: the air burns the carbon out of the iron, and
//! that keeps it hot.
//!
//! - **Charging**: a pouring spout on a foundry's wall, right above the converter, pours the
//!   foundry's molten iron into it (use the spout to start pouring, as for a casting table).
//! - **Blowing**: full (9 ingots' worth), or 3 seconds after the iron stopped coming, it blows for
//!   30 seconds in a roaring fountain of sparks, leaving a lump of slag.
//! - **Pouring**: then it tips forward and pours the steel into what stands in front of it: a
//!   casting table (with a stencil) or any block of a formed foundry. It waits, tipped, until all
//!   the steel is out, then rights itself for the next charge.

use weft_sdk::*;

use crate::multiblock::{fits, put, ratio};
use crate::{SLAG, TAB, casting, foundry};

pub static CONVERTER: Block = Block::named("bessemer_converter");
static CONVERTER_MENU: Menu = Menu::named("bessemer_converter");
static PEAR: Entity = Entity::named("bessemer_pear");
static SPARK: Particle = Particle::named("bessemer_spark");
static ROAR: Sound = Sound::named("bessemer.roar");

/// Iron it holds; how long (ticks) it blows; how long the iron must have stopped coming before
/// it blows a partial charge; steel poured per tick.
pub const CHARGE_MB: u32 = 900;
const BLOW_TICKS: u32 = 600;
const SETTLE_TICKS: u32 = 60;
const POUR_MB: u32 = 15;
/// Ticks the vessel takes to tip over before the steel runs, and to right itself after.
const TIP_TICKS: u32 = 30;
const IRON: usize = 0;
const STEEL: usize = 4;

/// What the converter is doing.
pub const IDLE: u32 = 0;
pub const BLOWING: u32 = 1;
pub const POURING: u32 = 2;
pub const RIGHTING: u32 = 3;

value! {
    #[derive(Default)]
    pub struct Converter { pub phase: u32, pub iron: u32, pub steel: u32, pub timer: u32, pub since: u32 }
}
pub static CONVERTER_STATE: Component<Converter> = Component::named("ironworks:bessemer");
/// The animation the pear plays (not saved: played again after loading).
static POSE: Component<u32> = Component::named("ironworks:pear_pose");

/// Molten metal the converter `id` takes now: iron, while it is upright and not blowing.
pub fn wants(w: &World, id: u64, metal: usize) -> u32 {
    if metal != IRON {
        return 0;
    }
    w.component(id, &CONVERTER_STATE).filter(|s| s.phase == IDLE).map_or(0, |s| CHARGE_MB.saturating_sub(s.iron))
}

/// `mb` of molten iron poured into the converter `id`.
pub fn charge(w: &World, id: u64, mb: u32) {
    if mb == 0 {
        return;
    }
    if let Some(s) = w.component_mut(id, &CONVERTER_STATE) {
        s.iron += mb;
        s.since = 0;
    }
}

/// The pear, its +z the way it tips: a round-bellied vessel narrowing to the mouth at the top,
/// pins out to the sides on which it turns.
fn pear_model() -> Model {
    // Boxes are relative to the pivot (the pins' axis sits 9 px up). Widths step 6-9-11-9-7-5 so
    // the vessel reads as an egg: a narrow foot, a round belly between the posts (11 wide, clear of
    // the stand's posts at 12), a tapering shoulder and neck, the mouth set a pixel forward.
    let parts = vec![Part::new("pear", [0.0, 9.0, 0.0])
        .cube([-3.0, 1.0, -3.0], [6.0, 2.0, 6.0], [0.0, 40.0])
        .cube([-4.5, 3.0, -4.5], [9.0, 3.0, 9.0], [0.0, 16.0])
        .cube([-5.5, 6.0, -5.5], [11.0, 5.0, 11.0], [0.0, 0.0])
        .cube([-4.5, 11.0, -4.5], [9.0, 3.0, 9.0], [0.0, 28.0])
        .cube([-3.5, 14.0, -3.5], [7.0, 2.0, 7.0], [24.0, 40.0])
        .cube([-2.5, 16.0, -1.5], [5.0, 2.0, 5.0], [0.0, 50.0])
        // The trunnion pins it turns on, resting on the stand's posts.
        .cube([-8.0, 7.5, -1.5], [16.0, 3.0, 3.0], [22.0, 50.0])];
    Model::from(parts).uv(64, 64)
}

fn pear_at(pos: [i32; 3]) -> [f64; 3] {
    [pos[0] as f64 + 0.5, pos[1] as f64, pos[2] as f64 + 0.5]
}

fn pears(w: &World, pos: [i32; 3]) -> Vec<u64> {
    w.near(pear_at(pos), 0.5, Some(&PEAR))
}

fn spawn_pear(w: &World, pos: [i32; 3]) -> u64 {
    w.spawn(&PEAR, pear_at(pos))
}

/// The stand: a base plate and two posts carrying the pins, at the sides across the way it tips.
fn stand_model<'s>(p: &Props, s: State<'s>) -> State<'s> {
    let f = ("bessemer_stand", [-1.0, 0.0, 0.0, 0.0]);
    let across_x = matches!(p.facing(), Dir::North | Dir::South);
    let mut s = s.texture("bessemer_stand").model_box_faces([0.0, 0.0, 0.0], [16.0, 2.0, 16.0], [f; 6]);
    for side in [0.0, 14.0] {
        let (lo, hi) = if across_x { ([side, 2.0, 6.0], [side + 2.0, 17.0, 10.0]) } else { ([6.0, 2.0, side], [10.0, 17.0, side + 2.0]) };
        s = s.model_box_faces(lo, hi, [f; 6]);
    }
    let s = if p.is("lit", "true") { s.light_rgb(15, 9, 4) } else { s };
    s.collision([0.0; 3], [16.0, 16.0, 16.0]).selection([0.0; 3], [16.0, 16.0, 16.0])
}

pub fn register(r: &mut Registry) {
    r.particle(&SPARK)
        .textures(&["build_pixel"])
        .life(0.5, 1.2)
        .size(0.05, 0.14)
        .gravity(1.4)
        .drag(0.97)
        .color(0xFFFFF0B0, 0xFFFF5010)
        .fullbright()
        .shrinking();
    r.sound(&ROAR).files(&["bessemer/roar"]).category(&sound_categories::BLOCKS);

    r.entity_component(&POSE, 0, 0);
    r.entity(&PEAR)
        .size(0.25, 0.25)
        .kinematic()
        .invulnerable()
        .unpushable()
        .no_egg()
        .attach(&POSE)
        .model(pear_model())
        .animations("bessemer_pear");

    r.entity_component(&CONVERTER_STATE, Converter::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&CONVERTER_STATE, tick_converters);
    r.machine(&CONVERTER, &CONVERTER_MENU)
        .block(|b| {
            b.facing(Facings::HORIZONTAL, Toward::Player)
                .prop("lit", ["false", "true"])
                .states(stand_model)
                .not_solid()
                .hardness(4.0)
                .mineable("pickaxe")
                .needs_tool(0)
                .on_placed(|w, c| {
                    spawn_pear(w, c.pos);
                })
                .on_broken(|w, c| {
                    for id in pears(w, c.pos) {
                        w.remove(id);
                    }
                })
                .tab(&TAB)
        })
        .group("slag", Slots::single().output())
        .attach(&CONVERTER_STATE)
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&CONVERTER_STATE).unwrap_or_default();
                    match s.phase {
                        BLOWING => out.set("ironworks.bessemer.blowing", &[Arg::Int(s.iron as i64), Arg::Int((s.timer / 20) as i64)]),
                        POURING | RIGHTING => out.set("ironworks.bessemer.pouring", &[Arg::Int(s.steel as i64)]),
                        _ => out.set("ironworks.bessemer.idle", &[Arg::Int(s.iron as i64), Arg::Int(CHARGE_MB as i64)]),
                    }
                });
                ui.row(S::row().gap(6.0), |ui| {
                    ui.spacer();
                    ui.recipe_arrow_bind(|c| {
                        c.menu_component(&CONVERTER_STATE)
                            .map_or(0.0, |s| if s.phase == BLOWING { 1.0 - ratio(s.timer, BLOW_TICKS) } else { 0.0 })
                    });
                    ui.group("slag");
                    ui.spacer();
                });
                ui.player_inventory(true);
            });
        });
}

/// Where the tipped mouth pours: the block in front.
fn target(w: &World, pos: [i32; 3], front: Dir) -> (u64, bool) {
    let o = front.offset();
    let p = [pos[0] + o[0], pos[1], pos[2] + o[2]];
    if casting::TABLE.is(w.get(p)) {
        return (w.block_entity(p), true);
    }
    (foundry::foundry_at(w, p), false)
}

fn tick_converters(b: &mut SystemBatch<Converter>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) else { continue };
        let mut left = ticks;
        while left > 0 {
            match s.phase {
                BLOWING => {
                    let n = left.min(s.timer);
                    s.timer -= n;
                    left -= n;
                    if s.timer == 0 {
                        // Done: the iron is steel, and the slag comes off.
                        s.steel = s.iron;
                        s.iron = 0;
                        let slag = w.inventory(id).group("slag");
                        let lump = ItemStack::new(SLAG.id(), 1);
                        if fits(slag.get(0), lump) {
                            slag.set(0, put(slag.get(0), lump));
                        }
                        s.phase = POURING;
                        s.timer = TIP_TICKS;
                    }
                }
                POURING => {
                    // Tipping over first, then the steel runs while something takes it.
                    let tip = left.min(s.timer);
                    s.timer -= tip;
                    left -= tip;
                    if s.timer > 0 || left == 0 && tip > 0 {
                        continue;
                    }
                    let (into, table) = target(&w, pos, front);
                    let mb = (POUR_MB * left).min(s.steel);
                    let n = match (into, table) {
                        (0, _) => 0,
                        (t, true) => casting::cast_into(&w, t, STEEL, mb),
                        (f, false) => foundry::fill(&w, f, STEEL, mb),
                    };
                    s.steel -= n;
                    if n > 0 && ticks == 1 {
                        pour_stream(&w, pos, front);
                    }
                    left = 0;
                    if s.steel == 0 {
                        s.phase = RIGHTING;
                        s.timer = TIP_TICKS;
                    }
                }
                RIGHTING => {
                    let n = left.min(s.timer);
                    s.timer -= n;
                    left -= n;
                    if s.timer == 0 {
                        s.phase = IDLE;
                    }
                }
                _ => {
                    s.since = s.since.saturating_add(left);
                    left = 0;
                    if s.iron >= CHARGE_MB || (s.iron > 0 && s.since >= SETTLE_TICKS) {
                        s.phase = BLOWING;
                        s.timer = BLOW_TICKS;
                    }
                }
            }
        }
        let blowing = s.phase == BLOWING;
        let want = if blowing { "true" } else { "false" };
        if w.prop(pos, "lit") != Some(want) {
            w.set_prop(pos, "lit", want);
        }
        if blowing && ticks == 1 {
            fountain(&w, pos, w.time());
        }

        // The pear: there, and posed for what the converter does.
        let mut bodies = pears(&w, pos);
        if bodies.is_empty() {
            bodies.push(spawn_pear(&w, pos));
        }
        let pose = match s.phase {
            BLOWING => 1,
            POURING => 2,
            RIGHTING => 3,
            _ => 4,
        };
        for body in bodies {
            crate::multiblock::face_body(&w, body, front);
            let Some(now) = w.component_mut(body, &POSE) else { continue };
            if *now != pose {
                // After loading (pose 0) an upright pear needs no animation.
                let fresh = *now == 0;
                *now = pose;
                match pose {
                    1 => w.play_animation(body, "blow", true),
                    2 => w.play_animation(body, if fresh { "tipped" } else { "tip" }, false),
                    3 => w.play_animation(body, "right", false),
                    _ => w.play_animation(body, "", false),
                }
            }
        }
    }
}

/// The mouth of the upright pear.
fn mouth(pos: [i32; 3]) -> [f64; 3] {
    [pos[0] as f64 + 0.5, pos[1] as f64 + 1.55, pos[2] as f64 + 0.5]
}

/// A blowing converter: sparks shooting out of the mouth, flame and smoke, a roar.
fn fountain(w: &World, pos: [i32; 3], time: u64) {
    let m = mouth(pos);
    w.spawn_particles(&SPARK, m).count(6).spread(0.15).speed(0.55);
    if time % 3 == 0 {
        w.spawn_particles(&Particle::named("core:crit"), m).count(3).spread(0.2).speed(0.35);
    }
    if time % 8 == 0 {
        w.spawn_particles(&Particle::named("core:smoke"), [m[0], m[1] + 0.5, m[2]]).count(2).spread(0.2).speed(0.06);
    }
    if time % 30 == 0 {
        w.play_sound(&ROAR, m, 0.7);
    }
}

/// Steel running out of the tipped mouth into the block in front.
fn pour_stream(w: &World, pos: [i32; 3], front: Dir) {
    let o = front.offset();
    let lip = [pos[0] as f64 + 0.5 + o[0] as f64 * 0.95, pos[1] as f64 + 0.95, pos[2] as f64 + 0.5 + o[2] as f64 * 0.95];
    w.spawn_particles(&SPARK, lip).count(2).spread(0.05).speed(0.05);
}
