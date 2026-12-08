//! Treated wood and the treated boat.
//!
//! - **Treated planks**: planks soaked in creosote. Water does not get into them, so a hull of
//!   them glides: the boat slows down far less than a wooden one once you let go.
//! - **Treated boat**: a 3 x 2 deck of treated planks with a helm, put on water from its item.
//!   It is a moving structure, so you walk around on it, and can put blocks on its deck (a chest,
//!   an engine). The hull always faces the way it was put down; it goes where its helmsman looks.
//! - **Helm**: use it to take the helm (WASD steer relative to where you look; sneak lets go).
//!   Break the helm to pick the whole boat up again (with what is on its deck).
//! - **Boat engines**, put on the deck: the **coal engine** burns any furnace fuel used on it;
//!   the **steam boat engine** is filled from steam canisters charged at a boiler. Each makes
//!   the boat faster while it has something in it, and uses it up while the boat is driven.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use base_api::FUEL;
use weft_sdk::*;

use crate::TAB;
use crate::fist::{self, CANISTER};

pub static TREATED_PLANKS: Block = Block::named("treated_planks");
pub static HELM: Block = Block::named("boat_helm");
pub static COAL_ENGINE: Block = Block::named("boat_coal_engine");
pub static STEAM_ENGINE: Block = Block::named("boat_steam_engine");
pub static BOAT_ITEM: Item = Item::named("treated_boat");
pub static BOAT: Entity = Entity::named("treated_boat");
static HULL: Template = Template::named("treated_hull");
static WATER: Block = Block::named("base:water");

value! {
    #[derive(Default)]
    pub struct BoatState {
        /// The player at the helm, 0 for nobody.
        pub driver: u64,
        /// `key::*` held by the driver.
        pub keys: u32,
        /// Ticks driven since the engines last used up a level.
        pub burn: u32,
        /// Engines running now (coal, steam), for the HUD.
        pub coal: u32,
        pub steam: u32,
        /// The player who broke the helm: the boat goes into their inventory next tick.
        pub pickup: u64,
    }
}
pub static BOAT_STATE: Component<BoatState> = Component::named("ironworks:boat");

/// Server to client: you took the helm (1) or let go (0).
static STEER: Channel<u32> = Channel::named("boat_steer");
/// Client to server: the steering keys held now.
static DRIVE: Channel<u32> = Channel::named("boat_drive");
static BOAT_HUD: HudElement = HudElement::named("treated_boat");

mod key {
    pub const FORWARD: u32 = 1;
    pub const BACK: u32 = 2;
    pub const LEFT: u32 = 4;
    pub const RIGHT: u32 = 8;
    pub const LET_GO: u32 = 16;
}

/// Hull cells: x -1..=1, z -1..=0 at y 0; the helm stands on it at (0, 1, 0).
const HULL_MIN: [i32; 3] = [-1, 0, -1];
const HULL_MAX: [i32; 3] = [1, 0, 0];
const HELM_AT: [i32; 3] = [0, 1, 0];
/// Where on the body engines are looked for: the deck and a block above it.
const DECK: ([i32; 3], [i32; 3]) = ([-1, 1, -1], [1, 2, 0]);
/// How deep the hull sits: its bottom this far below the water's top block's top.
const DRAFT: f64 = 0.35;

/// Blocks per second: rowing by hand, and what each kind of engine adds.
const BASE_SPEED: f64 = 4.0;
const COAL_SPEED: f64 = 5.0;
const STEAM_SPEED: f64 = 7.0;
/// Share of the gap to the wished speed closed per tick; speed kept per tick with nobody at the
/// helm (the treated hull glides far), and with a helmsman holding no keys (they ease it to a stop).
const ACCEL: f64 = 0.06;
const GLIDE: f64 = 0.96;
const EASE: f64 = 0.95;
/// Engine levels: fuel ticks per coal level, steam per steam level, driving ticks per level.
const FUEL_PER_LEVEL: u32 = 800;
const COAL_LEVELS: u32 = 8;
const STEAM_PER_LEVEL: u32 = 400;
const STEAM_LEVELS: u32 = 10;
const TICKS_PER_LEVEL: u32 = 400;

const FREEZE: &str = "ironworks:at_helm";

/// Client: steering now, and the keys last sent.
static STEERING: AtomicBool = AtomicBool::new(false);
static SENT: AtomicU32 = AtomicU32::new(0);

