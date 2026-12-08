//! Blueprints: an easy way to build the multiblocks.
//!
//! - **P** opens the blueprint book: every multiblock of the mod. Picking one puts its phantom in
//!   the world, see-through boxes in the colors of its blocks, standing on the block you look at
//!   and facing you. **R** turns it, **P** again sets it down where it is.
//! - While a phantom stands, a list in the top right corner shows what it needs and what you carry.
//!   Blocks already in place show as a green outline; something in the way shows red.
//! - Hold the **forge hammer** on the phantom (or the ground under it): the phantom glows brighter as
//!   the hammer charges, and when it is full the materials leave your inventory and the structure
//!   goes up layer by layer, forming itself at the end.
//!
//! The phantom lives on the client; setting it down tells the server, which does the building.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use weft_sdk::*;

use crate::HAMMER;
use crate::multiblock::{self, Expect, Kind};

static BOOK: Screen = Screen::named("blueprints");
static OPEN_BOOK: Key = Key::named("blueprints");
static ROTATE: Key = Key::named("rotate_blueprint");
static PHANTOM_HUD: HudElement = HudElement::named("blueprint_materials");

value! {
    /// A phantom set down: which blueprint, where its controller goes, which way it faces.
    pub struct Phantom { pub kind: u32, pub pos: [i32; 3], pub front: u32, pub active: u32 }
}
/// Client to server: this player's phantom (or none, `active` 0). Server to client: it was built.
static SET_PHANTOM: Channel<Phantom> = Channel::named("set_phantom");
static PHANTOM_DONE: Channel<Phantom> = Channel::named("phantom_done");
/// One step of a build in progress, for the player who started it.
static BUILD_STEP: Event<u64> = Event::named("build_step");

/// Ticks the hammer charges before it builds (or forms).
pub const CHARGE_TICKS: u32 = 40;
/// Blocks placed per build step, and ticks between steps.
const BLOCKS_PER_STEP: usize = 3;
const STEP_TICKS: u32 = 2;
/// Lines of materials the corner list has room for.
const HUD_LINES: usize = 6;

fn blueprints() -> [Kind; 9] {
    multiblock::kinds()
}

/// Every cell of a blueprint, controller included (it faces `front`).
fn all_cells(k: Kind, ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    let mut cells = (k.layout)(ctrl, front);
    cells.push((ctrl, Expect::Block(k.controller)));
    cells
}

fn replaceable(state: u32) -> bool {
    state == 0 || state_flags(state) & abi::block_flags::REPLACEABLE != 0
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    /// The right block is already there.
    Done,
    /// Empty: it still has to be placed.
    Missing,
    /// Something else is in the way.
    Blocked,
}

fn cell_status(state: Option<u32>, want: Expect) -> Cell {
    let Some(state) = state else { return Cell::Missing };
    match want {
        Expect::Block(b) if b.is(state) => Cell::Done,
        Expect::Block(_) if replaceable(state) => Cell::Missing,
        Expect::Block(_) => Cell::Blocked,
        Expect::Air if replaceable(state) => Cell::Done,
        Expect::Air => Cell::Blocked,
    }
}

/// The item that places `block` (blocks have an item of the same name).
fn item_of(block: &Block) -> Option<u32> {
    Item::lookup(block.name())
}

