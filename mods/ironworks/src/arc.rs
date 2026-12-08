//! The electric arc furnace, a mid-game multiblock that runs on the energy network.
//!
//! Shape (3 wide, 3 deep, 4 tall), the controller in the middle of the front's second layer:
//! - bottom layer: 3 x 3 arc casing
//! - second layer: a ring of arc casing around a hollow (air) melting chamber
//! - third layer: 3 x 3 arc casing, the roof
//! - on the roof, across its middle row: three graphite electrodes
//!
//! While it works the electrodes glow and throw sparks. Every few melts one of them burns down a
//! step; one burnt away leaves a gap, the furnace stops, and a fresh electrode and a strike of the
//! hammer start it again.

use weft_sdk::*;

use crate::TAB;
use crate::multiblock::{self, Expect, Kind, add, fits, put, ratio, set_lit, status_line};

pub static ARC_FURNACE: Block = Block::named("arc_furnace");
pub static ARC_CASING: Block = Block::named("arc_casing");
pub static ELECTRODE: Block = Block::named("graphite_electrode");
pub static GRAPHITE: Item = Item::named("graphite");
static ARC_MENU: Menu = Menu::named("arc_furnace");

pub static ARC_SMELTING: RecipeKind = RecipeKind::named("arc_smelting");
/// Energy a recipe draws per tick.
static ARC_POWER: Component<u32> = Component::named("ironworks:arc_power");

pub const KIND: Kind = Kind { controller: &ARC_FURNACE, menu: &ARC_MENU, layout: arc_layout };

/// Energy per tick when a recipe doesn't say.
const DEFAULT_POWER: u32 = 96;
/// Melts between two steps of electrode wear.
const WEAR_EVERY: u32 = 6;
/// Steps an electrode burns down before it is gone.
const MAX_WEAR: u32 = 3;

value! {
    #[derive(Default)]
    pub struct Arc { pub formed: u32, pub work: u32, pub work_max: u32, pub power: u32, pub melts: u32, pub next_electrode: u32 }
}
static ARC_STATE: Component<Arc> = Component::named("ironworks:arc");

/// The direction to the controller's right, looking at its front.
fn right_of(front: Dir) -> [i32; 3] {
    let o = front.offset();
    [-o[2], 0, o[0]]
}

/// A cell `across` to the right, `depth` behind the front and `up` above the controller.
fn cell(ctrl: [i32; 3], front: Dir, across: i32, depth: i32, up: i32) -> [i32; 3] {
    let (o, r) = (front.offset(), right_of(front));
    [
        ctrl[0] + r[0] * across - o[0] * depth,
        ctrl[1] + up,
        ctrl[2] + r[2] * across - o[2] * depth,
    ]
}

fn arc_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    let mut cells = Vec::with_capacity(29);
    for up in -1..=1 {
        for depth in 0..=2 {
            for across in -1..=1 {
                let p = cell(ctrl, front, across, depth, up);
                if p == ctrl {
                    continue;
                }
                let hollow = up == 0 && depth == 1 && across == 0;
                cells.push((p, if hollow { Expect::Air } else { Expect::Block(&ARC_CASING) }));
            }
        }
    }
    for p in electrodes(ctrl, front) {
        cells.push((p, Expect::Block(&ELECTRODE)));
    }
    cells
}

fn electrodes(ctrl: [i32; 3], front: Dir) -> [[i32; 3]; 3] {
    [-1, 0, 1].map(|across| cell(ctrl, front, across, 1, 2))
}