pub fn register(r: &mut Registry) {
    r.block(&TREATED_PLANKS)
        .texture("treated_planks")
        .hardness(2.5)
        .mineable("axe")
        .tag("planks/treated")
        .tab(&TAB);

    r.block(&HELM)
        .texture("boat_helm")
        .model_box([7.0, 0.0, 7.0], [9.0, 10.0, 9.0])
        .model_box([2.0, 6.0, 7.5], [14.0, 7.0, 8.5])
        .model_box([2.0, 15.0, 7.5], [14.0, 16.0, 8.5])
        .model_box([2.0, 7.0, 7.5], [3.0, 15.0, 8.5])
        .model_box([13.0, 7.0, 7.5], [14.0, 15.0, 8.5])
        .model_box([7.5, 7.0, 7.5], [8.5, 15.0, 8.5])
        .collision([6.0, 0.0, 6.0], [10.0, 16.0, 10.0])
        .hardness(1.5)
        .mineable("axe")
        .on_use(use_helm)
        // Breaking it picks up the boat, helm and all (on the boat's next tick, out in the world).
        .drops_nothing()
        .on_broken(|w, change| {
            if let Some(boat) = boat_of(w, change.pos) {
                if let Some(s) = w.component_mut(boat, &BOAT_STATE) {
                    s.pickup = change.player.max(1);
                }
            }
        })
        .tab(&TAB);

    r.block(&COAL_ENGINE)
        .facing(Facings::HORIZONTAL, Toward::Player)
        .prop("fuel", 0..=COAL_LEVELS)
        .states(|p, s| {
            let mut f = ["boat_coal_engine_side"; 6];
            f[Dir::Up.face() as usize] = "boat_coal_engine_top";
            f[Dir::Down.face() as usize] = "boat_engine_bottom";
            f[p.facing().face() as usize] = if p.is("fuel", "0") { "boat_coal_engine_front" } else { "boat_coal_engine_front_lit" };
            let s = s.faces(f);
            if p.is("fuel", "0") { s } else { s.light_rgb(12, 8, 4) }
        })
        .hardness(3.0)
        .mineable("pickaxe")
        .on_use(use_coal_engine)
        .tab(&TAB);
    r.block(&STEAM_ENGINE)
        .facing(Facings::HORIZONTAL, Toward::Player)
        .prop("steam", 0..=STEAM_LEVELS)
        .states(|p, s| {
            let mut f = ["boat_steam_engine_side"; 6];
            f[Dir::Up.face() as usize] = "boat_steam_engine_top";
            f[Dir::Down.face() as usize] = "boat_engine_bottom";
            f[p.facing().face() as usize] = "boat_steam_engine_front";
            s.faces(f)
        })
        .hardness(3.0)
        .mineable("pickaxe")
        .on_use(use_steam_engine)
        .tab(&TAB);

    r.template(&HULL)
        .fill("ironworks:treated_planks", HULL_MIN, HULL_MAX)
        .fill("ironworks:boat_helm", HELM_AT, HELM_AT);
    r.entity_component(&BOAT_STATE, BoatState::default(), abi::component_flags::SAVE);
    r.entity(&BOAT)
        .no_egg()
        .health(100.0)
        .invulnerable()
        .solid()
        .kinematic()
        .carry_height(3.0)
        .blocks(&HULL)
        .attach(&BOAT_STATE)
        .on_tick(|t| {
            let w = t.world();
            for &id in t.ids() {
                tick_boat(&w, id);
            }
        });
    r.item(&BOAT_ITEM).texture("treated_boat").max_stack(1).on_use(place_boat).tab(&TAB);

    r.packet(&DRIVE, |p, keys| {
        let w = p.world();
        let Some(me) = w.entity(p.player()) else { return };
        for boat in w.near(me.pos, 8.0, Some(&BOAT)) {
            if let Some(s) = w.component_mut(boat, &BOAT_STATE) {
                if s.driver == p.player() {
                    s.keys = keys;
                }
            }
        }
    });

    // Client: while steering, the steering keys go to the server whenever they change.
    r.client_packet(&STEER, |_, on| {
        STEERING.store(on != 0, Ordering::Relaxed);
        SENT.store(0, Ordering::Relaxed);
    });
    r.client_frame(|c| {
        if !STEERING.load(Ordering::Relaxed) {
            return;
        }
        let mut k = 0;
        for (key, bit) in [
            (&keys::FORWARD, key::FORWARD),
            (&keys::BACK, key::BACK),
            (&keys::LEFT, key::LEFT),
            (&keys::RIGHT, key::RIGHT),
            (&keys::SNEAK, key::LET_GO),
        ] {
            if c.held(key) {
                k |= bit;
            }
        }
        if SENT.swap(k, Ordering::Relaxed) != k {
            c.send(&DRIVE, &k);
        }
    });
    r.hud_element(&BOAT_HUD, hud_anchor::HOTBAR_RIGHT, 1, |ui| {
        ui.column(S::col().w(230.0), |ui| {
            ui.text_bind(|_, out| {
                if STEERING.load(Ordering::Relaxed) {
                    out.set("ironworks.boat.steering", &[]);
                } else {
                    out.set("ironworks.hud.blank", &[]);
                }
            })
        });
    });
}