/// What still has to be placed, per block, from cells and their status.
fn needs(cells: &[([i32; 3], Expect)], status: impl Fn([i32; 3], Expect) -> Cell) -> (Vec<(&'static Block, u32)>, u32) {
    let mut need: Vec<(&'static Block, u32)> = Vec::new();
    let mut blocked = 0;
    for &(p, want) in cells {
        match (status(p, want), want) {
            (Cell::Missing, Expect::Block(b)) => match need.iter_mut().find(|(n, _)| n.name() == b.name()) {
                Some(e) => e.1 += 1,
                None => need.push((b, 1)),
            },
            (Cell::Blocked, _) => blocked += 1,
            _ => {}
        }
    }
    (need, blocked)
}

pub fn register(r: &mut Registry) {
    client_side(r);
    server_side(r);
}

// ---------------------------------------------------------------------------------------------
// Client: the book, the phantom and the corner list

#[derive(Clone, Copy)]
struct Local {
    kind: usize,
    pos: [i32; 3],
    front: Dir,
    /// Quarter turns the player added with R.
    turns: u32,
    /// Following the crosshair (true) or set down (false).
    placing: bool,
}

static LOCAL: Mutex<Option<Local>> = Mutex::new(None);

fn local() -> Option<Local> {
    *LOCAL.lock().unwrap()
}

fn set_local(l: Option<Local>) {
    *LOCAL.lock().unwrap() = l;
}

fn turn(d: Dir, quarters: u32) -> Dir {
    const ROUND: [Dir; 4] = [Dir::North, Dir::East, Dir::South, Dir::West];
    let i = ROUND.iter().position(|&x| x == d).unwrap_or(0);
    ROUND[(i + quarters as usize) % 4]
}

/// The blueprint's controller position and front so that it stands on `target`, facing the
/// player (turned `turns` quarters).
fn place_on(k: Kind, target: [i32; 3], yaw: f32, turns: u32) -> ([i32; 3], Dir) {
    let look = [-yaw.sin(), 0.0, -yaw.cos()];
    let front = turn(Dir::nearest([-look[0], 0.0, -look[2]], Facings::HORIZONTAL), turns);
    let lowest = all_cells(k, [0; 3], front).iter().map(|c| c.0[1]).min().unwrap_or(0);
    ([target[0], target[1] + 1 - lowest, target[2]], front)
}

fn send_phantom(c: &Client, l: Option<Local>) {
    let p = match l {
        Some(l) => Phantom { kind: l.kind as u32, pos: l.pos, front: l.front.face(), active: 1 },
        None => Phantom { kind: 0, pos: [0; 3], front: 0, active: 0 },
    };
    c.send(&SET_PHANTOM, &p);
}

/// Colors (RGB) the phantom draws each block in.
fn color_of(b: &Block) -> u32 {
    match b.path() {
        "coke_bricks" => 0xC0A080,
        "blast_bricks" => 0xE89048,
        "arc_casing" => 0x90A8C0,
        "graphite_electrode" => 0x505060,
        "plant_casing" => 0x7890A0,
        "creosote_tank" => 0x8A5A2A,
        "bricks" => 0xB04838,
        "boiler_firebox" => 0x6A4030,
        "boiler_vessel" => 0xA8B0B8,
        "press_casing" => 0x7A8088,
        "press_head" => 0x505860,
        "foundry_bricks" => 0x9A6A50,
        "foundry_window" => 0xA0D8E8,
        "heating_coil" => 0xFF7030,
        "rig_base" => 0x8A6A2A,
        "rig_frame" => 0x404850,
        _ => 0xFFD040,
    }
}

fn rgba(rgb: u32, alpha: u32) -> u32 {
    (rgb << 8) | alpha.min(255)
}

fn holding_hammer(v: &ClientView, selected: u32) -> bool {
    let hotbar = v.inventory_group("hotbar");
    hotbar.get(selected as usize).is_some_and(|s| !s.is_empty() && s.item == HAMMER.id())
}

/// Items of `item` the player carries.
fn carried(v: &ClientView, item: u32) -> u32 {
    ["hotbar", "main"]
        .iter()
        .flat_map(|g| v.inventory_group(g))
        .filter(|s| !s.is_empty() && s.item == item)
        .map(|s| s.count)
        .sum()
}

fn client_side(r: &mut Registry) {
    r.screen(&BOOK, |ui| {
        ui.panel("panel", S::col().pad(8.0).gap(4.0), |ui| {
            ui.text("ironworks.book.title");
            ui.text("ironworks.book.help");
            for (i, k) in blueprints().into_iter().enumerate() {
                let key = format!("block.ironworks.{}", k.controller.path());
                ui.button(&key, S::default().w(200.0), move |v| {
                    set_local(Some(Local { kind: i, pos: [0; 3], front: Dir::North, turns: 0, placing: true }));
                    v.client().close_screen();
                });
            }
            ui.button("ironworks.book.clear", S::default().w(200.0), |v| {
                set_local(None);
                send_phantom(&v.client(), None);
                v.client().close_screen();
            });
        });
    });

    // P: the book, or, while a phantom follows the crosshair, set it down there.
    r.key(&OPEN_BOOK, "P").on_press(|c| match local() {
        Some(mut l) if l.placing => {
            l.placing = false;
            set_local(Some(l));
            send_phantom(c, Some(l));
        }
        _ => {
            c.open_screen(&BOOK);
        }
    });
    r.key(&ROTATE, "R").on_press(|c| {
        if let Some(mut l) = local() {
            l.turns = (l.turns + 1) % 4;
            if !l.placing {
                l.front = turn(l.front, 1);
                set_local(Some(l));
                send_phantom(c, Some(l));
            } else {
                set_local(Some(l));
            }
        }
    });

    r.client_packet(&PHANTOM_DONE, |_, _| set_local(None));

    r.client_frame(draw_phantom);

    r.hud_element(&PHANTOM_HUD, hud_anchor::TOP_RIGHT, 0, |ui| {
        ui.column(S::col().gap(1.0).pad(4.0).w(190.0), |ui| {
            ui.text_bind(|_, out| match local() {
                Some(l) => {
                    let k = blueprints()[l.kind];
                    let name = format!("block.ironworks.{}", k.controller.path());
                    let key = if l.placing { "ironworks.hud.placing" } else { "ironworks.hud.title" };
                    out.set(key, &[Arg::Key(&name)]);
                }
                None => out.set("ironworks.hud.blank", &[]),
            });
            for line in 0..HUD_LINES {
                ui.text_bind(move |v, out| material_line(v, line, out));
            }
            ui.text_bind(|v, out| footer(v, out));
        });
    });
}

/// The phantom's cells as the client sees them now.
fn client_cells(c: &Client, l: Local) -> Vec<([i32; 3], Expect, Cell)> {
    let k = blueprints()[l.kind];
    all_cells(k, l.pos, l.front)
        .into_iter()
        .map(|(p, want)| (p, want, cell_status(c.block(p), want)))
        .collect()
}

fn draw_phantom(c: &Client) {
    let Some(mut l) = local() else { return };
    if l.placing {
        let st = c.state();
        if st.target_frame == u64::MAX {
            return;
        }
        let (pos, front) = place_on(blueprints()[l.kind], st.target, st.yaw, l.turns);
        (l.pos, l.front) = (pos, front);
        set_local(Some(l));
    }
    // The hammer charging on it makes it glow brighter and whiter.
    let v = c.view();
    let charge = match v.using() {
        Some(left) if holding_hammer(&v, c.state().selected) => (1.0 - left / CHARGE_TICKS as f32).clamp(0.0, 1.0),
        _ => 0.0,
    };
    let pulse = ((c.state().frame as f32) * 0.08).sin() * 0.5 + 0.5;
    for (p, want, status) in client_cells(c, l) {
        let lo = [p[0] as f64 + 0.02, p[1] as f64 + 0.02, p[2] as f64 + 0.02];
        let hi = [p[0] as f64 + 0.98, p[1] as f64 + 0.98, p[2] as f64 + 0.98];
        let Expect::Block(b) = want else {
            if status == Cell::Blocked {
                c.draw_box(None, lo, hi, rgba(0xFF3030, 255));
            }
            continue;
        };
        match status {
            Cell::Done => c.draw_box(None, lo, hi, rgba(0x40FF60, 160)),
            Cell::Blocked => {
                c.draw_fill(None, lo, hi, rgba(0xFF3030, 70));
                c.draw_box(None, lo, hi, rgba(0xFF3030, 255));
            }
            Cell::Missing => {
                let rgb = color_of(b);
                let glow = |ch: u32| (ch as f32 + (255.0 - ch as f32) * charge * 0.8) as u32;
                let rgb = (glow(rgb >> 16 & 255) << 16) | (glow(rgb >> 8 & 255) << 8) | glow(rgb & 255);
                let alpha = 60.0 + 30.0 * pulse + 120.0 * charge;
                c.draw_fill(None, lo, hi, rgba(rgb, alpha as u32));
                c.draw_box(None, lo, hi, rgba(rgb, 200));
            }
        }
    }
}

/// One line of the corner list: a block the phantom still needs, and how many you carry.
fn material_line(v: &ClientView, line: usize, out: &mut TextOut) {
    let Some(l) = local() else { return out.set("ironworks.hud.blank", &[]) };
    let c = v.client();
    let cells: Vec<([i32; 3], Expect)> = all_cells(blueprints()[l.kind], l.pos, l.front);
    let (need, _) = needs(&cells, |p, want| cell_status(c.block(p), want));
    let Some(&(block, count)) = need.get(line) else { return out.set("ironworks.hud.blank", &[]) };
    let have = item_of(block).map_or(0, |i| carried(v, i));
    let key = if have >= count || v.creative() { "ironworks.hud.have" } else { "ironworks.hud.need" };
    let name = format!("block.{}", block.name().replace(':', "."));
    out.set(key, &[Arg::Key(&name), Arg::Int(have as i64), Arg::Int(count as i64)]);
}

/// The last line: what to do next.
fn footer(v: &ClientView, out: &mut TextOut) {
    let Some(l) = local() else { return out.set("ironworks.hud.blank", &[]) };
    if l.placing {
        return out.set("ironworks.hud.place_help", &[]);
    }
    let c = v.client();
    let cells: Vec<([i32; 3], Expect)> = all_cells(blueprints()[l.kind], l.pos, l.front);
    let (need, blocked) = needs(&cells, |p, want| cell_status(c.block(p), want));
    let enough = v.creative() || need.iter().all(|&(b, n)| item_of(b).is_some_and(|i| carried(v, i) >= n));
    if blocked > 0 {
        out.set("ironworks.hud.blocked", &[Arg::Int(blocked as i64)]);
    } else if enough {
        out.set("ironworks.hud.ready", &[]);
    } else {
        out.set("ironworks.hud.missing", &[]);
    }
}

// ---------------------------------------------------------------------------------------------
// Server: the phantoms players set down, and building them

struct Job {
    cells: VecDeque<([i32; 3], u32)>,
    ctrl: [i32; 3],
}

static PHANTOMS: Mutex<Option<HashMap<u64, Phantom>>> = Mutex::new(None);
static JOBS: Mutex<Option<HashMap<u64, Job>>> = Mutex::new(None);

fn server_side(r: &mut Registry) {
    r.packet(&SET_PHANTOM, |p, ph| {
        let mut all = PHANTOMS.lock().unwrap();
        let all = all.get_or_insert_with(HashMap::new);
        if ph.active != 0 && (ph.kind as usize) < blueprints().len() {
            all.insert(p.player(), ph);
        } else {
            all.remove(&p.player());
        }
    });
    r.on(&BUILD_STEP, |b| {
        let w = b.world();
        for &player in b.iter() {
            build_step(&w, player);
        }
    });
}

/// The forge hammer, fully charged, on `pos`: builds the player's phantom if `pos` is in it or
/// right under it. True if the hammer did that (or tried and told the player why not).
pub fn hammer_build(w: &World, player: u64, pos: [i32; 3]) -> bool {
    let Some(ph) = PHANTOMS.lock().unwrap().as_ref().and_then(|m| m.get(&player).copied()) else { return false };
    let k = blueprints()[ph.kind as usize];
    let front = Dir::from_face(ph.front);
    let cells = all_cells(k, ph.pos, front);
    let near = cells.iter().any(|(p, _)| (0..3).all(|i| (p[i] - pos[i]).abs() <= if i == 1 { 1 } else { 0 }));
    if !near {
        return false;
    }
    let (need, blocked) = needs(&cells, |p, want| cell_status(w.get_loaded(p), want));
    if blocked > 0 {
        return true;
    }
    let creative = w.creative(player);
    if !creative && !take_items(w, player, &need) {
        return true;
    }
    // Bottom layer first; the controller faces where the phantom did.
    let mut todo: Vec<([i32; 3], u32)> = cells
        .iter()
        .filter(|&&(p, want)| cell_status(w.get_loaded(p), want) == Cell::Missing)
        .filter_map(|&(p, want)| match want {
            Expect::Block(b) if b.name() == k.controller.name() => Some((p, b.with(&[("facing", front.name())]))),
            Expect::Block(b) => Some((p, b.id())),
            Expect::Air => None,
        })
        .collect();
    todo.sort_by_key(|(p, _)| p[1]);
    JOBS.lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(player, Job { cells: todo.into(), ctrl: ph.pos });
    PHANTOMS.lock().unwrap().as_mut().map(|m| m.remove(&player));
    w.send(player, &PHANTOM_DONE, &ph);
    w.after(player, 1, &BUILD_STEP, player);
    true
}

/// Takes what `need` lists out of the player's hotbar and inventory, all or nothing.
fn take_items(w: &World, player: u64, need: &[(&'static Block, u32)]) -> bool {
    let inv = w.inventory(player);
    let groups = ["hotbar", "main"].map(|g| inv.find_group(g));
    let carried = |item: u32| -> u32 {
        groups
            .iter()
            .flatten()
            .flat_map(|g| (0..g.len()).map(move |i| g.get(i)))
            .filter(|s| !s.is_empty() && s.item == item)
            .map(|s| s.count)
            .sum()
    };
    let mut items = Vec::new();
    for &(b, n) in need {
        let Some(item) = item_of(b) else { return false };
        if carried(item) < n {
            return false;
        }
        items.push((item, n));
    }
    for (item, mut n) in items {
        for g in groups.iter().flatten() {
            for i in 0..g.len() {
                let s = g.get(i);
                if n == 0 || s.is_empty() || s.item != item {
                    continue;
                }
                let take = n.min(s.count);
                g.set(i, s.shrink(take));
                n -= take;
            }
        }
    }
    true
}

fn build_step(w: &World, player: u64) {
    let mut jobs = JOBS.lock().unwrap();
    let Some(job) = jobs.as_mut().and_then(|m| m.get_mut(&player)) else { return };
    for _ in 0..BLOCKS_PER_STEP {
        let Some((p, state)) = job.cells.pop_front() else { break };
        // Someone may have put something there meanwhile: then it stays.
        if w.get_loaded(p).is_some_and(replaceable) {
            w.set(p, state);
            let at = [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5];
            w.spawn_particles(&Particle::named("core:crit"), at).count(6).spread(0.4).speed(0.2);
        }
    }
    if job.cells.is_empty() {
        let ctrl = job.ctrl;
        jobs.as_mut().map(|m| m.remove(&player));
        drop(jobs);
        w.set_prop(ctrl, "formed", "true");
        let at = [ctrl[0] as f64 + 0.5, ctrl[1] as f64 + 0.5, ctrl[2] as f64 + 0.5];
        w.spawn_particles(&Particle::named("core:poof"), at).count(30).spread(1.5);
    } else {
        drop(jobs);
        w.after(player, STEP_TICKS, &BUILD_STEP, player);
    }
}
