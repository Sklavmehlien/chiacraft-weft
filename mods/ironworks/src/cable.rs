//! Thin conduits that never fill a whole block: an electric cable, a steam pipe, and both of them
//! side by side in one block (the steam cable).
//!
//! Each kind keeps to its own lane, so the two fit together without touching: the cable runs
//! thin in the upper corner of the block, the steam pipe thick through the lower part. Use a steam
//! pipe on a cable (or a cable on a steam pipe) and the block holds both; break it and both drop.
//!
//! The cable carries energy through the engine's network (`conductor` tag), so every mod's
//! generators and machines work with it. Steam goes its own way: boilers push it through
//! steam-carrying blocks to whatever takes steam (`crate::steam`). Each lane reaches an arm out
//! to the neighbors that take part in it; the neighbors are left exactly as they are.

use weft_sdk::*;

use crate::TAB;

pub static CABLE: Block = Block::named("cable");
pub static STEAM_PIPE: Block = Block::named("steam_pipe");
pub static STEAM_CABLE: Block = Block::named("steam_cable");
static CABLE_ITEM: Item = Item::named("cable");
static PIPE_ITEM: Item = Item::named("steam_pipe");
static CONDUCTOR: Tag = Tag::named("conductor");

/// One property per side, in `Dir` order (-X, +X, -Y, +Y, -Z, +Z): the power lane's arms.
const SIDES: [&str; 6] = ["west", "east", "down", "up", "north", "south"];
/// The steam lane's arms.
const STEAM_SIDES: [&str; 6] = ["steam_west", "steam_east", "steam_down", "steam_up", "steam_north", "steam_south"];

/// A lane: its core runs from `lo` to `hi` (1/16 block) on every axis.
#[derive(Clone, Copy)]
struct Lane {
    lo: f32,
    hi: f32,
    texture: &'static str,
}
const POWER: Lane = Lane { lo: 10.0, hi: 13.0, texture: "cable" };
const GOLD: Lane = Lane { lo: 10.0, hi: 13.0, texture: "gold_wire" };
const SILVER: Lane = Lane { lo: 9.5, hi: 13.5, texture: "silver_wire" };

/// The wire tiers: energy per tick a network carries at most, through its weakest wire.
pub const COPPER_LIMIT: u32 = 128;
pub const GOLD_LIMIT: u32 = 512;
pub const SILVER_LIMIT: u32 = 2048;

pub static GOLD_WIRE: Block = Block::named("gold_wire");
pub static SILVER_WIRE: Block = Block::named("silver_wire");
const STEAM: Lane = Lane { lo: 2.0, hi: 8.0, texture: "steam_pipe" };

pub fn register(r: &mut Registry) {
    let mut b = r.block(&CABLE);
    for side in SIDES {
        b = b.prop(side, ["false", "true"]);
    }
    b.states(|p, s| lane(s, p, POWER, &SIDES))
        .tag("conductor")
        .tag("cables")
        .set(&CONDUCTOR_LIMIT, COPPER_LIMIT)
        .hardness(0.5)
        .mineable("pickaxe")
        .on_use(|u| merge(u, &PIPE_ITEM))
        // Looked at again a tick later, once whatever changed next to it has its block entity.
        .on_placed(|w, change| w.schedule(change.pos, 1))
        .on_neighbor(|e| e.world().schedule(e.pos(), 1))
        .on_scheduled(|e| connect(&e.world(), e.pos()))
        .tab(&TAB);

    let mut b = r.block(&STEAM_PIPE);
    for side in STEAM_SIDES {
        b = b.prop(side, ["false", "true"]);
    }
    b.states(|p, s| lane(s, p, STEAM, &STEAM_SIDES))
        .tag("steam_pipes")
        .hardness(0.5)
        .mineable("pickaxe")
        .on_use(|u| merge(u, &CABLE_ITEM))
        .on_placed(|w, change| w.schedule(change.pos, 1))
        .on_neighbor(|e| e.world().schedule(e.pos(), 1))
        .on_scheduled(|e| connect(&e.world(), e.pos()))
        .tab(&TAB);

    // The higher tiers: power only, they don't share a block with a steam pipe.
    for (wire, l, limit) in [(&GOLD_WIRE, GOLD, GOLD_LIMIT), (&SILVER_WIRE, SILVER, SILVER_LIMIT)] {
        let mut b = r.block(wire);
        for side in SIDES {
            b = b.prop(side, ["false", "true"]);
        }
        b.states(move |p, s| lane(s, p, l, &SIDES))
            .tag("conductor")
            .tag("cables")
            .set(&CONDUCTOR_LIMIT, limit)
            .hardness(0.5)
            .mineable("pickaxe")
            .on_placed(|w, change| w.schedule(change.pos, 1))
            .on_neighbor(|e| e.world().schedule(e.pos(), 1))
            .on_scheduled(|e| connect(&e.world(), e.pos()))
            .tab(&TAB);
    }

    // Both lanes; never an item of its own: made by putting one into the other.
    let mut b = r.block(&STEAM_CABLE);
    for side in SIDES.iter().chain(STEAM_SIDES.iter()) {
        b = b.prop(side, ["false", "true"]);
    }
    b.states(|p, s| lane(lane(s, p, POWER, &SIDES), p, STEAM, &STEAM_SIDES))
        .tag("conductor")
        .tag("cables")
        .set(&CONDUCTOR_LIMIT, COPPER_LIMIT)
        .tag("steam_pipes")
        .hardness(0.5)
        .mineable("pickaxe")
        .drops("cable", 1)
        .on_broken(|w, change| {
            let p = change.pos;
            w.spawn_item([p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5], ItemStack::new(PIPE_ITEM.id(), 1));
        })
        .on_placed(|w, change| w.schedule(change.pos, 1))
        .on_neighbor(|e| e.world().schedule(e.pos(), 1))
        .on_scheduled(|e| connect(&e.world(), e.pos()))
        .tab(&TAB);
}