// ------------------------------------------------------------------------------ the hull

/// Places a boat on the water the player looks at.
fn place_boat(u: &mut ItemUse) -> bool {
    let w = u.world();
    let player = u.player();
    let Some(hit) = w.look_at(player, 6.0, true) else { return false };
    if hit.frame != 0 || !WATER.is(hit.state) {
        return false;
    }
    // The top water block there.
    let mut top = hit.pos;
    while WATER.is(w.get([top[0], top[1] + 1, top[2]])) {
        top[1] += 1;
    }
    for x in HULL_MIN[0]..=HULL_MAX[0] {
        for z in HULL_MIN[2]..=HULL_MAX[2] {
            let (under, over) = ([top[0] + x, top[1], top[2] + z], [top[0] + x, top[1] + 1, top[2] + z]);
            if !WATER.is(w.get(under)) || w.flags(over) & abi::block_flags::SOLID != 0 {
                return false;
            }
        }
    }
    let at = [top[0] as f64 + 0.5, top[1] as f64 + 1.0 - DRAFT, top[2] as f64 + 0.5];
    if w.spawn(&BOAT, at) == 0 {
        return false;
    }
    if !w.creative(player) {
        u.set_stack(u.stack().shrink(1));
    }
    true
}

/// The world cell under body block (`x`, 0, `z`) of a boat at `pos`.
fn cell(pos: [f64; 3], x: i32, y: i32, z: i32) -> [i32; 3] {
    [(pos[0] + x as f64).round() as i32, pos[1].floor() as i32 + y, (pos[2] + z as f64).round() as i32]
}

/// Whether a boat at `pos` floats there: water under every hull cell, room above.
fn afloat(w: &World, pos: [f64; 3]) -> bool {
    (HULL_MIN[0]..=HULL_MAX[0]).all(|x| {
        (HULL_MIN[2]..=HULL_MAX[2]).all(|z| {
            // Hull cells reach from a little before to a little past the cell they are centered on.
            [-0.45, 0.45].iter().all(|&dx: &f64| {
                [-0.45, 0.45].iter().all(|&dz: &f64| {
                    let p = [pos[0] + dx, pos[1], pos[2] + dz];
                    let (under, over) = (cell(p, x, 0, z), cell(p, x, 1, z));
                    WATER.is(w.get(under)) && w.flags(over) & abi::block_flags::SOLID == 0
                })
            })
        })
    })
}

/// Body cells of the deck where engines may stand.
fn deck() -> impl Iterator<Item = [i32; 3]> {
    let (lo, hi) = DECK;
    (lo[0]..=hi[0]).flat_map(move |x| (lo[1]..=hi[1]).flat_map(move |y| (lo[2]..=hi[2]).map(move |z| [x, y, z])))
}

fn level(state: u32, prop: &str) -> u32 {
    state_prop(state, prop).and_then(|v| v.parse().ok()).unwrap_or(0)
}

fn release(w: &World, s: &mut BoatState) {
    if s.driver != 0 {
        w.remove_modifier(s.driver, &attribute::MOVEMENT_SPEED, FREEZE);
        w.send(s.driver, &STEER, &0);
    }
    s.driver = 0;
    s.keys = 0;
}

