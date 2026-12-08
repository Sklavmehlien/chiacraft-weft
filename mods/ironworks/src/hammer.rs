//! The forge hammer being worked: while the use button is held, the hand hammers (the engine's
//! `use_pose::STRIKE`, a blow every half second), and each blow lands on the block looked at with
//! a clang and a spray of sparks. The last blow is the use itself (`multiblock::hammer_use`).

use std::sync::atomic::{AtomicU32, Ordering};

use weft_sdk::*;

use crate::HAMMER;
use crate::blueprint::CHARGE_TICKS;

/// Ticks between two blows: the engine's `STRIKE_BLOW_TICKS`.
const BLOW_TICKS: u32 = 10;
/// How far the blows reach.
const REACH: f64 = 6.0;

value! {
    /// A blow of the hammer, from the client that swings it.
    #[derive(Default)]
    pub struct Blow { pub n: u32 }
}
static BLOW: Channel<Blow> = Channel::named("hammer_blow");
static CLANK: Sound = Sound::named("construct.clank");
static PIXEL: Particle = Particle::named("build_pixel");

/// Blows sent in the current use.
static SENT: AtomicU32 = AtomicU32::new(0);

pub fn register(r: &mut Registry) {
    r.packet(&BLOW, |p, _| blow(&p.world(), p.player()));
    r.client_frame(frame);
}

/// The blow lands where the player looks: sparks off the face it hits, and a clang.
fn blow(w: &World, player: u64) {
    let Some(l) = w.look_at(player, REACH, false) else { return };
    let o = Dir::from_face(l.face).offset();
    let c = [
        l.pos[0] as f64 + 0.5 + o[0] as f64 * 0.52,
        l.pos[1] as f64 + 0.5 + o[1] as f64 * 0.52,
        l.pos[2] as f64 + 0.5 + o[2] as f64 * 0.52,
    ];
    w.spawn_particles(&PIXEL, c).count(10).spread(0.2).speed(1.6);
    w.spawn_particles(&Particle::named("core:crit"), c).count(6).spread(0.25).speed(0.5);
    w.play_sound(&CLANK, c, 0.45);
}

/// On the client: tells the server each time a blow comes down, up to the one before last.
fn frame(c: &Client) {
    let v = c.view();
    let held = v.inventory_group("hotbar").get(c.state().selected as usize).is_some_and(|s| !s.is_empty() && s.item == HAMMER.id());
    let Some(left) = v.using().filter(|_| held) else {
        SENT.store(0, Ordering::Relaxed);
        return;
    };
    let elapsed = (CHARGE_TICKS as f32 - left).max(0.0);
    let due = ((elapsed / BLOW_TICKS as f32) as u32).min(CHARGE_TICKS / BLOW_TICKS - 1);
    let sent = SENT.load(Ordering::Relaxed);
    if due > sent {
        SENT.store(due, Ordering::Relaxed);
        c.send(&BLOW, &Blow { n: due });
    }
}
