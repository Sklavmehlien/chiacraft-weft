//! Blasting: charges stuck to rock, a cheap shot wire run from each back to a plunger box, and a
//! push of the plunger to fire them all at once.
//!
//! - **Blasting charge**: placed on any face of a block. It blows into that block: a ball of rock
//!   about five blocks across in front of it comes loose, its blocks dropped as if mined with an
//!   iron pickaxe. Whoever stands close is hurt and thrown back.
//! - **Shot wire**: use it on a charge and the wire runs from the charge to your hand like a
//!   leash; use it on a plunger to tie it there. One wire per charge. Several charges can be
//!   carried to the plunger at once.
//! - **Plunger**: use it (without wire in hand) to fire every charge wired to it, up to 64 blocks
//!   away.

use std::collections::HashMap;
use std::sync::Mutex;

use weft_sdk::*;

use crate::TAB;

pub static CHARGE: Block = Block::named("blasting_charge");
pub static PLUNGER: Block = Block::named("blasting_plunger");
static PLUNGER_ENTITY: Entity = Entity::named("blasting_plunger");
pub static WIRE: Item = Item::named("shot_wire");
static FLASH: Particle = Particle::named("blast_flash");
static BOOM: Sound = Sound::named("blasting.boom");
static WIRES: Channel<String> = Channel::named("shot_wires");

/// Charges one plunger fires, and how far.
const MAX_CHARGES: usize = 8;
const MAX_REACH: f64 = 64.0;
/// The ball blown loose: its radius, and how far into the rock its middle is.
const BLAST_RADIUS: f64 = 2.6;
const BLAST_DEPTH: f64 = 1.8;
/// Ticks from the push to the bang, and until the handle comes back up.
const FUSE_TICKS: u32 = 8;
const RESET_TICKS: u32 = 30;

value! {
    /// The charges wired to a plunger.
    #[derive(Default)]
    pub struct Plunger { pub n: u32, pub charges: [[i32; 3]; 8] }
}
static PLUNGER_STATE: Component<Plunger> = Component::named("ironworks:plunger");

/// Charges each player carries the wire of (not saved, like a leash).
static HELD: Mutex<Option<HashMap<u64, Vec<[i32; 3]>>>> = Mutex::new(None);
/// On the client: wires to draw, (from, to, the player whose hand `from` is, or 0).
static SHOWN: Mutex<Vec<([f64; 3], [f64; 3], u64)>> = Mutex::new(Vec::new());

fn held<R>(f: impl FnOnce(&mut HashMap<u64, Vec<[i32; 3]>>) -> R) -> R {
    let mut h = HELD.lock().unwrap();
    f(h.get_or_insert_with(HashMap::new))
}

fn center(p: [i32; 3]) -> [f64; 3] {
    [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5]
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The charge: a bundle of red sticks against the face it sits on, a fuse cap on top.
fn charge_model<'s>(p: &Props, s: State<'s>) -> State<'s> {
    let out = p.facing();
    let o = out.offset();
    // A box 8 x 8 across, 5 deep from the wall.
    let (mut lo, mut hi) = ([4.0f32; 3], [12.0f32; 3]);
    for k in 0..3 {
        match o[k] {
            1 => {
                lo[k] = 0.0;
                hi[k] = 5.0;
            }
            -1 => {
                lo[k] = 11.0;
                hi[k] = 16.0;
            }
            _ => {}
        }
    }
    let f = ("blasting_charge", [-1.0, 0.0, 0.0, 0.0]);
    s.texture("blasting_charge").model_box_faces(lo, hi, [f; 6]).collision(lo, hi).selection(lo, hi)
}

/// The plunger box: a wooden box with a T handle on a rod, up or pushed down.
fn plunger_model<'s>(p: &Props, s: State<'s>) -> State<'s> {
    let side = ("blasting_plunger_side", [-1.0, 0.0, 0.0, 0.0]);
    let top = ("blasting_plunger_top", [-1.0, 0.0, 0.0, 0.0]);
    let rod = ("blasting_plunger_rod", [-1.0, 0.0, 0.0, 0.0]);
    let up = p.is("pressed", "up");
    let h = if up { 0.0 } else { -4.0 };
    let mut faces = [side; 6];
    faces[Dir::Up.face() as usize] = top;
    let across_x = matches!(p.facing(), Dir::North | Dir::South);
    let (bar_lo, bar_hi) = if across_x { ([3.0, 13.0 + h, 7.0], [13.0, 15.0 + h, 9.0]) } else { ([7.0, 13.0 + h, 3.0], [9.0, 15.0 + h, 13.0]) };
    s.texture("blasting_plunger_side")
        .model_box_faces([2.0, 0.0, 2.0], [14.0, 9.0, 14.0], faces)
        .model_box_faces([7.25, 9.0, 7.25], [8.75, 13.0 + h, 8.75], [rod; 6])
        .model_box_faces(bar_lo, bar_hi, [rod; 6])
        .collision([2.0, 0.0, 2.0], [14.0, 9.0, 14.0])
        .selection([2.0, 0.0, 2.0], [14.0, 15.0, 14.0])
}