fn tick_boat(w: &World, id: u64) {
    let Some(mut st) = w.entity(id) else { return };
    let mut s = w.component(id, &BOAT_STATE).cloned().unwrap_or_default();
    if s.pickup != 0 {
        release(w, &mut s);
        pick_up(w, id, s.pickup);
        return;
    }

    // The helmsman left, went away or let go.
    if s.driver != 0 {
        let gone = w.entity(s.driver).is_none_or(|d| {
            let (dx, dz) = (d.pos[0] - st.pos[0], d.pos[2] - st.pos[2]);
            dx * dx + dz * dz > 16.0 || d.pos[1] < st.pos[1] - 1.0 || d.health <= 0.0
        });
        if gone || s.keys & key::LET_GO != 0 {
            release(w, &mut s);
        }
    }

    // Engines with something in them.
    let (mut coal, mut steam) = (Vec::new(), Vec::new());
    for p in deck() {
        let Some(b) = w.structure_block(id, p) else { continue };
        if COAL_ENGINE.is(b) && level(b, "fuel") > 0 {
            coal.push((p, b));
        } else if STEAM_ENGINE.is(b) && level(b, "steam") > 0 {
            steam.push((p, b));
        }
    }
    s.coal = coal.len() as u32;
    s.steam = steam.len() as u32;

    // Where the helmsman wants to go, along the water.
    let mut wish = [0.0, 0.0];
    if s.driver != 0 {
        if let Some(d) = w.entity(s.driver) {
            let (f, r) = (
                (s.keys & key::FORWARD != 0) as i32 - (s.keys & key::BACK != 0) as i32,
                (s.keys & key::RIGHT != 0) as i32 - (s.keys & key::LEFT != 0) as i32,
            );
            let (sy, cy) = (d.yaw as f64).sin_cos();
            let v = [-sy * f as f64 + cy * r as f64, -cy * f as f64 - sy * r as f64];
            let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
            if len > 0.0 {
                let speed = BASE_SPEED + if coal.is_empty() { 0.0 } else { COAL_SPEED } + if steam.is_empty() { 0.0 } else { STEAM_SPEED };
                wish = [v[0] / len * speed, v[1] / len * speed];
            }
        }
    }
    let driving = wish != [0.0, 0.0];
    let mut v = [st.vel[0], st.vel[2]];
    for a in 0..2 {
        v[a] = if driving {
            v[a] + (wish[a] - v[a]) * ACCEL
        } else {
            v[a] * if s.driver != 0 { EASE } else { GLIDE }
        };
        if v[a].abs() < 0.1 {
            v[a] = 0.0;
        }
    }
    // Run aground: no going on, each way alone so it slides along a shore.
    let dt = 1.0 / 20.0;
    for a in 0..2 {
        let mut next = st.pos;
        next[if a == 0 { 0 } else { 2 }] += v[a] * dt;
        if v[a] != 0.0 && !afloat(w, next) {
            v[a] = 0.0;
        }
    }
    st.vel = [v[0], 0.0, v[1]];
    w.set_entity(id, &st);

    // Engines use up what is in them while driven.
    if driving && (!coal.is_empty() || !steam.is_empty()) {
        s.burn += 1;
        if s.burn >= TICKS_PER_LEVEL {
            s.burn = 0;
            for (p, b) in coal {
                let n = (level(b, "fuel") - 1).to_string();
                if let Some(nb) = state_with(b, "fuel", &n) {
                    w.set_structure_block(id, p, nb);
                }
            }
            for (p, b) in steam {
                let n = (level(b, "steam") - 1).to_string();
                if let Some(nb) = state_with(b, "steam", &n) {
                    w.set_structure_block(id, p, nb);
                }
            }
        }
        // Smoke from the coal engines, puffs from the steam ones.
        if st.age % 4 == 0 {
            for p in deck().filter(|p| w.structure_block(id, *p).is_some_and(|b| COAL_ENGINE.is(b) || STEAM_ENGINE.is(b))) {
                let b = w.structure_block(id, p).unwrap_or(0);
                let kind = if COAL_ENGINE.is(b) { "core:smoke" } else { "core:poof" };
                let at = [st.pos[0] + p[0] as f64, st.pos[1] + p[1] as f64 + 1.1, st.pos[2] + p[2] as f64];
                w.spawn_particles(&Particle::named(kind), at).count(1).spread(0.1).speed(0.02);
            }
        }
    }
    if let Some(c) = w.component_mut(id, &BOAT_STATE) {
        *c = s;
    }
}

