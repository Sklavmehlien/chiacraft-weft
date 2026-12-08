//! Construction: a struck multiblock doesn't simply switch on, it is put together before your eyes.
//!
//! - Every block of it but the controller lifts out of the ground and floats up a few blocks,
//!   bobbing, while a cyan outline shows the whole thing and faint hologram cells where each
//!   block will land.
//! - Then, layer by layer from the bottom, the blocks drop back into place, speeding up as they
//!   fall and landing with a burst of dust, white pixels and a clank. Machines with a formed model
//!   (the arc furnace) land as their detailed shell.
//! - Next to the controller a display reads "Under construction 41%" with a bar; when the last
//!   block is down the controller comes to life.
//!
//! The server keeps the jobs and moves the blocks (as moving structures, one per block); every
//! few ticks it tells the players nearby how far a job is, and their clients draw the outline, the
//! holograms and the display. When each block lands follows from its place alone, so server and
//! client agree without sending it.

use std::sync::Mutex;
use std::time::Instant;

use weft_sdk::*;

use crate::multiblock::{self, Expect, Kind};

/// Ticks a block takes to float up, how late the last one starts, and how high they go.
const RISE_TICKS: u32 = 30;
const RISE_SPREAD: u32 = 10;
const RISE: f64 = 4.0;
/// Tick the bottom layer starts to drop, and the time all the layers share between their drops
/// (so a tall structure takes little longer than a flat one): about 8 s in all.
const DROP_AT: u32 = 50;
const DROPS_SPAN: u32 = 70;
/// Ticks a block shivers before it lets go, and falls: down from `RISE` under gravity of
/// 0.08 blocks per tick squared, like anything else falling.
const SHIVER_TICKS: u32 = 6;
const FALL_TICKS: u32 = 11;
const GRAVITY: f64 = 2.0 * RISE / ((FALL_TICKS - 1) * (FALL_TICKS - 1)) as f64;
/// Ticks after the last block lands before the controller switches on.
const FINISH_TICKS: u32 = 20;
/// Players further than this don't hear about a job.
const SEND_RANGE: f64 = 64.0;
/// Seconds a client keeps showing a job it hears nothing more about (the finished one lingers).
const STALE_SECS: f32 = 0.6;
const DONE_SECS: f32 = 1.5;

static PIXEL: Particle = Particle::named("build_pixel");
/// A metal clank as each layer lands, a rising chime when it is done (`sounds/construct/`).
static CLANK: Sound = Sound::named("construct.clank");
static DONE: Sound = Sound::named("construct.done");

value! {
    /// How far a construction is: its kind (index into `multiblock::kinds`), controller, front
    /// (`Dir::face`), and progress in ticks out of `total`.
    pub struct BuildMsg { pub kind: u32, pub pos: [i32; 3], pub front: u32, pub tick: u32, pub total: u32 }
}
static BUILD: Channel<BuildMsg> = Channel::named("construction");

/// A model that grows out of a structure's blocks: for the cell `pos` of the structure of `kind`
/// with its controller at `ctrl` facing `front`, the state at growth `stage` (0..=2), or `None`
/// for a cell that keeps its look. `stage` `None`: back to the plain block (unformed).
pub type Pieces = fn(w: &World, ctrl: [i32; 3], front: Dir, pos: [i32; 3], stage: Option<u32>) -> Option<u32>;

fn pieces_of(k: Kind) -> Option<Pieces> {
    if std::ptr::eq(k.controller, &crate::arc::ARC_FURNACE) { Some(crate::arc::piece_state) } else { None }
}

/// A block in the air: where it belongs, its moving structure, where that stood when lifted,
/// and the tick it lands.
struct Flying {
    cell: [i32; 3],
    body: u64,
    base: [f64; 3],
    land: u32,
    layer: usize,
}

struct Job {
    kind: usize,
    ctrl: [i32; 3],
    front: Dir,
    /// Cells, the controller's included, bottom layer first.
    layers: Vec<Vec<[i32; 3]>>,
    tick: u32,
    flying: Vec<Flying>,
    /// Blocks set down last tick, to take their formed model now they are back in the world.
    settled: Vec<[i32; 3]>,
}