pub fn register(r: &mut Registry) {
    r.particle(&FLASH)
        .textures(&["build_pixel"])
        .life(0.15, 0.4)
        .size(0.6, 1.6)
        .gravity(-0.2)
        .drag(0.8)
        .color(0xFFFFF0FF, 0xFF702000)
        .fullbright()
        .translucent()
        .shrinking();
    r.sound(&BOOM).files(&["blasting/boom"]).category(&sound_categories::BLOCKS);

    r.block(&CHARGE)
        .facing(Facings::ALL, Toward::Face)
        .states(charge_model)
        .not_solid()
        .hardness(0.3)
        .sound_group("base:block.cloth")
        .tab(&TAB);

    r.item(&WIRE).texture("shot_wire").on_use(wire_use).tab(&TAB);

    r.entity_component(&PLUNGER_STATE, Plunger::default(), component_flags::SAVE);
    r.entity(&PLUNGER_ENTITY).flags(abi::entity_flags::NO_GRAVITY | abi::entity_flags::INVULNERABLE);
    r.attach(&PLUNGER_ENTITY, &PLUNGER_STATE);
    r.block(&PLUNGER)
        .facing(Facings::HORIZONTAL, Toward::Player)
        .prop("pressed", ["up", "down", "fired"])
        .states(plunger_model)
        .not_solid()
        .hardness(1.5)
        .mineable("axe")
        .sound_group("base:block.wood")
        .on_use(plunger_use)
        .on_scheduled(|e| plunger_step(&e.world(), e.pos()))
        .tab(&TAB);
    r.block_entity(&PLUNGER, &PLUNGER_ENTITY, 0);

    r.world_tick(send_wires);
    r.client_packet(&WIRES, |_, text| *SHOWN.lock().unwrap() = decode(&text));
    r.client_frame(draw_wires);
}

/// The wire on a charge picks it up; on a plunger it ties every charge carried to it.
fn wire_use(u: &mut ItemUse) -> bool {
    let w = u.world();
    let player = u.player();
    let Some((pos, _)) = u.target() else { return false };
    let state = w.get(pos);
    if CHARGE.is(state) {
        let added = held(|h| {
            let mine = h.entry(player).or_default();
            if mine.contains(&pos) {
                return false;
            }
            mine.push(pos);
            true
        });
        if added {
            if !w.creative(player) {
                let slot = w.selected_slot(player);
                let inv = w.inventory(player);
                inv.set(slot, inv.get(slot).shrink(1));
            }
            w.play_sound(&Sound::named("construct.clank"), center(pos), 0.25);
        }
        return true;
    }
    if PLUNGER.is(state) {
        let id = w.block_entity(pos);
        let carried = held(|h| h.remove(&player).unwrap_or_default());
        if let Some(p) = w.component_mut(id, &PLUNGER_STATE) {
            for c in carried {
                if (p.n as usize) < MAX_CHARGES && !p.charges[..p.n as usize].contains(&c) {
                    p.charges[p.n as usize] = c;
                    p.n += 1;
                }
            }
        }
        return true;
    }
    false
}

fn plunger_use(u: &mut Use) -> bool {
    let w = u.world();
    let pos = u.pos();
    let held_item = w.inventory(u.player()).get(w.selected_slot(u.player()));
    if !held_item.is_empty() && held_item.item == WIRE.id() {
        return false;
    }
    if w.prop(pos, "pressed") != Some("up") {
        return true;
    }
    w.set_prop(pos, "pressed", "down");
    w.play_sound(&Sound::named("construct.clank"), center(pos), 0.5);
    w.schedule(pos, FUSE_TICKS);
    true
}

fn plunger_step(w: &World, pos: [i32; 3]) {
    match w.prop(pos, "pressed") {
        Some("down") => {
            let id = w.block_entity(pos);
            let charges = w.component(id, &PLUNGER_STATE).map(|p| p.charges[..p.n as usize].to_vec()).unwrap_or_default();
            for c in charges {
                if dist(center(c), center(pos)) <= MAX_REACH && CHARGE.is(w.get(c)) {
                    blast(w, c);
                }
            }
            if let Some(p) = w.component_mut(id, &PLUNGER_STATE) {
                *p = Plunger::default();
            }
            w.set_prop(pos, "pressed", "fired");
            w.schedule(pos, RESET_TICKS);
        }
        Some("fired") => {
            w.set_prop(pos, "pressed", "up");
        }
        _ => {}
    }
}