// ------------------------------------------------------------------------------ deck blocks

/// The boat a deck block at `pos` (in the body's own blocks, as uses on it are) belongs to.
fn boat_of(w: &World, pos: [i32; 3]) -> Option<u64> {
    let c = [pos[0] as f64 + 0.5, pos[1] as f64, pos[2] as f64 + 0.5];
    w.near(c, 4.0, Some(&BOAT)).into_iter().next()
}

fn use_helm(u: &mut Use) -> bool {
    let w = u.world();
    let (pos, player) = (u.pos(), u.player());
    let Some(boat) = boat_of(&w, pos) else { return false };
    let mut s = w.component(boat, &BOAT_STATE).cloned().unwrap_or_default();
    if s.driver == player {
        release(&w, &mut s);
    } else if s.driver == 0 {
        s.driver = player;
        s.keys = 0;
        w.add_modifier(player, &attribute::MOVEMENT_SPEED, FREEZE, abi::attr_op::MUL_TOTAL, -1.0, 0);
        w.send(player, &STEER, &1);
    } else {
        return true;
    }
    if let Some(c) = w.component_mut(boat, &BOAT_STATE) {
        *c = s;
    }
    true
}

/// The boat back into the player's hands; what was built on its deck drops.
fn pick_up(w: &World, boat: u64, player: u64) {
    let Some(st) = w.entity(boat) else { return };
    let mut drops = vec![ItemStack::new(BOAT_ITEM.id(), 1)];
    for x in -3..=3 {
        for y in 0..=4 {
            for z in -3..=3 {
                let p = [x, y, z];
                let Some(b) = w.structure_block(boat, p) else { continue };
                let hull = (y == 0 && (HULL_MIN[0]..=HULL_MAX[0]).contains(&x) && (HULL_MIN[2]..=HULL_MAX[2]).contains(&z)) || p == HELM_AT;
                if hull || b == 0 || state_flags(b) & abi::block_flags::REPLACEABLE != 0 {
                    continue;
                }
                // The block's name without its properties.
                if let Some(item) = block_name(b).split('[').next().and_then(Item::lookup) {
                    drops.push(ItemStack::new(item, 1));
                }
            }
        }
    }
    w.remove(boat);
    // Into the player's inventory; what does not fit (or with no player) drops where the boat was.
    let me = w.entity(player).filter(|e| e.health > 0.0);
    let at = me.map_or([st.pos[0], st.pos[1] + 1.0, st.pos[2]], |e| [e.pos[0], e.pos[1] + 0.5, e.pos[2]]);
    for d in drops {
        let left = if me.is_some() { w.inventory(player).insert(d) } else { d };
        if !left.is_empty() {
            w.spawn_item(at, left);
        }
    }
}

fn held(w: &World, player: u64) -> (u32, ItemStack) {
    let slot = w.selected_slot(player);
    (slot, w.inventory(player).get(slot))
}

fn use_coal_engine(u: &mut Use) -> bool {
    let w = u.world();
    let (pos, player) = (u.pos(), u.player());
    let state = w.get(pos);
    let (slot, stack) = held(&w, player);
    let Some(ticks) = FUEL.on_item(stack.item).filter(|t| *t > 0) else { return false };
    let lv = level(state, "fuel");
    let add = (ticks / FUEL_PER_LEVEL).max(1);
    if lv + add > COAL_LEVELS && lv > 0 {
        return true;
    }
    let Some(next) = state_with(state, "fuel", &(lv + add).min(COAL_LEVELS).to_string()) else { return false };
    w.set(pos, next);
    if !w.creative(player) {
        w.inventory(player).set(slot, use_one(stack));
    }
    true
}

fn use_steam_engine(u: &mut Use) -> bool {
    let w = u.world();
    let (pos, player) = (u.pos(), u.player());
    let state = w.get(pos);
    let (slot, stack) = held(&w, player);
    if stack.item != CANISTER.id() {
        return false;
    }
    let lv = level(state, "steam");
    let n = (fist::steam(&stack) / STEAM_PER_LEVEL).min(STEAM_LEVELS - lv);
    if n == 0 {
        return true;
    }
    if let Some(next) = state_with(state, "steam", &(lv + n).to_string()) {
        w.set(pos, next);
        w.inventory(player).set(slot, fist::drained(stack, n * STEAM_PER_LEVEL));
    }
    true
}
