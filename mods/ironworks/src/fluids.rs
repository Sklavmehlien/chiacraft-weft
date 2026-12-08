//! Liquids in machines: crude oil, diesel and creosoe, the tanks machines keep them in, liquid
//! pipes that carry them, and glass tanks to store them where you can see them.
//!
//! - **Crude oil** and **diesel** are world liquids with buckets, like creosote.
//! - A machine's liquids are its `Tanks`: up to three tanks, each an input (one liquid, fixed),
//!   an output, or a store (glass tanks: the first liquid put in it, for good).
//! - **Liquid pipes** join machines, glass tanks and each other. Twice a second every machine
//!   pushes what is in its outputs through the pipes it touches: into inputs taking that liquid
//!   first, then into stores. Stores push only into inputs, never into other stores, so a glass
//!   tank between a pump and a refinery fills up and feeds it.
//! - **Glass tank**: 8 buckets behind glass, the liquid level showing. Stacked, they pour down
//!   into the one below. Use a bucket on it to fill or empty it; buckets work on machines with
//!   tanks too.

use std::collections::{HashSet, VecDeque};

use weft_sdk::*;

use crate::TAB;
use crate::multiblock::{self, CREOSOTE, CREOSOTE_BUCKET, kinds};

pub static CRUDE: Block = Block::named("crude_oil");
pub static CRUDE_BUCKET: Item = Item::named("crude_oil_bucket");
pub static DIESEL: Block = Block::named("diesel");
pub static DIESEL_BUCKET: Item = Item::named("diesel_bucket");
pub static PIPE: Block = Block::named("liquid_pipe");
pub static TANK: Block = Block::named("glass_tank");
static TANK_ENTITY: Entity = Entity::named("glass_tank");
static BUCKET: Item = Item::named("base:bucket");

/// A liquid that goes into machines: its name, world liquid and bucket.
#[allow(dead_code)]
pub struct Fluid {
    pub name: &'static str,
    pub liquid: &'static Block,
    pub bucket: &'static Item,
}

/// Liquid ids are index + 1 (0: none).
pub const FLUIDS: [Fluid; 3] = [
    Fluid { name: "crude_oil", liquid: &CRUDE, bucket: &CRUDE_BUCKET },
    Fluid { name: "diesel", liquid: &DIESEL, bucket: &DIESEL_BUCKET },
    Fluid { name: "creosote", liquid: &CREOSOTE, bucket: &CREOSOTE_BUCKET },
];
pub const CRUDE_ID: u32 = 1;
pub const DIESEL_ID: u32 = 2;
/// Millibuckets in a bucket.
pub const BUCKET_MB: u32 = 1000;

/// What a tank is for.
pub const IN: u32 = 1;
pub const OUT: u32 = 2;
pub const STORE: u32 = 3;

value! {
    /// A machine's tanks: liquid (id, 0 none), millibuckets, capacity and use (`IN`, `OUT`,
    /// `STORE`; 0: no tank).
    #[derive(Default)]
    pub struct Tanks { pub fluid: [u32; 3], pub amount: [u32; 3], pub cap: [u32; 3], pub io: [u32; 3] }
}
pub static TANKS: Component<Tanks> = Component::named("ironworks:tanks");

