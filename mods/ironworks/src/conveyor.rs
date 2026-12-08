//! Conveyor belts and extractors.
//!
//! - **Conveyor belt**: a flat belt that carries dropped items the way it was laid (away from
//!   the player who placed it). At its end it feeds the machine in front of it: the press, the
//!   boiler, a furnace, any part of a formed multiblock, a chest. Each item goes to the slot that
//!   fits it (a mold to the mold slot, fuel to the fuel slot, a bucket to the bucket slot, the
//!   rest to the input); when the machine is full the items wait at the end of the belt.
//! - **Extractor**: placed against a machine, it pulls what the machine made (its output, slag
//!   and empty buckets; anything at all from a chest) out of the side facing it and drops it on
//!   the belt, or the floor, on its other side.

use base_api::FUEL;
use weft_sdk::*;

use crate::TAB;
use crate::multiblock::{self, fits, put};

pub static CONVEYOR: Block = Block::named("conveyor_belt");
pub static EXTRACTOR: Block = Block::named("extractor");
static CONVEYOR_ENTITY: Entity = Entity::named("conveyor_belt");
static EXTRACTOR_ENTITY: Entity = Entity::named("extractor");
static BELT: Component<u32> = Component::named("ironworks:belt");
static EXTRACT: Component<u32> = Component::named("ironworks:extract");

static MOLDS: Tag = Tag::named("press_molds");
static BLAST_FUEL: Tag = Tag::named("blast_fuel");

/// Blocks per second along the belt; the texture scrolls as fast (2 pixels a tick).
const SPEED: f64 = 2.5;
/// How high the belt is, in 1/16.
const BELT_H: f32 = 3.0;
/// Ticks between pulls of an extractor, and how many items each pull takes.
const EXTRACT_TICKS: u32 = 20;
const EXTRACT_COUNT: u32 = 8;

/// Groups a machine takes items in, and the ones it gives them out of.
const IN_GROUPS: [&str; 6] = ["mold", "fuel", "fuel_in", "bucket_in", "charge", "input"];
const OUT_GROUPS: [&str; 4] = ["output", "slag", "bucket_out", "result"];

