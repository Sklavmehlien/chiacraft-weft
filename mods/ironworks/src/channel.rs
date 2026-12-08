//! Liquid metal from the furnaces: a drain on a blast or arc furnace tips what it made into metal
//! channels, open brick troughs you can watch the glowing metal run along, and they carry it to a
//! foundry.
//!
//! - **Metal drain**: placed against any block of a formed blast or arc furnace, facing away from
//!   it. Every half second it takes an ingot (or a block) out of the furnace's output and pours it
//!   out of its front, molten, if a foundry at the other end of the channels has room.
//! - **Metal channel**: joins the channels, drains and foundry blocks beside it. The metal shows
//!   in it while it runs and drains away after a moment.

use std::collections::{HashSet, VecDeque};

use weft_sdk::*;

use crate::TAB;
use crate::foundry;
use crate::metals::{self, METALS};

pub static DRAIN: Block = Block::named("metal_drain");
pub static CHANNEL: Block = Block::named("metal_channel");
static DRAIN_ENTITY: Entity = Entity::named("metal_drain");
static DRAIN_STATE: Component<u32> = Component::named("ironworks:drain");

/// Ticks between two pours of a drain, and how far (channel blocks) metal runs.
const DRAIN_TICKS: u32 = 10;
const MAX_RUN: usize = 64;
/// Steps (of 8 ticks) the metal shows in a channel after it last ran.
const FLOW_STEPS: u32 = 3;
const FLOW_TICKS: u32 = 8;

const SIDES: [(Dir, &str); 4] = [(Dir::North, "north"), (Dir::South, "south"), (Dir::West, "west"), (Dir::East, "east")];