/// A little lateness per block (0..8), so a layer doesn't move as one slab.
fn jitter(p: [i32; 3]) -> u32 {
    let h = (p[0] as u32).wrapping_mul(73_856_093) ^ (p[1] as u32).wrapping_mul(19_349_663) ^ (p[2] as u32).wrapping_mul(83_492_791);
    (h >> 7) % 8
}

/// Ticks between two layers dropping, for a structure of `n` layers.
fn layer_gap(n: usize) -> u32 {
    (DROPS_SPAN / (n.max(2) - 1) as u32).clamp(10, 26)
}

/// The tick the block at `p` in layer `layer` of `n` lands.
fn land_tick(layer: usize, n: usize, p: [i32; 3]) -> u32 {
    DROP_AT + layer as u32 * layer_gap(n) + jitter(p) + SHIVER_TICKS + FALL_TICKS
}

/// Ticks the whole job takes.
fn total(layers: &[Vec<[i32; 3]>]) -> u32 {
    let n = layers.len();
    let last = layers.iter().enumerate().flat_map(|(i, l)| l.iter().map(move |&p| land_tick(i, n, p))).max().unwrap_or(DROP_AT);
    last + FINISH_TICKS
}

/// Where the block of `layer` (of `n`) at `p` is at `tick`, from its place: it floats up, hovers
/// bobbing, shivers, and falls.
fn offset(layer: usize, n: usize, p: [i32; 3], tick: u32) -> [f64; 3] {
    let land = land_tick(layer, n, p);
    let fall = land - FALL_TICKS;
    let shiver = fall - SHIVER_TICKS;
    let start = jitter(p) * RISE_SPREAD / 8;
    let bob = |t: u32| RISE + 0.07 * ((t as f64 + jitter(p) as f64 * 3.0) * 0.18).sin();
    if tick < start {
        [0.0; 3]
    } else if tick < start + RISE_TICKS {
        let t = (tick - start) as f64 / RISE_TICKS as f64;
        // Eased in and out: it lifts off gently and slows to a hover.
        let e = t * t * (3.0 - 2.0 * t);
        [0.0, bob(tick) * e, 0.0]
    } else if tick < shiver {
        [0.0, bob(tick), 0.0]
    } else if tick < fall {
        let s = if tick % 2 == 0 { 0.035 } else { -0.035 };
        [s, bob(tick), -s]
    } else if tick + 1 < land {
        // Down by the tick before it lands, so it is set back exactly in its place.
        let t = (tick - fall) as f64;
        [0.0, (bob(fall) - 0.5 * GRAVITY * t * t).max(0.0), 0.0]
    } else {
        [0.0; 3]
    }
}

/// How high above its place the block is at `tick`.
fn height(layer: usize, n: usize, p: [i32; 3], tick: u32) -> f64 {
    offset(layer, n, p, tick)[1]
}

static JOBS: Mutex<Vec<Job>> = Mutex::new(Vec::new());

pub fn register(r: &mut Registry) {
    r.particle(&PIXEL)
        .textures(&["build_pixel"])
        .life(0.35, 0.8)
        .size(0.08, 0.26)
        .gravity(-0.6)
        .drag(0.86)
        .color(0xFFFFFFFF, 0x70E8FF00)
        .fullbright()
        .translucent()
        .shrinking();
    r.sound(&CLANK).files(&["construct/clank"]).category(&sound_categories::BLOCKS);
    r.sound(&DONE).files(&["construct/done"]).category(&sound_categories::BLOCKS);
    r.world_tick(tick_jobs);
    r.client_packet(&BUILD, |_, m| heard(m));
    r.client_frame(draw);
}