impl Tanks {
    /// Tanks of `(use, liquid, capacity)`, the rest none.
    pub fn of(tanks: &[(u32, u32, u32)]) -> Tanks {
        let mut t = Tanks::default();
        for (i, &(io, fluid, cap)) in tanks.iter().enumerate().take(3) {
            t.io[i] = io;
            t.fluid[i] = fluid;
            t.cap[i] = cap;
        }
        t
    }
    /// How much of `fluid` the tank `i` still takes.
    fn room(&self, i: usize, fluid: u32, into: &[u32]) -> u32 {
        if !into.contains(&self.io[i]) {
            return 0;
        }
        let ok = match self.io[i] {
            STORE => self.fluid[i] == 0 || self.fluid[i] == fluid,
            _ => self.fluid[i] == fluid,
        };
        if ok { self.cap[i].saturating_sub(self.amount[i]) } else { 0 }
    }
    /// Puts up to `mb` of `fluid` into tanks of the uses `into`; how much went in.
    pub fn fill(&mut self, fluid: u32, mb: u32, into: &[u32]) -> u32 {
        let mut left = mb;
        for i in 0..3 {
            let n = self.room(i, fluid, into).min(left);
            if n > 0 {
                self.fluid[i] = fluid;
                self.amount[i] += n;
                left -= n;
            }
        }
        mb - left
    }
    /// Takes up to `mb` of `fluid` (0: whatever is there) out of outputs and stores.
    pub fn drain(&mut self, fluid: u32, mb: u32) -> (u32, u32) {
        for i in 0..3 {
            if (self.io[i] == OUT || self.io[i] == STORE) && self.amount[i] > 0 && (fluid == 0 || self.fluid[i] == fluid) {
                let f = self.fluid[i];
                let n = self.amount[i].min(mb);
                self.amount[i] -= n;
                return (f, n);
            }
        }
        (0, 0)
    }
    /// Millibuckets of `fluid` in tanks of use `io`.
    #[allow(dead_code)]
    pub fn held(&self, io: u32, fluid: u32) -> u32 {
        (0..3).filter(|&i| self.io[i] == io && self.fluid[i] == fluid).map(|i| self.amount[i]).sum()
    }
}

/// Millibuckets per push (twice a second) through one machine's pipes: 25 mB a tick.
const PUSH_MB: u32 = 250;
const PUSH_TICKS: u64 = 10;
/// Pipes followed from one machine.
const MAX_PIPES: usize = 256;

pub fn register(r: &mut Registry) {
    for (block, bucket, opacity) in [(&CRUDE, &CRUDE_BUCKET, 14u8), (&DIESEL, &DIESEL_BUCKET, 4u8)] {
        let tag = block.name().rsplit(':').next().unwrap_or("oil").to_string();
        r.liquid(block)
            .opacity(opacity)
            .drag(0.45)
            .flow_delay(24)
            .drop_off(2)
            .tag(&tag)
            .bucket(bucket, &BUCKET, &TAB);
    }

    r.entity_component(&TANKS, Tanks::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&TANKS, tick_tanks);

    let mut b = r.block(&PIPE);
    for (_, side) in SIDES {
        b = b.prop(side, ["false", "true"]);
    }
    b.states(pipe_model)
        .sound_group("base:block.stone")
        .hardness(2.0)
        .mineable("pickaxe")
        .not_solid()
        .on_placed(|w, c| w.schedule(c.pos, 1))
        .on_neighbor(|e| e.world().schedule(e.pos(), 1))
        .on_scheduled(|e| connect(&e.world(), e.pos()))
        .tab(&TAB);

    r.block(&TANK)
        .prop("fluid", 0..=(FLUIDS.len() as u32))
        .prop("level", 0..=16)
        .states(tank_model)
        .cutout()
        .not_solid()
        .sound_group("base:block.glass")
        .hardness(2.0)
        .mineable("pickaxe")
        .on_use(use_bucket)
        .tab(&TAB);
    drop(r.entity(&TANK_ENTITY).flags(abi::entity_flags::NO_GRAVITY | abi::entity_flags::INVULNERABLE));
    r.attach_with(&TANK_ENTITY, &TANKS, Tanks::of(&[(STORE, 0, 8 * BUCKET_MB)]));
    r.block_entity(&TANK, &TANK_ENTITY, 0);
}

const SIDES: [(Dir, &str); 6] =
    [(Dir::North, "north"), (Dir::South, "south"), (Dir::West, "west"), (Dir::East, "east"), (Dir::Up, "up"), (Dir::Down, "down")];

fn step(p: [i32; 3], d: Dir) -> [i32; 3] {
    let o = d.offset();
    [p[0] + o[0], p[1] + o[1], p[2] + o[2]]
}

