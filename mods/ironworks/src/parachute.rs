//! The parachute: a canvas pack worn in the chest slot. Falling more than a couple of blocks, it
//! opens by itself: a striped canopy above, a slow descent and no fall damage on landing. Look
//! where to go and it glides there. Sneak to cut it away; it packs itself again on landing.
//!
//! With the steam fist in launch mode, using it while the canopy is open blasts you forward and
//! up: launch from the ground, glide, blast, glide on.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use weft_sdk::*;

use crate::TAB;

pub static PARACHUTE: Item = Item::named("parachute");
static CANOPY: Entity = Entity::named("parachute_canopy");
/// Server to client: your canopy opened (1) or closed (0), or a steam fist blast (2).
static GLIDE: Channel<u32> = Channel::named("parachute_glide");
static OPEN_SOUND: Sound = Sound::named("base:block.cloth.place");

/// Blocks fallen before it opens.
const OPEN_FALL: f32 = 2.0;
/// Glide: the speed it settles at ahead (blocks a second) and the fastest it sinks.
const GLIDE_SPEED: f64 = 7.0;
const SINK: f64 = 2.2;
/// How quickly (per second) it turns to where you look, and how quickly extra speed (a blast)
/// bleeds off.
const TURN: f64 = 2.5;
const SETTLE: f64 = 0.5;
/// Canopy above the feet, blocks.
const CANOPY_UP: f64 = 3.4;
/// Ticks after the canopy closes that a landing still does no harm.
const GRACE: u64 = 20;
/// The steam fist's blast while gliding: forward and up (blocks a second), steam, ticks between.
const BLAST_AHEAD: f64 = 12.0;
const BLAST_UP: f64 = 6.0;
pub const BLAST_COST: u32 = 100;
const BLAST_TICKS: u64 = 12;

#[derive(Clone, Copy)]
struct Open {
    canopy: u64,
}

#[derive(Default)]
struct State {
    open: HashMap<u64, Open>,
    /// When each player's canopy last closed, and their last blast.
    closed: HashMap<u64, u64>,
    blast: HashMap<u64, u64>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// Client: the local player's canopy is open.
static GLIDING: AtomicBool = AtomicBool::new(false);
/// Client: a blast to add on the next frame.
static BLASTED: AtomicBool = AtomicBool::new(false);

fn state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE.lock().unwrap().get_or_insert_with(State::default))
}

pub fn register(r: &mut Registry) {
    r.item(&PARACHUTE)
        .texture("parachute")
        .max_stack(1)
        .wearable(&base_api::CHEST, 1.0, "parachute_pack")
        .tab(&TAB);
    r.entity(&CANOPY)
        .size(0.25, 0.25)
        .kinematic()
        .invulnerable()
        .unpushable()
        .no_egg()
        .model(canopy_model());

    r.world_tick(tick);
    // No fall damage under an open canopy, or just after it closed on landing.
    r.modify(&chain::DAMAGE, stage::FINAL, |m| {
        let q = *m.query();
        if q.cause != abi::damage::FALL {
            return;
        }
        let w = m.world();
        let now = w.time();
        if state(|s| s.open.contains_key(&q.entity) || s.closed.get(&q.entity).is_some_and(|&t| now <= t + GRACE)) {
            m.value = 0.0;
        }
    });

    r.client_packet(&GLIDE, |_, v| match v {
        2 => BLASTED.store(true, Ordering::Relaxed),
        on => GLIDING.store(on != 0, Ordering::Relaxed),
    });
    r.client_frame(glide);
}

/// A striped canopy, stepped into a dome, on four cords down to the wearer's shoulders.
fn canopy_model() -> Model {
    let mut parts = vec![
        Part::new("canopy", [0.0, 0.0, 0.0])
            .cube([-24.0, 0.0, -24.0], [48.0, 2.0, 48.0], [0.0, 0.0])
            .cube([-20.0, 2.0, -20.0], [40.0, 2.0, 40.0], [0.0, 50.0])
            .cube([-15.0, 4.0, -15.0], [30.0, 2.0, 30.0], [0.0, 92.0])
            .cube([-8.0, 6.0, -8.0], [16.0, 2.0, 16.0], [160.0, 50.0]),
    ];
    // Each cord hangs from the canopy's edge and leans in toward the wearer.
    // Rotations in radians (`Part::rotation`); boxes relative to the pivot on the edge.
    let lean = 38f32.to_radians();
    for (x, z, rx, rz) in [(22.0, 0.0, 0.0, -lean), (-22.0, 0.0, 0.0, lean), (0.0, 22.0, lean, 0.0), (0.0, -22.0, -lean, 0.0)] {
        parts.push(
            Part::new(if x > 0.0 { "cord_e" } else if x < 0.0 { "cord_w" } else if z > 0.0 { "cord_s" } else { "cord_n" }, [x, 0.0, z])
                .rotation(rx, 0.0, rz)
                .cube([-0.25, -36.0, -0.25], [0.5, 36.0, 0.5], [192.0, 0.0])
                .child_of(0),
        );
    }
    Model::from(parts).uv(256, 128)
}

fn wearing(w: &World, player: u64) -> bool {
    let Some(worn) = w.inventory(player).find_group(EQUIPMENT_GROUP) else { return false };
    (0..worn.len()).any(|i| {
        let s = worn.get(i);
        !s.is_empty() && s.item == PARACHUTE.id()
    })
}