/// Every cell of the structure, controller included, grouped by height from the bottom.
fn layers(k: Kind, ctrl: [i32; 3], front: Dir) -> Vec<Vec<[i32; 3]>> {
    let mut cells: Vec<[i32; 3]> = (k.layout)(ctrl, front)
        .into_iter()
        .filter(|(_, e)| matches!(e, Expect::Block(_)))
        .map(|(p, _)| p)
        .collect();
    cells.push(ctrl);
    let (lo, hi) = (cells.iter().map(|p| p[1]).min().unwrap_or(ctrl[1]), cells.iter().map(|p| p[1]).max().unwrap_or(ctrl[1]));
    (lo..=hi).map(|y| cells.iter().copied().filter(|p| p[1] == y).collect()).filter(|l: &Vec<_>| !l.is_empty()).collect()
}

/// The hammer struck a finished structure: start putting it together. False if it is already
/// going.
pub fn start(w: &World, kind: usize, ctrl: [i32; 3]) -> bool {
    let k = multiblock::kinds()[kind];
    let Some(front) = w.prop(ctrl, "facing").and_then(Dir::from_name) else { return false };
    let mut jobs = JOBS.lock().unwrap();
    if jobs.iter().any(|j| j.ctrl == ctrl) {
        return false;
    }
    let layers = layers(k, ctrl, front);
    // Up they go: each block but the controller becomes a moving structure of its own.
    let mut flying = Vec::new();
    let n = layers.len();
    for (layer, cells) in layers.iter().enumerate() {
        for &cell in cells {
            if cell == ctrl {
                continue;
            }
            let body = w.lift(cell, &[cell]);
            let Some(e) = (body != 0).then(|| w.entity(body)).flatten() else { continue };
            flying.push(Flying { cell, body, base: e.pos, land: land_tick(layer, n, cell), layer });
            // Torn loose: a little dust where it stood.
            let c = center(cell);
            w.spawn_particles(&Particle::named("core:poof"), [c[0], c[1] - 0.4, c[2]]).count(2).spread(0.35);
        }
    }
    w.play_sound(&CLANK, center(ctrl), 0.4);
    jobs.push(Job { kind, ctrl, front, layers, tick: 0, flying, settled: Vec::new() });
    true
}

/// Whether the controller at `ctrl` is being built right now.
pub fn building(ctrl: [i32; 3]) -> bool {
    JOBS.lock().unwrap().iter().any(|j| j.ctrl == ctrl)
}

/// A structure came apart: its blocks lose their formed model.
pub fn flatten(w: &World, k: Kind, ctrl: [i32; 3], front: Dir) {
    let Some(pieces) = pieces_of(k) else { return };
    for (p, _) in (k.layout)(ctrl, front) {
        if let Some(s) = pieces(w, ctrl, front, p, None) {
            if w.get(p) != s {
                w.set(p, s);
            }
        }
    }
}

fn center(p: [i32; 3]) -> [f64; 3] {
    [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5]
}