type ShellBox = ([f32; 3], [f32; 3], &'static str);

/// The formed furnace's shell in pixels of the whole 3 x 3 x 3 body, written facing north:
/// x 0..48 toward the controller's right (`right_of`), y 0..48 up from the bottom layer, z 0..48
/// back from the front.
fn shell_boxes() -> Vec<ShellBox> {
    let (frame, panel, trim, vent) = ("arc_frame", "arc_panel", "arc_trim", "arc_vent");
    let mut b: Vec<ShellBox> = vec![
        // The plinth and a step on it.
        ([0.0, 0.0, 0.0], [48.0, 5.0, 48.0], frame),
        ([1.0, 5.0, 1.0], [47.0, 7.0, 47.0], panel),
        // Walls, set in between the corner pillars.
        ([2.0, 7.0, 7.0], [5.0, 40.0, 41.0], panel),
        ([43.0, 7.0, 7.0], [46.0, 40.0, 41.0], panel),
        ([7.0, 7.0, 43.0], [41.0, 40.0, 46.0], panel),
        ([7.0, 7.0, 2.0], [41.0, 40.0, 5.0], panel),
        // Vents on the sides.
        ([1.5, 12.0, 12.0], [2.0, 28.0, 36.0], vent),
        ([46.0, 12.0, 12.0], [46.5, 28.0, 36.0], vent),
        // A glowing band around the middle.
        ([7.0, 30.0, 1.5], [41.0, 31.5, 2.0], trim),
        ([7.0, 30.0, 46.0], [41.0, 31.5, 46.5], trim),
        ([1.5, 30.0, 7.0], [2.0, 31.5, 41.0], trim),
        ([46.0, 30.0, 7.0], [46.5, 31.5, 41.0], trim),
        // The roof, and the crown the electrodes stand in, with glowing edges.
        ([2.0, 40.0, 2.0], [46.0, 43.0, 46.0], frame),
        ([4.0, 43.0, 12.0], [44.0, 48.0, 36.0], panel),
        ([4.0, 45.0, 11.5], [44.0, 46.0, 12.0], trim),
        ([4.0, 45.0, 36.0], [44.0, 46.0, 36.5], trim),
    ];
    // Four corner pillars, each with a glowing strip down its two outer faces.
    for (left, front) in [(true, true), (false, true), (true, false), (false, false)] {
        let (x0, x1) = if left { (0.5, 7.0) } else { (41.0, 47.5) };
        let (z0, z1) = if front { (0.5, 7.0) } else { (41.0, 47.5) };
        b.push(([x0, 5.0, z0], [x1, 48.0, z1], frame));
        let (sx0, sx1) = if left { (0.0, 0.5) } else { (47.5, 48.0) };
        let (sz0, sz1) = if front { (0.0, 0.5) } else { (47.5, 48.0) };
        let mid_x = (x0 + x1) / 2.0;
        let mid_z = (z0 + z1) / 2.0;
        b.push(([sx0, 9.0, mid_z - 0.5], [sx1, 44.0, mid_z + 0.5], trim));
        b.push(([mid_x - 0.5, 9.0, sz0], [mid_x + 0.5, 44.0, sz1], trim));
    }
    b
}

/// Which piece of the shell the cell `across`, `depth`, `up` is (1..=27).
fn piece_index(across: i32, depth: i32, up: i32) -> i64 {
    1 + ((up + 1) * 9 + depth * 3 + (across + 1)) as i64
}

/// The boxes of the shell inside piece `piece`'s cell, in that cell's pixels, shrunk toward its
/// middle by `scale` (growing in).
fn piece_boxes(shell: &[ShellBox], piece: i64, scale: f32) -> Vec<ShellBox> {
    let n = (piece - 1) as i32;
    let (across, depth, up) = (n % 3 - 1, (n / 3) % 3, n / 9 - 1);
    let o = [((across + 1) * 16) as f32, ((up + 1) * 16) as f32, (depth * 16) as f32];
    let shrink = |v: f32| 8.0 + (v - 8.0) * scale;
    shell
        .iter()
        .filter_map(|(lo, hi, tex)| {
            let l: [f32; 3] = std::array::from_fn(|a| (lo[a] - o[a]).max(0.0));
            let h: [f32; 3] = std::array::from_fn(|a| (hi[a] - o[a]).min(16.0));
            (0..3).all(|a| h[a] > l[a]).then(|| (l.map(shrink), h.map(shrink), *tex))
        })
        .collect()
}

/// The state of the casing at `pos` of the furnace at `ctrl`: its piece of the shell at growth
/// `stage`, or plain (`None`). `None` if `pos` is no casing of it.
pub fn piece_state(w: &World, ctrl: [i32; 3], front: Dir, pos: [i32; 3], stage: Option<u32>) -> Option<u32> {
    if !ARC_CASING.is(w.get(pos)) {
        return None;
    }
    for up in -1..=1 {
        for depth in 0..=2 {
            for across in -1..=1 {
                if cell(ctrl, front, across, depth, up) != pos {
                    continue;
                }
                return Some(match stage {
                    Some(g) => ARC_CASING.with(&[
                        ("piece", &piece_index(across, depth, up).to_string()),
                        ("front", front.name()),
                        ("grow", &g.min(2).to_string()),
                    ]),
                    None => ARC_CASING.id(),
                });
            }
        }
    }
    None
}

pub fn register(r: &mut Registry) {
    r.item(&GRAPHITE).tag("graphite").tab(&TAB);

    // A formed furnace's casing shows its piece of the furnace's shell (`piece` 1..=27, 0 plain),
    // turned with the controller (`front`) and growing in while it is built (`grow`).
    let shell = shell_boxes();
    r.block(&ARC_CASING)
        .texture("arc_casing")
        .prop("piece", 0..=27)
        .prop("front", ["north", "south", "west", "east"])
        .prop("grow", 0..=2)
        // Only for the picture: the furnace runs (the panel and trim glow).
        .prop("lit", ["false", "true"])
        .states(move |p, mut s| {
            let piece = p.int("piece");
            if piece == 0 {
                return s;
            }
            let frame = p.frame();
            let scale = [0.35, 0.7, 1.0][p.int("grow").min(2) as usize];
            let lit = p.is("lit", "true");
            for (lo, hi, tex) in piece_boxes(&shell, piece as i64, scale) {
                let tex = match (tex, lit) {
                    ("arc_panel", false) => "arc_panel_off",
                    ("arc_trim", false) => "arc_trim_off",
                    (t, _) => t,
                };
                let f = (tex, [-1.0, 0.0, 0.0, 0.0]);
                s = s.framed_box(frame, lo, hi, [f; 6]);
            }
            s.collision([0.0; 3], [16.0; 3]).selection([0.0; 3], [16.0; 3])
        })
        .hardness(5.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);

    // A graphite rod standing on the roof. It shortens as it burns, and glows while the arc runs.
    r.block(&ELECTRODE)
        .prop("wear", 0..=MAX_WEAR)
        .prop("arc", ["false", "true"])
        .states(|p, s| {
            let top = 16.0 - 3.0 * p.int("wear") as f32;
            let lit = p.is("arc", "true");
            let s = s
                .texture(if lit { "graphite_electrode_lit" } else { "graphite_electrode" })
                .model_box([5.0, 0.0, 5.0], [11.0, top, 11.0])
                .collision([5.0, 0.0, 5.0], [11.0, top, 11.0]);
            if lit { s.light_rgb(6, 10, 15) } else { s }
        })
        .hardness(2.0)
        .mineable("pickaxe")
        .on_use(multiblock::use_part)
        .tab(&TAB);

    r.recipe_kind(&ARC_SMELTING)
        .inputs(2, 2)
        .outputs(2, 1)
        .info_line("recipe.ironworks.arc_smelting.info", &["ironworks:arc_power", "time"]);
    // Iron and a little coke, melted together, come out as steel far faster than in a blast furnace.
    r.shapeless(&ARC_SMELTING, "steel_ingot", 2, &["#ingots/iron", "#coke"], 200)
        .input_amounts(&[2, 1])
        .chance_output("slag", 1, 0.25)
        .value(&ARC_POWER, 96);
    // Raw iron straight to steel, with a good chance of a second ingot.
    r.shapeless(&ARC_SMELTING, "steel_ingot", 1, &["#raw_ores/iron", "#coke"], 240)
        .chance_output("steel_ingot", 1, 0.5)
        .value(&ARC_POWER, 128);
    r.shapeless(&ARC_SMELTING, "steel_block", 1, &["base:iron_block", "coke_block"], 1600)
        .output("slag", 2)
        .value(&ARC_POWER, 128);
    // Slag still holds iron, and the arc gets it back out.
    r.shapeless(&ARC_SMELTING, "base:iron_ingot", 1, &["slag"], 160)
        .input_amounts(&[4])
        .value(&ARC_POWER, 64);
    r.shapeless(&ARC_SMELTING, "base:gold_ingot", 2, &["#raw_ores/gold"], 160).value(&ARC_POWER, 64);

    r.entity_component(&ARC_STATE, Arc::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&ARC_STATE, tick_arc_furnaces);
    r.machine(&ARC_FURNACE, &ARC_MENU)
        .block(|b| multiblock::controller_block(b, "arc_casing", "arc_furnace_front", [8, 11, 15]))
        .group("input", Slots::grid(2, 2))
        .group("output", Slots::row(2).output())
        .recipes(&ARC_SMELTING)
        .attach(&ARC_STATE)
        .attach_with(&ENERGY, Energy { stored: 0, capacity: 64_000, max_in: 1_024, max_out: 0 })
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                status_line(ui, |c| c.menu_component(&ARC_STATE).is_some_and(|s| s.formed != 0));
                ui.text_bind(|c, out| {
                    let e = c.menu_component(&ENERGY).unwrap_or_default();
                    out.set("ironworks.energy", &[Arg::Int(e.stored), Arg::Int(e.capacity)]);
                });
                ui.progress_bind("ironworks_energy", S::default().size(80.0, 8.0), |c| {
                    c.menu_component(&ENERGY)
                        .map_or(0.0, |e| if e.capacity > 0 { e.stored as f32 / e.capacity as f32 } else { 0.0 })
                });
                ui.row(S::row().gap(8.0), |ui| {
                    ui.spacer();
                    ui.group("input");
                    ui.recipe_arrow_bind(|c| c.menu_component(&ARC_STATE).map_or(0.0, |s| ratio(s.work, s.work_max)));
                    ui.group("output");
                    ui.spacer();
                });
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&ARC_STATE).unwrap_or_default();
                    let left = WEAR_EVERY - s.melts % WEAR_EVERY;
                    out.set("ironworks.arc.status", &[Arg::Int(s.power as i64), Arg::Int(left as i64)]);
                });
                ui.player_inventory(true);
            });
        });
}