/// True while `player`'s canopy is open.
pub fn gliding(player: u64) -> bool {
    state(|s| s.open.contains_key(&player))
}

fn tick(w: &World) {
    let now = w.time();
    for player in w.players() {
        let Some(me) = w.entity(player) else { continue };
        let open = state(|s| s.open.get(&player).copied());
        let landed = me.on_ground != 0 || me.in_liquid != 0 || me.flying != 0 || me.health <= 0.0;
        match open {
            None => {
                // (A player's own motion is the client's: the server knows how far it fell.)
                let falling = me.fall > OPEN_FALL;
                if falling && !landed && me.pose != abi::pose::CROUCH && wearing(w, player) {
                    let canopy = w.spawn(&CANOPY, [me.pos[0], me.pos[1] + CANOPY_UP, me.pos[2]]);
                    state(|s| s.open.insert(player, Open { canopy }));
                    w.send(player, &GLIDE, &1);
                    w.play_sound(&OPEN_SOUND, [me.pos[0], me.pos[1] + 2.0, me.pos[2]], 1.0);
                }
            }
            Some(o) => {
                if landed || me.pose == abi::pose::CROUCH || !wearing(w, player) {
                    close(w, player, o, now);
                    continue;
                }
                // The canopy keeps above its wearer.
                if let Some(mut c) = w.entity(o.canopy) {
                    let to = [me.pos[0], me.pos[1] + CANOPY_UP, me.pos[2]];
                    c.vel = [(to[0] - c.pos[0]) * 20.0, (to[1] - c.pos[1]) * 20.0, (to[2] - c.pos[2]) * 20.0];
                    c.yaw = me.yaw;
                    w.set_entity(o.canopy, &c);
                } else {
                    close(w, player, o, now);
                }
            }
        }
    }
    // Wearers who left: their canopies go too.
    let gone: Vec<(u64, Open)> = state(|s| s.open.iter().filter(|(p, _)| w.entity(**p).is_none()).map(|(p, o)| (*p, *o)).collect());
    for (p, o) in gone {
        close(w, p, o, now);
    }
}

fn close(w: &World, player: u64, o: Open, now: u64) {
    w.remove(o.canopy);
    state(|s| {
        s.open.remove(&player);
        s.closed.insert(player, now);
    });
    w.send(player, &GLIDE, &0);
}

/// The steam fist used while gliding: a blast forward and up. False if not gliding, or too soon
/// after the last one.
pub fn blast(w: &World, player: u64) -> bool {
    let now = w.time();
    let ready = state(|s| s.open.contains_key(&player) && s.blast.get(&player).is_none_or(|&t| now >= t + BLAST_TICKS));
    if !ready {
        return false;
    }
    let Some(me) = w.entity(player) else { return false };
    let yaw = me.yaw as f64;
    let (fx, fz) = (-yaw.sin(), -yaw.cos());
    // (A push on a player is held to about a jump: the wearer's client adds the blast itself.)
    w.send(player, &GLIDE, &2);
    w.spawn_particles(&Particle::named("core:poof"), [me.pos[0] - fx, me.pos[1] + 0.8, me.pos[2] - fz]).count(14).spread(0.3).speed(0.2);
    state(|s| s.blast.insert(player, now));
    true
}

/// Client: the glide's own speed over the ground (x, z), blocks a second. Kept here rather than
/// read back, since the game's air drag takes some off every tick.
static GLIDE_V: Mutex<Option<[f64; 2]>> = Mutex::new(None);

/// On the client, every frame the canopy is open: sink slowly, turn toward where you look, and
/// let a blast's extra speed bleed off.
fn glide(c: &Client) {
    let mut kept = GLIDE_V.lock().unwrap();
    if !GLIDING.load(Ordering::Relaxed) {
        *kept = None;
        return;
    }
    let st = c.state();
    let dt = (st.dt as f64).clamp(0.0, 0.1);
    // The client's velocity is in blocks a tick.
    let [rx, vy, rz] = st.vel.map(|v| v * 20.0);
    let [mut vx, mut vz] = kept.unwrap_or([rx, rz]);
    // Stopped against something: start from what is left.
    let (want, real) = ((vx * vx + vz * vz).sqrt(), (rx * rx + rz * rz).sqrt());
    if want > 1.0 && real < want * 0.3 {
        (vx, vz) = (rx, rz);
    }
    let yaw = st.yaw as f64;
    let look = [-yaw.sin(), -yaw.cos()];
    let mut vy = vy;
    if BLASTED.swap(false, Ordering::Relaxed) {
        vx += look[0] * BLAST_AHEAD;
        vz += look[1] * BLAST_AHEAD;
        vy = vy.max(0.0) + BLAST_UP;
    }
    let speed = (vx * vx + vz * vz).sqrt();
    let dir = if speed > 0.1 { [vx / speed, vz / speed] } else { look };
    let k = 1.0 - (-dt * TURN).exp();
    let mut d = [dir[0] + (look[0] - dir[0]) * k, dir[1] + (look[1] - dir[1]) * k];
    let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
    d = [d[0] / l, d[1] / l];
    let target = if speed > GLIDE_SPEED { speed + (GLIDE_SPEED - speed) * (1.0 - (-dt * SETTLE).exp()) } else { speed + (GLIDE_SPEED - speed) * k };
    let v = [d[0] * target, d[1] * target];
    *kept = Some(v);
    c.velocity([v[0] / 20.0, vy.max(-SINK) / 20.0, v[1] / 20.0]);
}
