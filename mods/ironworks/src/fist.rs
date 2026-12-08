//! The steam fist: a gauntlet with a small steam tank, refilled in a boiler's charging slot.
//!
//! - **Punch mode**: hitting a mob blasts it far away (a jet of steam behind the blow).
//! - **Launch mode**: using it on the ground under you blasts the ground instead, which kicks you
//!   about three blocks into the air.
//!
//! - **Under a parachute** (launch mode): using it while gliding blasts you forward and up.
//!
//! Sneak and use it to switch modes. The durability bar is the steam gauge: the fist never wears
//! out, it only runs dry. A line next to the hotbar shows the mode and the steam while held.

use weft_sdk::*;

use crate::TAB;

pub static FIST_ITEM: Item = Item::named("steam_fist");
/// 0 punch, 1 launch.
static MODE: Component<u32> = Component::named("ironworks:fist_mode");
static FIST_HUD: HudElement = HudElement::named("steam_fist");
value! {
    /// A launch still pushing: the player, and pushes left.
    pub struct Kick { pub player: u64, pub left: u32 }
}
static KICK: Event<Kick> = Event::named("steam_kick");

/// Steam the fist holds, and what a punch and a launch cost.
pub const STEAM_MAX: u32 = 1_000;
const PUNCH_COST: u32 = 50;
const LAUNCH_COST: u32 = 100;
/// Blocks per second: away from the player and up for a punched mob; up for a launch (about
/// three blocks high under the game's gravity).
const PUNCH_AWAY: f64 = 26.0;
const PUNCH_UP: f64 = 8.0;
/// A player can only be pushed up about as fast as a jump at once, so the blast keeps pushing
/// for a few ticks.
const LAUNCH_UP: f64 = 8.0;
const LAUNCH_TICKS: u32 = 6;

const PUNCH: u32 = 0;
const LAUNCH: u32 = 1;

/// A canister of steam, filled at a boiler, for a boat's steam engine.
pub static CANISTER: Item = Item::named("steam_canister");
pub const CANISTER_MAX: u32 = 4_000;

/// Steam a full one of these items holds (the fist, the canister), else `None`.
pub fn capacity(item: u32) -> Option<u32> {
    if item == FIST_ITEM.id() {
        Some(STEAM_MAX)
    } else if item == CANISTER.id() {
        Some(CANISTER_MAX)
    } else {
        None
    }
}

/// Steam missing from a full one: the damage is the gauge.
pub fn missing(stack: &ItemStack) -> u32 {
    stack.damage().min(capacity(stack.item).unwrap_or(0))
}

pub fn steam(stack: &ItemStack) -> u32 {
    capacity(stack.item).unwrap_or(0) - missing(stack)
}

/// The same with `n` less steam in it.
pub fn drained(stack: ItemStack, n: u32) -> ItemStack {
    let m = (missing(&stack) + n).min(capacity(stack.item).unwrap_or(0));
    stack.with_damage(m)
}

/// The same with `n` more steam in it.
pub fn filled(stack: ItemStack, n: u32) -> ItemStack {
    stack.with_damage(missing(&stack).saturating_sub(n))
}

fn mode(stack: &ItemStack) -> u32 {
    MODE.stack_only(stack).unwrap_or(PUNCH)
}

/// Uses `cost` steam from the fist in `player`'s hand, if it holds that much (creative: always,
/// for free). Also undoes the wear the game puts on a held tool, so it never breaks.
fn spend(w: &World, player: u64, cost: u32) -> bool {
    let slot = w.selected_slot(player);
    let inv = w.inventory(player);
    let s = inv.get(slot);
    if w.creative(player) {
        return true;
    }
    if steam(&s) < cost {
        inv.set(slot, s.with_damage(missing(&s)));
        return false;
    }
    inv.set(slot, s.with_damage(missing(&s) + cost));
    true
}

fn held(w: &World, player: u64) -> Option<ItemStack> {
    let s = w.inventory(player).get(w.selected_slot(player));
    (!s.is_empty() && s.item == FIST_ITEM.id()).then_some(s)
}

fn puff(w: &World, at: [f64; 3], n: u32) {
    w.spawn_particles(&Particle::named("core:poof"), at).count(n).spread(0.4).speed(0.15);
}