pub fn register(r: &mut Registry) {
    r.block(&DRAIN)
        .facing(Facings::HORIZONTAL, Toward::Player)
        .states(|p, s| {
            let mut f = ["metal_drain_side"; 6];
            f[p.facing().face() as usize] = "metal_drain_front";
            f[Dir::Up.face() as usize] = "foundry_bricks";
            f[Dir::Down.face() as usize] = "foundry_bricks";
            s.faces(f)
        })
        .sound_group("base:block.stone")
        .hardness(3.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .tab(&TAB);
    drop(r.entity(&DRAIN_ENTITY).flags(abi::entity_flags::NO_GRAVITY | abi::entity_flags::INVULNERABLE));
    r.entity_component(&DRAIN_STATE, 0, component_flags::SAVE);
    r.attach(&DRAIN_ENTITY, &DRAIN_STATE);
    r.block_entity(&DRAIN, &DRAIN_ENTITY, 0);
    r.system(&DRAIN_STATE, tick_drains);

    let mut b = r.block(&CHANNEL);
    for (_, side) in SIDES {
        b = b.prop(side, ["false", "true"]);
    }
    b.prop("metal", 0..=(METALS.len() as u32))
        .prop("flow", 0..=FLOW_STEPS)
        .states(channel_model)
        .sound_group("base:block.stone")
        .hardness(1.5)
        .mineable("pickaxe")
        .on_placed(|w, c| w.schedule(c.pos, 1))
        .on_neighbor(|e| e.world().schedule(e.pos(), 1))
        .on_scheduled(|e| channel_tick(&e.world(), e.pos()))
        .tab(&TAB);
}

/// A trough: a floor and low walls, open toward its neighbors, the metal along its middle.
fn channel_model<'s>(p: &Props, s: State<'s>) -> State<'s> {
    let b = ("foundry_bricks", [-1.0, 0.0, 0.0, 0.0]);
    let mut s = s.texture("foundry_bricks").model_box_faces([3.0, 0.0, 3.0], [13.0, 2.0, 13.0], [b; 6]);
    let open = |side: &str| p.is(side, "true");
    // Floor arms and side walls of each open side; a closed side gets a wall across.
    let arms: [(&str, [f32; 3], [f32; 3]); 4] = [
        ("north", [3.0, 0.0, 0.0], [13.0, 2.0, 3.0]),
        ("south", [3.0, 0.0, 13.0], [13.0, 2.0, 16.0]),
        ("west", [0.0, 0.0, 3.0], [3.0, 2.0, 13.0]),
        ("east", [13.0, 0.0, 3.0], [16.0, 2.0, 13.0]),
    ];
    for (side, lo, hi) in arms {
        if open(side) {
            s = s.model_box_faces(lo, hi, [b; 6]);
        }
    }
    // Walls: along the run, and across the ends that lead nowhere.
    let walls: [(bool, [f32; 3], [f32; 3]); 4] = [
        (!open("north"), [3.0, 2.0, 3.0], [13.0, 5.0, 5.0]),
        (!open("south"), [3.0, 2.0, 11.0], [13.0, 5.0, 13.0]),
        (!open("west"), [3.0, 2.0, 3.0], [5.0, 5.0, 13.0]),
        (!open("east"), [11.0, 2.0, 3.0], [13.0, 5.0, 13.0]),
    ];
    for (on, lo, hi) in walls {
        if on {
            s = s.model_box_faces(lo, hi, [b; 6]);
        }
    }
    if open("north") {
        s = s.model_box_faces([3.0, 2.0, 0.0], [5.0, 5.0, 3.0], [b; 6]).model_box_faces([11.0, 2.0, 0.0], [13.0, 5.0, 3.0], [b; 6]);
    }
    if open("south") {
        s = s.model_box_faces([3.0, 2.0, 13.0], [5.0, 5.0, 16.0], [b; 6]).model_box_faces([11.0, 2.0, 13.0], [13.0, 5.0, 16.0], [b; 6]);
    }
    if open("west") {
        s = s.model_box_faces([0.0, 2.0, 3.0], [3.0, 5.0, 5.0], [b; 6]).model_box_faces([0.0, 2.0, 11.0], [3.0, 5.0, 13.0], [b; 6]);
    }
    if open("east") {
        s = s.model_box_faces([13.0, 2.0, 3.0], [16.0, 5.0, 5.0], [b; 6]).model_box_faces([13.0, 2.0, 11.0], [16.0, 5.0, 13.0], [b; 6]);
    }
    let metal = p.int("metal") as usize;
    if metal > 0 {
        let m = &METALS[metal - 1];
        // Fresh metal runs (a faster flowing picture); in its last steps it settles.
        let running = p.int("flow") >= FLOW_STEPS;
        let tex: &'static str =
            Box::leak(format!("molten_{}{}", m.name, if running { "_flow" } else { "" }).into_boxed_str());
        let f = (tex, [-1.0, 0.0, 0.0, 0.0]);
        s = s.model_box_faces([5.0, 2.0, 5.0], [11.0, 3.0, 11.0], [f; 6]);
        for (side, lo, hi) in [
            ("north", [5.0, 2.0, 0.0], [11.0, 3.0, 5.0]),
            ("south", [5.0, 2.0, 11.0], [11.0, 3.0, 16.0]),
            ("west", [0.0, 2.0, 5.0], [5.0, 3.0, 11.0]),
            ("east", [11.0, 2.0, 5.0], [16.0, 3.0, 11.0]),
        ] {
            if open(side) {
                s = s.model_box_faces(lo, hi, [f; 6]);
            }
        }
        s = s.light_rgb(m.light[0], m.light[1], m.light[2]);
    }
    s.collision([0.0; 3], [16.0, 5.0, 16.0]).selection([0.0; 3], [16.0, 5.0, 16.0])
}

fn step(p: [i32; 3], d: Dir) -> [i32; 3] {
    let o = d.offset();
    [p[0] + o[0], p[1] + o[1], p[2] + o[2]]
}