/// A pipe: a thick iron core, an arm to each side it joins, with a flange where it meets.
fn pipe_model<'s>(p: &Props, s: State<'s>) -> State<'s> {
    let f = ("liquid_pipe", [-1.0, 0.0, 0.0, 0.0]);
    let (lo, hi) = (5.0, 11.0);
    let mut s = s.texture("liquid_pipe").model_box_faces([lo; 3], [hi; 3], [f; 6]);
    let mut shape = vec![([lo; 3], [hi; 3])];
    for (d, side) in SIDES {
        if !p.is(side, "true") {
            continue;
        }
        let o = d.offset();
        let mut a = [lo; 3];
        let mut b = [hi; 3];
        let mut fa = [lo - 1.0; 3];
        let mut fb = [hi + 1.0; 3];
        for k in 0..3 {
            match o[k] {
                1 => {
                    a[k] = hi;
                    b[k] = 16.0;
                    fa[k] = 14.0;
                    fb[k] = 16.0;
                }
                -1 => {
                    a[k] = 0.0;
                    b[k] = lo;
                    fa[k] = 0.0;
                    fb[k] = 2.0;
                }
                _ => {}
            }
        }
        s = s.model_box_faces(a, b, [f; 6]).model_box_faces(fa, fb, [f; 6]);
        shape.push((a, b));
    }
    let mut s = s.collision([lo; 3], [hi; 3]).selection([lo; 3], [hi; 3]);
    for (a, b) in shape.into_iter().skip(1) {
        s = s.collision(a, b).selection(a, b);
    }
    s
}

/// A pipe joins pipes and anything with tanks.
fn joins(w: &World, p: [i32; 3]) -> bool {
    let Some(state) = w.get_loaded(p) else { return false };
    if PIPE.is(state) {
        return true;
    }
    let id = multiblock::item_owner(w, p);
    id != 0 && w.component(id, &TANKS).is_some()
}

fn connect(w: &World, pos: [i32; 3]) {
    if !PIPE.is(w.get(pos)) {
        return;
    }
    for (d, side) in SIDES {
        let want = if joins(w, step(pos, d)) { "true" } else { "false" };
        if w.prop(pos, side) != Some(want) {
            w.set_prop(pos, side, want);
        }
    }
}

/// The glass tank: a steel frame, glass between, the liquid inside up to its level.
fn tank_model<'s>(p: &Props, s: State<'s>) -> State<'s> {
    let g = ("glass_tank", [-1.0, 0.0, 0.0, 0.0]);
    let mut s = s.texture("glass_tank").model_box_faces([0.0; 3], [16.0; 3], [g; 6]);
    let (fluid, level) = (p.int("fluid") as usize, p.int("level") as f32);
    if fluid > 0 && level > 0.0 {
        let tex: &'static str = Box::leak(format!("{}_still", FLUIDS[fluid - 1].name).into_boxed_str());
        let f = (tex, [-1.0, 0.0, 0.0, 0.0]);
        s = s.model_box_faces([1.0, 1.0, 1.0], [15.0, 1.0 + 14.0 * level / 16.0, 15.0], [f; 6]);
    }
    s
}

/// Fills or empties the tank with the bucket in the player's hand.
pub fn use_bucket(u: &mut Use) -> bool {
    let w = u.world();
    let id = w.block_entity(u.pos());
    id != 0 && bucket_use(&w, u.player(), id)
}