/// A lane's core, and an arm toward each side whose property is on.
fn lane<'s>(mut s: State<'s>, p: &Props, l: Lane, sides: &[&str; 6]) -> State<'s> {
    s = s
        .texture(l.texture)
        .model_box_faces([l.lo; 3], [l.hi; 3], faces(l.texture, [l.lo; 3], [l.hi; 3]))
        .collision([l.lo; 3], [l.hi; 3]);
    for d in Dir::ALL {
        if p.is(sides[d as usize], "true") {
            let (lo, hi) = arm(d, l);
            s = s.model_box_faces(lo, hi, faces(l.texture, lo, hi)).collision(lo, hi);
        }
    }
    s
}

/// Every face of a box showing `texture`, each the part of the picture the face covers.
fn faces(texture: &str, lo: [f32; 3], hi: [f32; 3]) -> [(&str, [f32; 4]); 6] {
    let (u0, u1) = (lo[0], hi[0]);
    let side_z = [lo[2], 16.0 - hi[1], hi[2], 16.0 - lo[1]];
    let side_x = [u0, 16.0 - hi[1], u1, 16.0 - lo[1]];
    let flat = [lo[0], lo[2], hi[0], hi[2]];
    [(texture, side_z), (texture, side_z), (texture, flat), (texture, flat), (texture, side_x), (texture, side_x)]
}

/// The arm from a lane's core out to side `d`, in 1/16 block.
fn arm(d: Dir, l: Lane) -> ([f32; 3], [f32; 3]) {
    let (lo, hi) = (l.lo, l.hi);
    match d {
        Dir::West => ([0.0, lo, lo], [lo, hi, hi]),
        Dir::East => ([hi, lo, lo], [16.0, hi, hi]),
        Dir::Down => ([lo, 0.0, lo], [hi, lo, hi]),
        Dir::Up => ([lo, hi, lo], [hi, 16.0, hi]),
        Dir::North => ([lo, lo, 0.0], [hi, hi, lo]),
        Dir::South => ([lo, lo, hi], [hi, hi, 16.0]),
    }
}

/// Using the other conduit's item on this one puts both into the block.
fn merge(u: &mut Use, other: &Item) -> bool {
    let w = u.world();
    let player = u.player();
    let slot = w.selected_slot(player);
    let inv = w.inventory(player);
    let held = inv.get(slot);
    if held.is_empty() || held.item != other.id() {
        return false;
    }
    let pos = u.pos();
    let before = w.get(pos);
    let mut next = STEAM_CABLE.id();
    // Keep the arms the block already had.
    for side in SIDES.iter().chain(STEAM_SIDES.iter()) {
        if state_prop(before, side) == Some("true") {
            next = state_with(next, side, "true").unwrap_or(next);
        }
    }
    w.set(pos, next);
    if !w.creative(player) {
        inv.set(slot, held.shrink(1));
    }
    w.schedule(pos, 1);
    true
}

/// Whether the block at `p` is part of the energy network: a cable of any mod, or a machine
/// that stores energy.
fn joins_power(w: &World, p: [i32; 3]) -> bool {
    let Some(state) = w.get_loaded(p) else { return false };
    if CONDUCTOR.on_block(state) {
        return true;
    }
    let id = w.block_entity(p);
    id != 0 && w.energy(id).is_some()
}

/// Whether steam can go between a pipe and the block at `p`.
pub fn carries_steam(state: u32) -> bool {
    STEAM_PIPE.is(state) || STEAM_CABLE.is(state)
}

fn joins_steam(w: &World, p: [i32; 3]) -> bool {
    let Some(state) = w.get_loaded(p) else { return false };
    carries_steam(state) || crate::steam::steam_block(w, p, state)
}

fn connect(w: &World, pos: [i32; 3]) {
    let state = w.get(pos);
    let (power, steam) = if CABLE.is(state) || GOLD_WIRE.is(state) || SILVER_WIRE.is(state) {
        (true, false)
    } else if STEAM_PIPE.is(state) {
        (false, true)
    } else if STEAM_CABLE.is(state) {
        (true, true)
    } else {
        return;
    };
    for d in Dir::ALL {
        let o = d.offset();
        let near = [pos[0] + o[0], pos[1] + o[1], pos[2] + o[2]];
        let set = |prop: &str, on: bool| {
            let want = if on { "true" } else { "false" };
            if w.prop(pos, prop) != Some(want) {
                w.set_prop(pos, prop, want);
            }
        };
        if power {
            set(SIDES[d as usize], joins_power(w, near));
        }
        if steam {
            set(STEAM_SIDES[d as usize], joins_steam(w, near));
        }
    }
}