/// Where each output goes: the slots after all of `outs` landed, or `None` if one doesn't fit.
fn place_all(mut slots: [ItemStack; 2], outs: &[ItemStack]) -> Option<[ItemStack; 2]> {
    for &out in outs {
        let i = (0..2)
            .find(|&i| !slots[i].is_empty() && slots[i].stacks_with(&out) && fits(slots[i], out))
            .or_else(|| (0..2).find(|&i| fits(slots[i], out)))?;
        slots[i] = put(slots[i], out);
    }
    Some(slots)
}

fn tick_arc_furnaces(b: &mut SystemBatch<Arc>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        s.formed = multiblock::formed_now(&w, KIND, id, pos, ticks) as u32;
        if s.formed == 0 {
            s.work = 0;
            s.power = 0;
            continue;
        }
        let inv = w.inventory(id);
        let (input_slots, output_slots) = (inv.group("input"), inv.group("output"));
        let mut left = ticks;
        let mut active = false;
        while left > 0 {
            let mut stacks: [ItemStack; 4] = std::array::from_fn(|i| input_slots.get(i as u32));
            let outputs = [output_slots.get(0), output_slots.get(1)];
            let Some(recipe) = recipe_find(&ARC_SMELTING, &stacks) else {
                s.work = 0;
                s.power = 0;
                break;
            };
            let outs = recipe.outputs();
            // Room for everything it could give, chances included, before it starts.
            let all: Vec<ItemStack> = outs.iter().map(|o| o.0).collect();
            if place_all(outputs, &all).is_none() {
                break;
            }
            let power = recipe.value(&ARC_POWER).unwrap_or(DEFAULT_POWER).max(1);
            s.power = power;
            s.work_max = recipe.time().max(1);
            let stored = w.energy(id).map_or(0, |e| e.stored).max(0) as u64;
            let affordable = (stored / power as u64).min(u32::MAX as u64) as u32;
            let step = left.min(s.work_max.saturating_sub(s.work)).min(affordable);
            if step == 0 {
                break;
            }
            if let Some(e) = w.energy_mut(id) {
                e.stored -= step as i64 * power as i64;
            }
            active = true;
            s.work += step;
            left -= step;
            if s.work < s.work_max {
                continue;
            }
            s.work = 0;
            if !recipe.consume(&mut stacks) {
                break;
            }
            for (i, st) in stacks.iter().enumerate() {
                input_slots.set(i as u32, *st);
            }
            let got: Vec<ItemStack> = outs
                .iter()
                .filter(|(_, chance)| *chance >= 1.0 || (w.random_below(1000) as f32) < chance * 1000.0)
                .map(|o| o.0)
                .collect();
            if let Some(placed) = place_all(outputs, &got) {
                output_slots.set(0, placed[0]);
                output_slots.set(1, placed[1]);
            }
            s.melts += 1;
            if s.melts % WEAR_EVERY == 0 {
                wear_electrode(&w, pos, s);
            }
        }
        let was_lit = w.prop(pos, "lit") == Some("true");
        set_lit(&w, pos, active);
        if was_lit != active {
            light_electrodes(&w, pos, active);
        }
        if active && ticks == 1 {
            sparks(&w, pos);
        }
    }
}