/// A bucket used on the machine `id`: a full one empties into it, an empty one fills from it.
/// False if the hand holds no bucket or nothing could go.
pub fn bucket_use(w: &World, player: u64, id: u64) -> bool {
    let slot = w.selected_slot(player);
    let inv = w.inventory(player);
    let held = inv.get(slot);
    if held.is_empty() {
        return false;
    }
    let creative = w.creative(player);
    if let Some(f) = FLUIDS.iter().position(|f| f.bucket.id() == held.item) {
        let Some(t) = w.component_mut(id, &TANKS) else { return false };
        let mut probe = *t;
        if probe.fill(f as u32 + 1, BUCKET_MB, &[IN, STORE]) < BUCKET_MB {
            return false;
        }
        t.fill(f as u32 + 1, BUCKET_MB, &[IN, STORE]);
        if !creative {
            inv.set(slot, held.shrink(1));
            give(w, player, ItemStack::new(BUCKET.id(), 1));
        }
        return true;
    }
    if held.item == BUCKET.id() {
        let Some(t) = w.component_mut(id, &TANKS) else { return false };
        let mut probe = *t;
        let (f, n) = probe.drain(0, BUCKET_MB);
        if f == 0 || n < BUCKET_MB {
            return false;
        }
        t.drain(f, BUCKET_MB);
        if !creative {
            inv.set(slot, held.shrink(1));
        }
        give(w, player, ItemStack::new(FLUIDS[f as usize - 1].bucket.id(), 1));
        return true;
    }
    false
}

/// Into the player's inventory, or dropped at their feet if it is full.
fn give(w: &World, player: u64, stack: ItemStack) {
    let left = w.inventory(player).insert(stack);
    if !left.is_empty() {
        if let Some(e) = w.entity(player) {
            w.spawn_item(e.pos, left);
        }
    }
}

/// The blocks of machine `id`: a formed multiblock's every block, else its own.
fn cells_of(w: &World, id: u64) -> Vec<[i32; 3]> {
    let Some(e) = w.entity(id) else { return Vec::new() };
    let pos = e.block_pos();
    let state = w.get(pos);
    for k in kinds() {
        if k.controller.is(state) {
            let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) else { break };
            let mut cells: Vec<[i32; 3]> = (k.layout)(pos, front).into_iter().map(|(p, _)| p).collect();
            cells.push(pos);
            return cells;
        }
    }
    vec![pos]
}

/// The machines (other than `id`) the pipes touching `cells` lead to.
fn reached(w: &World, id: u64, cells: &[[i32; 3]]) -> Vec<u64> {
    let mut seen: HashSet<[i32; 3]> = cells.iter().copied().collect();
    let mut queue = VecDeque::new();
    for &c in cells {
        for (d, _) in SIDES {
            let n = step(c, d);
            if seen.insert(n) && w.get_loaded(n).is_some_and(|s| PIPE.is(s)) {
                queue.push_back(n);
            }
        }
    }
    let mut out = Vec::new();
    let mut pipes = 0;
    while let Some(p) = queue.pop_front() {
        pipes += 1;
        if pipes > MAX_PIPES {
            break;
        }
        for (d, _) in SIDES {
            let n = step(p, d);
            if !seen.insert(n) {
                continue;
            }
            let Some(state) = w.get_loaded(n) else { continue };
            if PIPE.is(state) {
                queue.push_back(n);
            } else {
                let o = multiblock::item_owner(w, n);
                if o != 0 && o != id && !out.contains(&o) && w.component(o, &TANKS).is_some() {
                    out.push(o);
                }
            }
        }
    }
    out
}