/// The charge at `pos` goes off: a ball of rock in front of it comes loose.
fn blast(w: &World, pos: [i32; 3]) {
    let Some(out) = w.prop(pos, "facing").and_then(Dir::from_name) else { return };
    let o = out.offset();
    w.set(pos, 0);
    let c = center(pos);
    let mid = [c[0] - o[0] as f64 * BLAST_DEPTH, c[1] - o[1] as f64 * BLAST_DEPTH, c[2] - o[2] as f64 * BLAST_DEPTH];
    let pick = ItemStack::new(Item::lookup("base:iron_pickaxe").unwrap_or(0), 1);
    let r = BLAST_RADIUS.ceil() as i32;
    let m = [mid[0].floor() as i32, mid[1].floor() as i32, mid[2].floor() as i32];
    for dy in -r..=r {
        for dz in -r..=r {
            for dx in -r..=r {
                let p = [m[0] + dx, m[1] + dy, m[2] + dz];
                if dist(center(p), mid) > BLAST_RADIUS {
                    continue;
                }
                let Some(s) = w.get_loaded(p) else { continue };
                if s == 0 || block_name(s).starts_with("base:bedrock") || CHARGE.is(s) || PLUNGER.is(s) {
                    continue;
                }
                w.break_block(p, pick, 0, true);
            }
        }
    }
    // A flash, a bang, a cloud of dust and smoke, and grit flying.
    w.spawn_particles(&FLASH, c).count(14).spread(0.8).speed(0.6);
    w.spawn_particles(&Particle::named("core:poof"), mid).count(60).spread(2.0).speed(0.25);
    w.spawn_particles(&Particle::named("core:smoke"), c).count(30).spread(1.5).speed(0.12);
    w.spawn_particles(&Particle::named("build_pixel"), c).count(30).spread(0.6).speed(2.4);
    w.play_sound(&BOOM, c, 2.0);
    for id in w.near_bodies(c, 5.0) {
        let Some(e) = w.entity(id) else { continue };
        let d = [e.pos[0] - c[0], e.pos[1] + 0.5 - c[1], e.pos[2] - c[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.3);
        let near = 1.0 - (len / 5.0).min(1.0);
        w.damage(id, 12.0 * near as f32, 0, abi::damage::EXPLOSION);
        w.push(id, [d[0] / len * 1.4 * near, 0.4 + 0.6 * near, d[2] / len * 1.4 * near]);
    }
    // Wires to it are gone.
    held(|h| h.values_mut().for_each(|v| v.retain(|&q| q != pos)));
}

// ---------------------------------------------------------------------------------------------
// The wires, drawn on the clients

/// Every half second: the wires near each player, from plungers to their charges and from the
/// hands of players carrying wire.
fn send_wires(w: &World) {
    if w.time() % 10 != 0 {
        return;
    }
    let players = w.players();
    if players.is_empty() {
        return;
    }
    let mut segs: Vec<([f64; 3], [f64; 3], u64)> = Vec::new();
    held(|h| {
        h.retain(|_, v| !v.is_empty());
        for (&pl, charges) in h.iter() {
            let Some(e) = w.entity(pl) else { continue };
            for &c in charges {
                segs.push((e.pos, center(c), pl));
            }
        }
    });
    for pl in &players {
        let Some(e) = w.entity(*pl) else { continue };
        let me = e.block_pos();
        // Plungers around: their block entities.
        for id in w.near(e.pos, MAX_REACH, Some(&PLUNGER_ENTITY)) {
            let Some(pe) = w.entity(id) else { continue };
            let Some(p) = w.component(id, &PLUNGER_STATE) else { continue };
            for &c in &p.charges[..p.n as usize] {
                segs.push((center(pe.block_pos()), center(c), 0));
            }
        }
        let _ = me;
    }
    segs.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    let text = encode(&segs);
    for pl in players {
        w.send(pl, &WIRES, &text);
    }
}

fn encode(segs: &[([f64; 3], [f64; 3], u64)]) -> String {
    segs.iter()
        .map(|(a, b, p)| format!("{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{p}", a[0], a[1], a[2], b[0], b[1], b[2]))
        .collect::<Vec<_>>()
        .join(";")
}

fn decode(text: &str) -> Vec<([f64; 3], [f64; 3], u64)> {
    text.split(';')
        .filter_map(|s| {
            let v: Vec<&str> = s.split(',').collect();
            if v.len() != 7 {
                return None;
            }
            let f = |i: usize| v[i].parse::<f64>().ok();
            Some(([f(0)?, f(1)?, f(2)?], [f(3)?, f(4)?, f(5)?], v[6].parse().ok()?))
        })
        .collect()
}

/// Each wire hangs between its ends like a slack cord.
fn draw_wires(c: &Client) {
    let segs = SHOWN.lock().unwrap().clone();
    if segs.is_empty() {
        return;
    }
    let st = c.state();
    const STEPS: usize = 10;
    for (a, b, pl) in segs {
        // The local player's own wire starts at their hand, where they are now.
        let a = if pl != 0 && pl == st.player {
            let (sy, cy) = (st.yaw as f64).sin_cos();
            [st.pos[0] - sy * 0.35 - cy * 0.3, st.pos[1] + 1.1, st.pos[2] + cy * 0.35 - sy * 0.3]
        } else if pl != 0 {
            [a[0], a[1] + 1.1, a[2]]
        } else {
            a
        };
        let len = dist(a, b);
        let sag = (len * 0.06).min(1.5);
        let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t - sag * 4.0 * t * (1.0 - t), a[2] + (b[2] - a[2]) * t];
        let mut prev = at(0.0);
        for i in 1..=STEPS {
            let next = at(i as f64 / STEPS as f64);
            c.draw_line(None, prev, next, 0xC0702AFF);
            prev = next;
        }
    }
}