fn front_of(w: &World, ctrl: [i32; 3]) -> Option<Dir> {
    w.prop(ctrl, "facing").and_then(Dir::from_name)
}

fn light_electrodes(w: &World, ctrl: [i32; 3], on: bool) {
    let Some(front) = front_of(w, ctrl) else { return };
    for p in electrodes(ctrl, front) {
        if ELECTRODE.is(w.get(p)) {
            w.set_prop(p, "arc", if on { "true" } else { "false" });
        }
    }
    // The shell's panels and trim glow while it runs.
    for up in -1..=1 {
        for depth in 0..=2 {
            for across in -1..=1 {
                let p = cell(ctrl, front, across, depth, up);
                if ARC_CASING.is(w.get(p)) {
                    w.set_prop(p, "lit", if on { "true" } else { "false" });
                }
            }
        }
    }
}

/// One electrode, taken in turn, burns down a step, or away entirely after its last one.
fn wear_electrode(w: &World, ctrl: [i32; 3], s: &mut Arc) {
    let Some(front) = front_of(w, ctrl) else { return };
    let p = electrodes(ctrl, front)[(s.next_electrode % 3) as usize];
    s.next_electrode = s.next_electrode.wrapping_add(1);
    if !ELECTRODE.is(w.get(p)) {
        return;
    }
    let wear: u32 = w.prop(p, "wear").and_then(|v| v.parse().ok()).unwrap_or(0);
    let at = [p[0] as f64 + 0.5, p[1] as f64 + 0.3, p[2] as f64 + 0.5];
    if wear >= MAX_WEAR {
        w.set(p, 0);
        w.spawn_particles(&Particle::named("core:smoke"), at).count(12).spread(0.3);
    } else {
        w.set_prop(p, "wear", &(wear + 1).to_string());
    }
}

/// Sparks crackling around the electrodes and smoke from the roof now and then.
fn sparks(w: &World, ctrl: [i32; 3]) {
    if w.time() % 3 != 0 {
        return;
    }
    let Some(front) = front_of(w, ctrl) else { return };
    let p = electrodes(ctrl, front)[w.random_below(3) as usize];
    let at = [p[0] as f64 + 0.5, p[1] as f64 + 0.15, p[2] as f64 + 0.5];
    w.spawn_particles(&Particle::named("core:crit"), at).count(4).spread(0.25).speed(0.15);
    if w.time() % 30 == 0 {
        let top = add(p, [0, 1, 0]);
        w.spawn_particles(&Particle::named("core:smoke"), [top[0] as f64 + 0.5, top[1] as f64, top[2] as f64 + 0.5])
            .count(3)
            .spread(0.2);
    }
}