pub fn register(r: &mut Registry) {
    let h = BELT_H;
    r.block(&CONVEYOR)
        .facing(Facings::HORIZONTAL, Toward::Player)
        .states(move |p, s| {
            // The belt runs away from the player: its "facing" is toward them.
            let run = p.facing().opposite();
            let top = format!("conveyor_{}", run.name());
            let side = ("conveyor_side", [0.0, 16.0 - h, 16.0, 16.0]);
            let bottom = ("conveyor_bottom", [0.0, 0.0, 16.0, 16.0]);
            s.model_box_faces([0.0, 0.0, 0.0], [16.0, h, 16.0], [side, side, bottom, (&top, [0.0, 0.0, 16.0, 16.0]), side, side])
                .collision([0.0, 0.0, 0.0], [16.0, h, 16.0])
        })
        .hardness(1.0)
        .mineable("pickaxe")
        .tab(&TAB);
    drop(r.entity(&CONVEYOR_ENTITY).flags(abi::entity_flags::NO_GRAVITY | abi::entity_flags::INVULNERABLE));
    r.entity_component(&BELT, 0, 0);
    r.attach(&CONVEYOR_ENTITY, &BELT);
    r.block_entity(&CONVEYOR, &CONVEYOR_ENTITY, 0);
    r.system(&BELT, tick_belts);

    r.block(&EXTRACTOR)
        .facing(Facings::HORIZONTAL, Toward::Player)
        // Only for the picture: whether the last pull moved anything.
        .prop("running", ["false", "true"])
        .states(|p, s| {
            let mut f = ["extractor_side"; 6];
            f[Dir::Up.face() as usize] = "extractor_top";
            f[Dir::Down.face() as usize] = "extractor_top";
            f[p.facing().face() as usize] = if p.is("running", "true") { "extractor_front_running" } else { "extractor_front" };
            f[p.facing().opposite().face() as usize] = "extractor_back";
            s.faces(f)
        })
        .hardness(3.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .tab(&TAB);
    drop(r.entity(&EXTRACTOR_ENTITY).flags(abi::entity_flags::NO_GRAVITY | abi::entity_flags::INVULNERABLE));
    r.entity_component(&EXTRACT, 0, abi::component_flags::SAVE);
    r.attach(&EXTRACTOR_ENTITY, &EXTRACT);
    r.block_entity(&EXTRACTOR, &EXTRACTOR_ENTITY, 0);
    r.system(&EXTRACT, tick_extractors);
}

fn facing(w: &World, pos: [i32; 3]) -> Option<Dir> {
    w.prop(pos, "facing").and_then(Dir::from_name)
}

fn step(pos: [i32; 3], d: Dir) -> [i32; 3] {
    let o = d.offset();
    [pos[0] + o[0], pos[1] + o[1], pos[2] + o[2]]
}

fn is_belt(w: &World, pos: [i32; 3]) -> bool {
    CONVEYOR.is(w.get(pos))
}

/// Dropped items lying in the cell `pos`.
fn items_in(w: &World, pos: [i32; 3]) -> Vec<(u64, EntityState)> {
    let c = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    w.near(c, 1.0, None)
        .into_iter()
        .filter(|&id| !w.item_stack(id).is_empty())
        .filter_map(|id| Some((id, w.entity(id)?)))
        .filter(|(_, e)| {
            e.pos[0].floor() as i32 == pos[0] && e.pos[2].floor() as i32 == pos[2] && e.pos[1] >= pos[1] as f64 - 0.1 && e.pos[1] < pos[1] as f64 + 0.7
        })
        .collect()
}

fn tick_belts(b: &mut SystemBatch<u32>) {
    let w = b.world();
    for (id, _, _) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let Some(run) = facing(&w, pos).map(Dir::opposite) else { continue };
        let o = run.offset();
        let ahead = step(pos, run);
        let target = if is_belt(&w, ahead) { 0 } else { multiblock::item_owner(&w, ahead) };
        let target = if target != 0 && w.inventory(target).size() > 0 { target } else { 0 };
        for (item, mut e) in items_in(&w, pos) {
            // How far along the belt it is, 0 at the back edge to 1 at the front.
            let along = if o[0] != 0 {
                let x = e.pos[0] - pos[0] as f64;
                if o[0] > 0 { x } else { 1.0 - x }
            } else {
                let z = e.pos[2] - pos[2] as f64;
                if o[2] > 0 { z } else { 1.0 - z }
            };
            if target != 0 && along > 0.7 {
                let stack = w.item_stack(item);
                let left = feed(&w, target, stack);
                if left.count != stack.count {
                    w.remove(item);
                    if !left.is_empty() {
                        w.spawn_item(e.pos, left);
                    }
                    continue;
                }
            }
            // Along the belt, and toward its middle across it.
            let mut v = [0.0, e.vel[1], 0.0];
            let full = target != 0 && along > 0.7;
            for a in [0, 2] {
                if o[a] != 0 {
                    v[a] = if full { 0.0 } else { o[a] as f64 * SPEED };
                } else {
                    v[a] = (pos[a] as f64 + 0.5 - e.pos[a]) * 4.0;
                }
            }
            e.vel = v;
            w.set_entity(item, &e);
        }
    }
}