fn tick_jobs(w: &World) {
    let mut jobs = JOBS.lock().unwrap();
    if jobs.is_empty() {
        return;
    }
    let players: Vec<(u64, [f64; 3])> = w.players().into_iter().filter_map(|p| Some((p, w.entity(p)?.pos))).collect();
    jobs.retain_mut(|job| {
        let k = multiblock::kinds()[job.kind];
        let pieces = pieces_of(k);
        job.tick += 1;
        let tick = job.tick;
        if let Some(pieces) = pieces {
            for p in std::mem::take(&mut job.settled) {
                if let Some(s) = pieces(w, job.ctrl, job.front, p, Some(2)) {
                    w.set(p, s);
                }
            }
        }
        let mut settled = Vec::new();
        let n = job.layers.len();
        // The blocks in the air move; the ones whose time it is land.
        let mut landed_layers: Vec<usize> = Vec::new();
        job.flying.retain(|f| {
            if tick < f.land {
                let o = offset(f.layer, n, f.cell, tick);
                w.body_go(f.body, [f.base[0] + o[0], f.base[1] + o[1], f.base[2] + o[2]], 1);
                // Falling, it trails sparks; just before it lands, dust blows out under it.
                let falling = tick + FALL_TICKS >= f.land;
                let c = center(f.cell);
                if falling && tick % 2 == 0 {
                    w.spawn_particles(&PIXEL, [c[0], c[1] + o[1] + 0.5, c[2]]).count(2).spread(0.3).speed(0.3);
                }
                if tick + 3 == f.land {
                    w.spawn_particles(&Particle::named("core:poof"), [c[0], c[1] - 0.45, c[2]]).count(2).spread(0.5);
                }
                return true;
            }
            w.put_down(f.body);
            settled.push(f.cell);
            let c = center(f.cell);
            // The landing: a ring of dust along its foot and a spray of sparks.
            for (dx, dz) in [(-0.5, 0.0), (0.5, 0.0), (0.0, -0.5), (0.0, 0.5)] {
                w.spawn_particles(&Particle::named("core:poof"), [c[0] + dx, c[1] - 0.45, c[2] + dz]).count(2).spread(0.15);
            }
            w.spawn_particles(&PIXEL, [c[0], c[1] - 0.4, c[2]]).count(14).spread(0.55).speed(1.4);
            w.spawn_particles(&Particle::named("core:crit"), [c[0], c[1] - 0.4, c[2]]).count(5).spread(0.45).speed(0.4);
            if !landed_layers.contains(&f.layer) {
                landed_layers.push(f.layer);
            }
            false
        });
        job.settled = settled;
        for layer in landed_layers {
            if let Some(cells) = job.layers.get(layer) {
                w.play_sound(&CLANK, center(cells[cells.len() / 2]), 0.7);
            }
        }
        let total = total(&job.layers);
        if tick % 2 == 0 || tick >= total {
            send(w, &players, job, tick);
        }
        if tick < total || !job.flying.is_empty() || !job.settled.is_empty() {
            return true;
        }
        // Done: the controller lights up, with a last burst over the whole thing.
        if multiblock::structure_ok(w, k, job.ctrl) == Some(true) {
            w.set_prop(job.ctrl, "formed", "true");
            let c = center(job.ctrl);
            w.spawn_particles(&PIXEL, c).count(60).spread(1.4).speed(1.6);
            w.spawn_particles(&Particle::named("core:poof"), c).count(16).spread(1.2);
            w.play_sound(&DONE, c, 0.9);
        } else {
            flatten(w, k, job.ctrl, job.front);
        }
        false
    });
}

fn send(w: &World, players: &[(u64, [f64; 3])], job: &Job, tick: u32) {
    let c = center(job.ctrl);
    let m = BuildMsg { kind: job.kind as u32, pos: job.ctrl, front: job.front.face(), tick, total: total(&job.layers) };
    for &(p, at) in players {
        let d = [at[0] - c[0], at[1] - c[1], at[2] - c[2]];
        if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < SEND_RANGE * SEND_RANGE {
            w.send(p, &BUILD, &m);
        }
    }
}

// ---- Client: what the players nearby see ----

struct Seen {
    msg: BuildMsg,
    at: Instant,
}

static SEEN: Mutex<Vec<Seen>> = Mutex::new(Vec::new());

fn heard(m: BuildMsg) {
    let mut seen = SEEN.lock().unwrap();
    seen.retain(|s| s.msg.pos != m.pos);
    seen.push(Seen { msg: m, at: Instant::now() });
}

fn rgba(rgb: u32, a: u32) -> u32 {
    (rgb << 8) | a.min(255)
}

const CYAN: u32 = 0x40E0FF;
const ORANGE: u32 = 0xFF9A30;