/// Every machine with tanks pushes what it has through its pipes. The tanks of this batch are
/// changed in the batch itself (a change through the world would be lost when the batch is
/// written back); tanks elsewhere through the world.
fn tick_tanks(b: &mut SystemBatch<Tanks>) {
    let w = b.world();
    let ids = b.ids().to_vec();
    let ticks = b.ticks().to_vec();
    let index: std::collections::HashMap<u64, usize> = ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let vals = b.values();
    // Puts up to `mb` of `fluid` into tanks of uses `into` of machine `o`; how much went in.
    let give = |vals: &mut [Tanks], o: u64, fluid: u32, mb: u32, into: &[u32]| -> u32 {
        match index.get(&o) {
            Some(&j) => vals[j].fill(fluid, mb, into),
            None => w.component_mut(o, &TANKS).map_or(0, |ot| ot.fill(fluid, mb, into)),
        }
    };
    for (i, &id) in ids.iter().enumerate() {
        // Pushes due in the ticks this covers (many at once when the world catches up).
        let now = w.time() + id;
        let pushes = (now / PUSH_TICKS - now.saturating_sub(ticks[i] as u64) / PUSH_TICKS) as u32;
        if pushes == 0 {
            continue;
        }
        let mut t = vals[i];
        let tank_block = w.entity(id).map(|e| e.block_pos()).filter(|&p| TANK.is(w.get(p)));
        // A glass tank pours into the one under it first.
        if let Some(pos) = tank_block {
            let below = [pos[0], pos[1] - 1, pos[2]];
            if TANK.is(w.get(below)) && t.amount[0] > 0 {
                let under = w.block_entity(below);
                let n = t.amount[0].min(PUSH_MB * 2 * pushes);
                t.amount[0] -= give(vals, under, t.fluid[0], n, &[IN, STORE]);
            }
        }
        // Outputs, then stores, push through the pipes.
        let has = (0..3).any(|k| (t.io[k] == OUT || t.io[k] == STORE) && t.amount[k] > 0);
        if has {
            let cells = cells_of(&w, id);
            let targets = reached(&w, id, &cells);
            for k in 0..3 {
                if !(t.io[k] == OUT || t.io[k] == STORE) || t.amount[k] == 0 {
                    continue;
                }
                let f = t.fluid[k];
                let mut budget = (PUSH_MB * pushes).min(t.amount[k]);
                // Inputs first; stores only from an output.
                let passes: &[&[u32]] = if t.io[k] == OUT { &[&[IN], &[STORE]] } else { &[&[IN]] };
                for into in passes {
                    for &o in &targets {
                        if budget == 0 {
                            break;
                        }
                        let n = give(vals, o, f, budget, into);
                        budget -= n;
                        t.amount[k] -= n;
                    }
                }
            }
        }
        vals[i] = t;
    }
    // Glass tanks show their level.
    for (i, &id) in ids.iter().enumerate() {
        let Some(pos) = w.entity(id).map(|e| e.block_pos()).filter(|&p| TANK.is(w.get(p))) else { continue };
        let t = vals[i];
        let level = if t.amount[0] == 0 { 0 } else { (t.amount[0] * 16).div_ceil(t.cap[0].max(1)).clamp(1, 16) };
        let fluid = if level == 0 { 0 } else { t.fluid[0] };
        for (k, v) in [("fluid", fluid), ("level", level)] {
            let v = v.to_string();
            if w.prop(pos, k) != Some(v.as_str()) {
                w.set_prop(pos, k, &v);
            }
        }
    }
}

/// A line and a gauge for tank `i` of the open machine's `Tanks`.
pub fn gauge(ui: &mut Ui, i: usize) {
    ui.text_bind(move |c, out| {
        let t = c.menu_component(&TANKS).unwrap_or_default();
        let f = t.fluid[i] as usize;
        let name = if f == 0 { "ironworks.fluid.empty" } else { FLUID_KEYS[f - 1] };
        out.set("ironworks.fluid.line", &[Arg::Key(name), Arg::Int(t.amount[i] as i64), Arg::Int(t.cap[i] as i64)]);
    });
    ui.progress_bind("ironworks_energy", S::default().size(80.0, 6.0), move |c| {
        c.menu_component(&TANKS).map_or(0.0, |t| multiblock::ratio(t.amount[i], t.cap[i]))
    });
}

const FLUID_KEYS: [&str; 3] = ["ironworks.fluid.crude_oil", "ironworks.fluid.diesel", "ironworks.fluid.creosote"];

/// Puts up to `mb` of `fluid` into the outputs of machine `id` (what it makes); how much went in.
pub fn insert_out(w: &World, id: u64, fluid: u32, mb: u32) -> u32 {
    w.component_mut(id, &TANKS).map_or(0, |t| t.fill(fluid, mb, &[OUT]))
}