/// Puts `stack` into the slots of `owner` that take it; returns what did not fit.
pub fn feed(w: &World, owner: u64, mut stack: ItemStack) -> ItemStack {
    let inv = w.inventory(owner);
    let groups: Vec<_> = IN_GROUPS.iter().filter_map(|g| Some((*g, inv.find_group(g)?))).collect();
    let machine = groups.iter().any(|(g, _)| *g == "input") || inv.find_group("output").is_some();
    if !machine {
        // A chest, a barrel: anywhere.
        return inv.insert(stack);
    }
    let name = item_name(stack.item);
    let is_bucket = name.ends_with("_bucket");
    let fuel = FUEL.on_item(stack.item).is_some_and(|t| t > 0);
    let blast_fuel = BLAST_FUEL.on_item(stack.item);
    let blast = block_name(w.get(w.entity(owner).map_or([0; 3], |e| e.block_pos()))).ends_with("blast_furnace");
    for (g, slots) in groups {
        let (ok, limit) = match g {
            "mold" => (MOLDS.on_item(stack.item), 1),
            "fuel" => (if blast { blast_fuel } else { fuel && !is_bucket }, 64),
            "fuel_in" | "bucket_in" => (is_bucket, 1),
            "charge" => (crate::fist::capacity(stack.item).is_some(), 1),
            _ => (!is_bucket && !MOLDS.on_item(stack.item), 64),
        };
        if !ok {
            continue;
        }
        for i in 0..slots.len() {
            if stack.is_empty() {
                return stack;
            }
            let s = slots.get(i);
            let room = limit.min(max_stack(stack.item)).saturating_sub(if s.is_empty() { 0 } else { s.count });
            let n = room.min(stack.count);
            if n == 0 {
                continue;
            }
            let part = ItemStack { count: n, ..stack };
            if !fits(s, part) {
                continue;
            }
            slots.set(i, put(s, part));
            stack = stack.shrink(n);
        }
    }
    stack
}

fn tick_extractors(b: &mut SystemBatch<u32>) {
    let w = b.world();
    for (id, wait, ticks) in b.iter_mut() {
        *wait += ticks;
        if *wait < EXTRACT_TICKS {
            continue;
        }
        *wait = 0;
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let moved = extract(&w, pos);
        let want = if moved { "true" } else { "false" };
        if w.prop(pos, "running") != Some(want) {
            w.set_prop(pos, "running", want);
        }
    }
}

/// One pull: moves a stack from the machine behind onto the belt in front; whether it did.
fn extract(w: &World, pos: [i32; 3]) -> bool {
    let Some(front) = facing(w, pos) else { return false };
    let out = step(pos, front);
    if w.flags(out) & abi::block_flags::REPLACEABLE == 0 && !is_belt(w, out) {
        return false;
    }
    let source = multiblock::item_owner(w, step(pos, front.opposite()));
    if source == 0 {
        return false;
    }
    let Some(stack) = take(w, source, EXTRACT_COUNT) else { return false };
    let o = front.offset();
    let at = [out[0] as f64 + 0.5 - o[0] as f64 * 0.3, out[1] as f64 + 0.25, out[2] as f64 + 0.5 - o[2] as f64 * 0.3];
    w.spawn_item(at, stack);
    // No toss: straight out onto the belt.
    for item in w.near(at, 0.4, None) {
        if w.item_stack(item) == stack {
            if let Some(mut e) = w.entity(item) {
                if e.age == 0 {
                    e.vel = [o[0] as f64 * 2.0, 0.0, o[2] as f64 * 2.0];
                    w.set_entity(item, &e);
                }
            }
        }
    }
    true
}

/// Up to `n` items out of `owner`: from a machine's output slots, else (a chest) from anywhere.
fn take(w: &World, owner: u64, n: u32) -> Option<ItemStack> {
    let inv = w.inventory(owner);
    let outs: Vec<_> = OUT_GROUPS.iter().filter_map(|g| inv.find_group(g)).collect();
    if !outs.is_empty() {
        for g in outs {
            for i in 0..g.len() {
                let s = g.get(i);
                if !s.is_empty() {
                    let k = s.count.min(n);
                    g.set(i, s.shrink(k));
                    return Some(ItemStack { count: k, ..s });
                }
            }
        }
        return None;
    }
    // A machine with inputs only gives nothing; a chest gives anything.
    if IN_GROUPS.iter().any(|g| inv.find_group(g).is_some()) {
        return None;
    }
    for i in 0..inv.size() {
        let s = inv.get(i);
        if !s.is_empty() {
            let k = s.count.min(n);
            inv.set(i, s.shrink(k));
            return Some(ItemStack { count: k, ..s });
        }
    }
    None
}