pub fn register(r: &mut Registry) {
    r.stack_component(&MODE, 0);
    r.item(&CANISTER).texture("steam_canister").durability(CANISTER_MAX + 1).tab(&TAB);
    r.item(&FIST_ITEM)
        .texture("steam_fist")
        // The bar is the steam gauge; a little room past empty so a punch never breaks it.
        .durability(STEAM_MAX + 64)
        .attack_damage(4.0)
        .handheld()
        .on_use(use_fist)
        .tab(&TAB);

    // A punch in punch mode, with steam: the mob flies.
    r.on(&ENTITY_HURT, |b| {
        let w = b.world();
        for h in b.iter() {
            let (player, target) = (h.source, h.entity);
            let Some(stack) = held(&w, player) else { continue };
            if mode(&stack) != PUNCH || !spend(&w, player, PUNCH_COST) {
                continue;
            }
            let (Some(p), Some(t)) = (w.entity(player), w.entity(target)) else { continue };
            let (dx, dz) = (t.pos[0] - p.pos[0], t.pos[2] - p.pos[2]);
            let len = (dx * dx + dz * dz).sqrt();
            let (dx, dz) = if len > 1e-3 {
                (dx / len, dz / len)
            } else {
                let yaw = p.yaw as f64;
                (-yaw.sin(), -yaw.cos())
            };
            w.push(target, [dx * PUNCH_AWAY, PUNCH_UP, dz * PUNCH_AWAY]);
            puff(&w, [t.pos[0], t.pos[1] + 1.0, t.pos[2]], 8);
        }
    });

    r.on(&KICK, |b| {
        let w = b.world();
        for k in b.iter() {
            w.push(k.player, [0.0, LAUNCH_UP, 0.0]);
            if k.left > 1 {
                w.after(k.player, 1, &KICK, Kick { player: k.player, left: k.left - 1 });
            }
        }
    });

    r.hud_element(&FIST_HUD, hud_anchor::HOTBAR_RIGHT, 0, |ui| {
        ui.column(S::col().w(230.0), |ui| ui.text_bind(|v, out| {
            let selected = v.client().state().selected as usize;
            let stack = v.inventory_group("hotbar").get(selected).copied().unwrap_or_default();
            if stack.is_empty() || stack.item != FIST_ITEM.id() {
                out.set("ironworks.hud.blank", &[]);
                return;
            }
            let key = if mode(&stack) == LAUNCH { "ironworks.fist.launch_mode" } else { "ironworks.fist.punch_mode" };
            out.set(key, &[Arg::Int(steam(&stack) as i64), Arg::Int(STEAM_MAX as i64)]);
        }));
    });
}

fn use_fist(u: &mut ItemUse) -> bool {
    let w = u.world();
    let player = u.player();
    let Some(me) = w.entity(player) else { return false };
    let stack = u.stack();
    // Sneak + use: the other mode.
    if me.pose == abi::pose::CROUCH {
        let next = if mode(&stack) == PUNCH { LAUNCH } else { PUNCH };
        u.set_stack(stack.with(&MODE, next));
        puff(&w, [me.pos[0], me.pos[1] + 1.0, me.pos[2]], 3);
        return true;
    }
    // Under an open parachute: a blast forward and up.
    if mode(&stack) == LAUNCH && crate::parachute::gliding(player) {
        let cost = crate::parachute::BLAST_COST;
        if !w.creative(player) && steam(&stack) < cost {
            return false;
        }
        if crate::parachute::blast(&w, player) && !w.creative(player) {
            u.set_stack(stack.with_damage(missing(&stack) + cost));
        }
        return true;
    }
    if mode(&stack) != LAUNCH {
        return false;
    }
    // Launch: the ground right under the player, struck while standing on it.
    let Some((pos, _)) = u.target() else { return false };
    let below = pos[1] as f64 + 1.0 <= me.pos[1] + 0.01;
    let near = (pos[0] as f64 + 0.5 - me.pos[0]).abs() < 2.5 && (pos[2] as f64 + 0.5 - me.pos[2]).abs() < 2.5;
    if me.on_ground == 0 || !below || !near {
        return false;
    }
    if !w.creative(player) {
        if steam(&stack) < LAUNCH_COST {
            return false;
        }
        u.set_stack(stack.with_damage(missing(&stack) + LAUNCH_COST));
    }
    w.push(player, [0.0, LAUNCH_UP, 0.0]);
    w.after(player, 1, &KICK, Kick { player, left: LAUNCH_TICKS - 1 });
    puff(&w, [me.pos[0], me.pos[1] + 0.1, me.pos[2]], 14);
    true
}