fn draw(c: &Client) {
    let mut seen = SEEN.lock().unwrap();
    seen.retain(|s| {
        let age = s.at.elapsed().as_secs_f32();
        let done = s.msg.tick >= s.msg.total;
        age < if done { DONE_SECS } else { STALE_SECS }
    });
    let pulse = ((c.state().frame as f32) * 0.12).sin() * 0.5 + 0.5;
    for s in seen.iter() {
        let m = s.msg;
        let Some(&k) = multiblock::kinds().get(m.kind as usize) else { continue };
        let front = Dir::from_face(m.front);
        let layers = layers(k, m.pos, front);
        let all: Vec<[i32; 3]> = layers.iter().flatten().copied().collect();
        let lo = [0, 1, 2].map(|a| all.iter().map(|p| p[a]).min().unwrap_or(0) as f64);
        let hi = [0, 1, 2].map(|a| all.iter().map(|p| p[a]).max().unwrap_or(0) as f64 + 1.0);
        let done = m.tick >= m.total;
        let fade = if done { (1.0 - s.at.elapsed().as_secs_f32() / DONE_SECS).max(0.0) } else { 1.0 };
        let a = |x: f32| (x * fade) as u32;

        // The outline of the finished thing, a little outside it.
        let g = 0.04;
        c.draw_box(None, [lo[0] - g, lo[1] - g, lo[2] - g], [hi[0] + g, hi[1] + g, hi[2] + g], rgba(CYAN, a(150.0 + 80.0 * pulse)));

        // Where the blocks still in the air will land: faint hologram cells, brighter as their
        // block comes down.
        if !done {
            let n = layers.len();
            for (i, cells) in layers.iter().enumerate() {
                for &p in cells {
                    if p == m.pos || m.tick >= land_tick(i, n, p) {
                        continue;
                    }
                    let up = height(i, n, p, m.tick);
                    if up <= 0.0 {
                        continue;
                    }
                    let near = 1.0 - (up / RISE).clamp(0.0, 1.0) as f32;
                    // Its shadow on the ground under it, darker as it comes down.
                    let s = 0.15 + 0.35 * near as f64;
                    let (sl, sh) = ([p[0] as f64 + 0.5 - s, p[1] as f64 + 0.01, p[2] as f64 + 0.5 - s], [p[0] as f64 + 0.5 + s, p[1] as f64 + 0.03, p[2] as f64 + 0.5 + s]);
                    c.draw_fill(None, sl, sh, rgba(0x000000, a(40.0 + 90.0 * near)));
                    let (l, h) = ([p[0] as f64 + 0.06, p[1] as f64 + 0.06, p[2] as f64 + 0.06], [p[0] as f64 + 0.94, p[1] as f64 + 0.94, p[2] as f64 + 0.94]);
                    c.draw_fill(None, l, h, rgba(CYAN, a(24.0 + 16.0 * pulse + 60.0 * near)));
                    c.draw_box(None, l, h, rgba(CYAN, a(70.0 + 120.0 * near)));
                }
            }
        }

        // The display: hanging in front of the controller, a line of text and a bar.
        let o = front.offset();
        let r = [-o[2] as f64, 0.0, o[0] as f64];
        let base = [m.pos[0] as f64 + 0.5 + o[0] as f64 * 1.3, m.pos[1] as f64 + 1.55, m.pos[2] as f64 + 0.5 + o[2] as f64 * 1.3];
        let pct = (m.tick * 100 / m.total.max(1)).min(100);
        let (key, color) = if done { ("ironworks.build.done", CYAN) } else { ("ironworks.build.progress", ORANGE) };
        c.draw_text(None, [base[0], base[1] + 0.32, base[2]], key, &[Arg::Int(pct as i64)], rgba(color, a(255.0)), 1.4);
        let half = 0.6;
        let at = |t: f64, dy: f64| [base[0] + r[0] * (t * 2.0 - 1.0) * half, base[1] + dy, base[2] + r[2] * (t * 2.0 - 1.0) * half];
        let thick = |p: [f64; 3]| [p[0] - o[0] as f64 * 0.02, p[1], p[2] - o[2] as f64 * 0.02];
        let span = |l: [f64; 3], h: [f64; 3]| {
            ([l[0].min(h[0]), l[1].min(h[1]), l[2].min(h[2])], [l[0].max(h[0]), l[1].max(h[1]), l[2].max(h[2])])
        };
        let (bl, bh) = span(thick(at(0.0, 0.0)), at(1.0, 0.08));
        c.draw_fill(None, bl, bh, rgba(0x101418, a(170.0)));
        c.draw_box(None, bl, bh, rgba(color, a(220.0)));
        let (fl, fh) = span(thick(at(0.0, 0.015)), at(pct as f64 / 100.0, 0.065));
        c.draw_fill(None, fl, fh, rgba(if done { CYAN } else { 0xFFD040 }, a(230.0)));
    }
}