/// Whether a channel at `pos` joins its neighbor `d` of it: another channel, a drain facing it,
/// or a block of a foundry.
fn joins(w: &World, pos: [i32; 3], d: Dir) -> bool {
    let n = step(pos, d);
    let Some(state) = w.get_loaded(n) else { return false };
    if CHANNEL.is(state) {
        return true;
    }
    if DRAIN.is(state) {
        return w.prop(n, "facing").and_then(Dir::from_name) == Some(d.opposite());
    }
    foundry::FOUNDRY_BRICKS.is(state) || foundry::FOUNDRY_WINDOW.is(state) || foundry::FOUNDRY.is(state) || foundry::ELECTRIC_FOUNDRY.is(state)
}

/// A channel looked at again: its joins, and the metal draining away.
fn channel_tick(w: &World, pos: [i32; 3]) {
    if !CHANNEL.is(w.get(pos)) {
        return;
    }
    for (d, side) in SIDES {
        let want = if joins(w, pos, d) { "true" } else { "false" };
        if w.prop(pos, side) != Some(want) {
            w.set_prop(pos, side, want);
        }
    }
    let flow: u32 = w.prop(pos, "flow").and_then(|f| f.parse().ok()).unwrap_or(0);
    if flow > 0 {
        let left = flow - 1;
        w.set_prop(pos, "flow", &left.to_string());
        if left == 0 {
            w.set_prop(pos, "metal", "0");
        } else {
            w.schedule(pos, FLOW_TICKS);
        }
    }
}

/// The way from `start` (the cell in front of a drain) along channels to a foundry: the
/// channels passed and the foundry's entity.
fn route(w: &World, start: [i32; 3]) -> Option<(Vec<[i32; 3]>, u64)> {
    let direct = foundry::foundry_at(w, start);
    if direct != 0 {
        return Some((Vec::new(), direct));
    }
    if !CHANNEL.is(w.get(start)) {
        return None;
    }
    let mut came: Vec<([i32; 3], usize)> = vec![(start, usize::MAX)];
    let mut seen: HashSet<[i32; 3]> = HashSet::from([start]);
    let mut queue = VecDeque::from([0usize]);
    while let Some(i) = queue.pop_front() {
        let p = came[i].0;
        for (d, _) in SIDES {
            let n = step(p, d);
            if !seen.insert(n) {
                continue;
            }
            let id = foundry::foundry_at(w, n);
            if id != 0 {
                let mut path = vec![p];
                let mut j = came[i].1;
                while j != usize::MAX {
                    path.push(came[j].0);
                    j = came[j].1;
                }
                return Some((path, id));
            }
            if CHANNEL.is(w.get(n)) && came.len() < MAX_RUN {
                came.push((n, i));
                queue.push_back(came.len() - 1);
            }
        }
    }
    None
}

fn tick_drains(b: &mut SystemBatch<u32>) {
    let w = b.world();
    for (id, wait, ticks) in b.iter_mut() {
        *wait += ticks;
        if *wait < DRAIN_TICKS {
            continue;
        }
        *wait = 0;
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) else { continue };
        // Only a furnace's own output: what a blast or arc furnace made.
        let source = crate::multiblock::item_owner(&w, step(pos, front.opposite()));
        if source == 0 {
            continue;
        }
        let at = w.entity(source).map_or([0; 3], |e| e.block_pos());
        let furnace = w.get(at);
        if !(crate::multiblock::BLAST_FURNACE.is(furnace) || crate::arc::ARC_FURNACE.is(furnace)) {
            continue;
        }
        let Some((path, target)) = route(&w, step(pos, front)) else { continue };
        let room = foundry::room(&w, target);
        let inv = w.inventory(source);
        let Some(out) = inv.find_group("output") else { continue };
        for i in 0..out.len() {
            let s = out.get(i);
            let Some((metal, mb)) = (!s.is_empty()).then(|| metals::melts(s.item)).flatten() else { continue };
            if mb > room {
                continue;
            }
            out.set(i, s.shrink(1));
            foundry::fill(&w, target, metal, mb);
            let m = (metal + 1).to_string();
            let f = FLOW_STEPS.to_string();
            for p in path {
                w.set_prop(p, "metal", &m);
                w.set_prop(p, "flow", &f);
                w.schedule(p, FLOW_TICKS);
            }
            break;
        }
    }
}
