//! The machine status card: holding the forge hammer and looking at a machine (any block of a
//! formed multiblock, or a single machine), a few lines under the crosshair say what it is,
//! whether it is formed, its energy, liquids and steam, what it is doing, and why it is idle.
//!
//! The server reads the machine (the client doesn't have its state) four times a second for each
//! player holding the hammer, and sends the lines when they change.

use std::collections::HashMap;
use std::sync::Mutex;

use weft_sdk::*;

use crate::fluids::{FLUIDS, TANKS};
use crate::{HAMMER, bessemer, foundry, multiblock, oil, steam};

static STATUS: Channel<String> = Channel::named("machine_status");
/// What each player was sent last.
static SENT: Mutex<Option<HashMap<u64, String>>> = Mutex::new(None);
/// The lines the client shows.
static SHOWN: Mutex<String> = Mutex::new(String::new());

const EVERY: u64 = 5;
const REACH: f64 = 6.0;

pub fn register(r: &mut Registry) {
    r.world_tick(tick);
    r.client_packet(&STATUS, |_, lines| *SHOWN.lock().unwrap() = lines);
    r.client_frame(draw);
}

/// One line: a translation key and its arguments.
struct Line {
    key: String,
    args: Vec<A>,
}
enum A {
    Int(i64),
    Key(String),
}

fn line(key: &str, args: Vec<A>) -> Line {
    Line { key: key.to_string(), args }
}

/// Lines as text: a line per row, fields split by unit separators, keys marked with `k`.
fn encode(lines: &[Line]) -> String {
    let mut out = String::new();
    for l in lines {
        out.push_str(&l.key);
        for a in &l.args {
            out.push('\u{1f}');
            match a {
                A::Int(n) => out.push_str(&n.to_string()),
                A::Key(k) => {
                    out.push('k');
                    out.push_str(k);
                }
            }
        }
        out.push('\n');
    }
    out
}

fn tick(w: &World) {
    if w.time() % EVERY != 0 {
        return;
    }
    let mut sent = SENT.lock().unwrap();
    let sent = sent.get_or_insert_with(HashMap::new);
    for player in w.players() {
        let held = w.inventory(player).get(w.selected_slot(player));
        let lines = if !held.is_empty() && held.item == HAMMER.id() {
            w.look_at(player, REACH, false).map(|l| status(w, l.pos)).unwrap_or_default()
        } else {
            Vec::new()
        };
        let text = encode(&lines);
        if sent.get(&player) != Some(&text) {
            w.send(player, &STATUS, &text);
            sent.insert(player, text);
        }
    }
}

/// What the card says about the machine that has the block at `pos`; nothing if it isn't one.
fn status(w: &World, pos: [i32; 3]) -> Vec<Line> {
    let id = multiblock::item_owner(w, pos);
    if id == 0 {
        return Vec::new();
    }
    let Some(e) = w.entity(id) else { return Vec::new() };
    let at = e.block_pos();
    let state = w.get(at);
    let name = block_name(state);
    let name = name.split('[').next().unwrap_or(name);
    let (ns, path) = name.split_once(':').unwrap_or(("ironworks", name));
    if ns != "ironworks" {
        return Vec::new();
    }
    let mut out = vec![line("ironworks.overlay.title", vec![A::Key(format!("block.{ns}.{path}"))])];

    let formed = w.prop(at, "formed");
    if let Some(f) = formed {
        out.push(line(if f == "true" { "ironworks.status.formed" } else { "ironworks.overlay.unformed" }, vec![]));
        if f != "true" {
            return out;
        }
    }

    // What it does.
    if let Some(s) = w.component(id, &oil::RIG_STATE) {
        out.push(line("ironworks.rig.rate", vec![A::Int(s.rate as i64)]));
        if s.field == 0 || s.drained >= s.field {
            out.push(line("ironworks.overlay.trickle", vec![]));
        } else {
            out.push(line("ironworks.rig.field", vec![A::Int(((s.field - s.drained) / 1000) as i64)]));
        }
    }
    if let Some(s) = w.component(id, &bessemer::CONVERTER_STATE) {
        match s.phase {
            bessemer::BLOWING => out.push(line("ironworks.bessemer.blowing", vec![A::Int(s.iron as i64), A::Int((s.timer / 20) as i64)])),
            bessemer::POURING | bessemer::RIGHTING => {
                out.push(line("ironworks.bessemer.pouring", vec![A::Int(s.steel as i64)]))
            }
            _ => out.push(line("ironworks.bessemer.idle", vec![A::Int(s.iron as i64), A::Int(bessemer::CHARGE_MB as i64)])),
        }
    }
    if let Some(s) = w.component(id, &foundry::FOUNDRY_STATE) {
        out.push(line("ironworks.foundry.heat", vec![A::Int(s.heat as i64)]));
        out.push(line("ironworks.overlay.molten", vec![A::Int(s.total as i64), A::Int(foundry::CAPACITY as i64)]));
    }
    if let Some(s) = w.component(id, &oil::GEN_STATE) {
        out.push(line("ironworks.engine.status", vec![A::Int(s.power as i64)]));
    }

    // Energy, liquids, steam.
    if let Some(en) = w.energy(id) {
        out.push(line("ironworks.energy", vec![A::Int(en.stored), A::Int(en.capacity)]));
    }
    if let Some(t) = w.component(id, &TANKS) {
        for i in 0..3 {
            if t.io[i] == 0 {
                continue;
            }
            let f = t.fluid[i] as usize;
            let key = if f == 0 { "ironworks.fluid.empty".to_string() } else { format!("ironworks.fluid.{}", FLUIDS[f - 1].name) };
            out.push(line("ironworks.fluid.line", vec![A::Key(key), A::Int(t.amount[i] as i64), A::Int(t.cap[i] as i64)]));
        }
    }
    if let Some(s) = w.component(id, &steam::STEAM) {
        out.push(line("ironworks.engine.steam", vec![A::Int(s.stored as i64), A::Int(s.capacity as i64)]));
    }

    // Why it stands still.
    let working = ["lit", "running"].iter().any(|p| w.prop(at, p) == Some("true"));
    if !working && (w.prop(at, "lit").is_some() || w.prop(at, "running").is_some()) {
        let why = if w.energy(id).is_some_and(|e| e.max_in > 0 && e.stored < 64) {
            "ironworks.overlay.no_power"
        } else if w.energy(id).is_some_and(|e| e.max_out > 0 && e.stored >= e.capacity) {
            "ironworks.overlay.full"
        } else {
            "ironworks.overlay.idle"
        };
        out.push(line(why, vec![]));
    }
    out
}

/// On the client: the card under the crosshair.
fn draw(c: &Client) {
    let shown = SHOWN.lock().unwrap();
    if shown.is_empty() || !c.screen().is_empty() {
        return;
    }
    for (i, row) in shown.lines().enumerate() {
        let mut fields = row.split('\u{1f}');
        let key = fields.next().unwrap_or("");
        let rest: Vec<&str> = fields.collect();
        let args: Vec<Arg> = rest
            .iter()
            .map(|f| match f.strip_prefix('k') {
                Some(k) => Arg::Key(k),
                None => Arg::Int(f.parse().unwrap_or(0)),
            })
            .collect();
        let color = if i == 0 { 0xFFC870FF } else { 0xF0F0F0E8 };
        let size = if i == 0 { 1.1 } else { 0.95 };
        c.screen_text(0.5, 0.56 + i as f32 * 0.03, key, &args, color, size);
    }
}
