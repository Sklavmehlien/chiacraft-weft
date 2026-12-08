//! The two multiblocks: the coke oven and the blast furnace.
//!
//! Each is a 3 x 3 x 3 cube of its bricks with the controller in the middle of one side, its front
//! facing out. Built by hand, it does nothing until a forge hammer strikes one of its bricks; then
//! the controller works and using any brick opens its screen. The controller looks over its bricks
//! once a second and stops (unforms) as soon as one is missing.

use weft_sdk::*;

use crate::{BLAST_FUEL, HAMMER, TAB};

pub static COKE_BRICKS: Block = Block::named("coke_bricks");
pub static BLAST_BRICKS: Block = Block::named("blast_bricks");
pub static COKE_OVEN: Block = Block::named("coke_oven");
pub static BLAST_FURNACE: Block = Block::named("blast_furnace");
static COKE_OVEN_MENU: Menu = Menu::named("coke_oven");
static BLAST_FURNACE_MENU: Menu = Menu::named("blast_furnace");

pub static COKING: RecipeKind = RecipeKind::named("coking");
pub static BLASTING: RecipeKind = RecipeKind::named("blasting");
/// Millibuckets of creosote a coking recipe leaves in the oven's tank.
static CREOSOTE_MB: Component<u32> = Component::named("ironworks:creosote");

pub static CREOSOTE: Block = Block::named("creosote");
pub static CREOSOTE_BUCKET: Item = Item::named("creosote_bucket");
static BUCKET: Item = Item::named("base:bucket");

/// The coke oven's creosote tank, in millibuckets.
const TANK: u32 = 12_000;
const BUCKET_MB: u32 = 1_000;
/// How often (ticks) a formed controller checks its bricks.
const CHECK_EVERY: u64 = 20;

value! {
    #[derive(Default)]
    pub struct Coking { pub formed: u32, pub work: u32, pub work_max: u32, pub creosote: u32 }
}
value! {
    #[derive(Default)]
    pub struct Blasting { pub formed: u32, pub burn: u32, pub burn_max: u32, pub work: u32, pub work_max: u32 }
}

static COKING_STATE: Component<Coking> = Component::named("ironworks:coking");
static BLASTING_STATE: Component<Blasting> = Component::named("ironworks:blasting");

/// What a cell of a structure must hold.
#[derive(Clone, Copy)]
pub enum Expect {
    Block(&'static Block),
    Air,
}

/// The cells of a structure (besides its controller) for a controller at `ctrl` facing `front`.
pub type Layout = fn([i32; 3], Dir) -> Vec<([i32; 3], Expect)>;

/// One kind of multiblock: its controller, its screen and its shape.
#[derive(Clone, Copy)]
pub struct Kind {
    pub controller: &'static Block,
    pub menu: &'static Menu,
    pub layout: Layout,
}

pub const COKE_OVEN_KIND: Kind = Kind { controller: &COKE_OVEN, menu: &COKE_OVEN_MENU, layout: coke_layout };
pub const BLAST_FURNACE_KIND: Kind = Kind { controller: &BLAST_FURNACE, menu: &BLAST_FURNACE_MENU, layout: blast_layout };

pub fn kinds() -> [Kind; 9] {
    [
        COKE_OVEN_KIND,
        BLAST_FURNACE_KIND,
        crate::arc::KIND,
        crate::plant::KIND,
        crate::steam::KIND,
        crate::press::KIND,
        crate::foundry::KIND,
        crate::foundry::ELECTRIC_KIND,
        crate::oil::KIND,
    ]
}

fn coke_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    brick_cube(ctrl, front, &COKE_BRICKS)
}

fn blast_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    brick_cube(ctrl, front, &BLAST_BRICKS)
}

/// A 3 x 3 x 3 cube of `brick` behind the controller, which sits in the middle of its front.
fn brick_cube(ctrl: [i32; 3], front: Dir, brick: &'static Block) -> Vec<([i32; 3], Expect)> {
    let o = front.offset();
    let center = [ctrl[0] - o[0], ctrl[1] - o[1], ctrl[2] - o[2]];
    let mut cells = Vec::with_capacity(26);
    for dy in -1..=1 {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let p = add(center, [dx, dy, dz]);
                if p != ctrl {
                    cells.push((p, Expect::Block(brick)));
                }
            }
        }
    }
    cells
}

pub fn register(r: &mut Registry) {
    for (brick, name) in [(&COKE_BRICKS, "coke_bricks"), (&BLAST_BRICKS, "blast_bricks")] {
        r.block(brick)
            .texture(name)
            .hardness(2.5)
            .mineable("pickaxe")
            .needs_tool(0)
            .on_use(use_part)
            .tab(&TAB);
    }

    r.liquid(&CREOSOTE)
        .opacity(6)
        .drag(0.5)
        .flow_delay(20)
        .drop_off(2)
        .tag("creosote")
        .bucket(&CREOSOTE_BUCKET, &BUCKET, &TAB);

    r.recipe_kind(&COKING)
        .inputs(1, 1)
        .outputs(1, 1)
        .info_line("recipe.ironworks.coking.info", &["ironworks:creosote", "time"]);
    r.shapeless(&COKING, "coke", 1, &["#gems/coal"], 900).value(&CREOSOTE_MB, 500);
    r.shapeless(&COKING, "coke_block", 1, &["base:coal_block"], 8100).value(&CREOSOTE_MB, 4500);
    // Baked long enough, coke turns to graphite: the arc furnace's electrodes are made of it.
    r.shapeless(&COKING, "graphite", 3, &["coke_block"], 3600).value(&CREOSOTE_MB, 0);

    r.recipe_kind(&BLASTING).inputs(1, 1).outputs(2, 1);
    r.shapeless(&BLASTING, "steel_ingot", 1, &["#ingots/iron"], 1200).output("slag", 1);
    r.shapeless(&BLASTING, "steel_block", 1, &["base:iron_block"], 10800).output("slag", 9);

    coke_oven(r);
    blast_furnace(r);
}

/// The controller block: faces the player, shows whether it is formed and working.
pub fn controller_block<'r>(b: BlockBuilder<'r>, side: &'static str, front: &'static str, glow: [u8; 3]) -> BlockBuilder<'r> {
    let idle = format!("{front}_idle");
    let lit_front = format!("{front}_lit");
    b.facing(Facings::HORIZONTAL, Toward::Player)
        .prop("formed", ["false", "true"])
        .prop("lit", ["false", "true"])
        .states(move |p, s| {
            let formed = p.is("formed", "true");
            let lit = formed && p.is("lit", "true");
            let mut f = [side; 6];
            f[p.facing().face() as usize] = if !formed {
                idle.as_str()
            } else if lit {
                lit_front.as_str()
            } else {
                front
            };
            let s = s.faces(f);
            if lit { s.light_rgb(glow[0], glow[1], glow[2]) } else { s }
        })
        .hardness(3.5)
        .mineable("pickaxe")
        .needs_tool(0)
        .tab(&TAB)
}

fn coke_oven(r: &mut Registry) {
    r.entity_component(&COKING_STATE, Coking::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&COKING_STATE, tick_coke_ovens);
    r.machine(&COKE_OVEN, &COKE_OVEN_MENU)
        .block(|b| controller_block(b, "coke_bricks", "coke_oven_front", [14, 9, 4]))
        .group("input", Slots::single().priority(1))
        .group("output", Slots::single().output())
        .group("bucket_in", Slots::single().limit(1).tooltip("ironworks.bucket_slot"))
        .group("bucket_out", Slots::single().output())
        .recipes(&COKING)
        .attach(&COKING_STATE)
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                status_line(ui, |c| c.menu_component(&COKING_STATE).is_some_and(|s| s.formed != 0));
                ui.row(S::row().gap(8.0), |ui| {
                    ui.spacer();
                    ui.group("input");
                    ui.recipe_arrow_bind(|c| c.menu_component(&COKING_STATE).map_or(0.0, |s| ratio(s.work, s.work_max)));
                    ui.group("output");
                    ui.spacer();
                    ui.progress_bind_dir("ironworks_tank", S::default().size(12.0, 44.0), abi::ui_dir::UP, |c| {
                        c.menu_component(&COKING_STATE).map_or(0.0, |s| ratio(s.creosote, TANK))
                    });
                    ui.column(S::col().gap(2.0), |ui| {
                        ui.group("bucket_in");
                        ui.group("bucket_out");
                    });
                    ui.spacer();
                });
                ui.text_bind(|c, out| {
                    let mb = c.menu_component(&COKING_STATE).map_or(0, |s| s.creosote);
                    out.set("ironworks.tank", &[Arg::Int(mb as i64), Arg::Int(TANK as i64)]);
                });
                ui.player_inventory(true);
            });
        });
}

fn blast_furnace(r: &mut Registry) {
    r.entity_component(&BLASTING_STATE, Blasting::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&BLASTING_STATE, tick_blast_furnaces);
    r.machine(&BLAST_FURNACE, &BLAST_FURNACE_MENU)
        .block(|b| controller_block(b, "blast_bricks", "blast_furnace_front", [15, 10, 4]))
        .group("input", Slots::single())
        .group("fuel", Slots::single().accepts("blast_fuel").tooltip("ironworks.blast_fuel_slot"))
        .group("output", Slots::single().output())
        .group("slag", Slots::single().output())
        .recipes(&BLASTING)
        .attach(&BLASTING_STATE)
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                status_line(ui, |c| c.menu_component(&BLASTING_STATE).is_some_and(|s| s.formed != 0));
                ui.row(S::row().gap(8.0), |ui| {
                    ui.spacer();
                    ui.column(S::col().gap(2.0), |ui| {
                        ui.group("input");
                        ui.progress_bind_dir("flame", S::default().size(14.0, 14.0), abi::ui_dir::UP, |c| {
                            c.menu_component(&BLASTING_STATE).map_or(0.0, |s| ratio(s.burn, s.burn_max))
                        });
                        ui.group("fuel");
                    });
                    ui.recipe_arrow_bind(|c| c.menu_component(&BLASTING_STATE).map_or(0.0, |s| ratio(s.work, s.work_max)));
                    ui.column(S::col().gap(2.0), |ui| {
                        ui.group("output");
                        ui.group("slag");
                    });
                    ui.spacer();
                });
                ui.player_inventory(true);
            });
        });
}

/// "Formed" or how to form it, under the title.
pub fn status_line(ui: &mut Ui, formed: impl Fn(&ClientView) -> bool + Send + Sync + 'static) {
    ui.text_bind(move |c, out| {
        let key = if formed(c) { "ironworks.status.formed" } else { "ironworks.status.unformed" };
        out.set(key, &[]);
    });
}

pub fn ratio(a: u32, b: u32) -> f32 {
    if b == 0 { 0.0 } else { (a as f32 / b as f32).min(1.0) }
}

// ---------------------------------------------------------------------------------------------
// The structure

pub fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn facing_at(w: &World, pos: [i32; 3]) -> Option<Dir> {
    w.prop(pos, "facing").and_then(Dir::from_name)
}

/// The cells of the structure whose controller is at `ctrl`, if it faces somewhere.
pub fn cells(w: &World, k: Kind, ctrl: [i32; 3]) -> Option<Vec<([i32; 3], Expect)>> {
    Some((k.layout)(ctrl, facing_at(w, ctrl)?))
}

/// Whether the structure around the controller at `ctrl` is all there: `None` while part of it
/// is not loaded, so a structure on the edge of the loaded world doesn't fall apart.
pub fn structure_ok(w: &World, k: Kind, ctrl: [i32; 3]) -> Option<bool> {
    for (p, want) in cells(w, k, ctrl)? {
        let state = w.get_loaded(p)?;
        let ok = match want {
            Expect::Block(b) => b.is(state),
            Expect::Air => state == 0 || state_flags(state) & abi::block_flags::REPLACEABLE != 0 || crate::metals::MOLTEN.is(state),
        };
        if !ok {
            return Some(false);
        }
    }
    Some(true)
}

/// A controller of kind `k` whose structure holds the block at `pos`.
fn controller_for(w: &World, k: Kind, pos: [i32; 3]) -> Option<[i32; 3]> {
    // Only blocks this kind is built of can be part of it: don't search around anything else.
    let here = w.get(pos);
    let part = (k.layout)([0; 3], Dir::North)
        .iter()
        .any(|(_, e)| matches!(e, Expect::Block(b) if b.is(here)));
    if !part {
        return None;
    }
    // The foundry reaches 4 blocks back from its controller.
    for dy in -4..=4 {
        for dz in -4..=4 {
            for dx in -4..=4 {
                let p = add(pos, [dx, dy, dz]);
                if !k.controller.is(w.get(p)) {
                    continue;
                }
                let held = cells(w, k, p).is_some_and(|c| c.iter().any(|(q, e)| *q == pos && matches!(e, Expect::Block(_))));
                if held {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn is_formed(w: &World, ctrl: [i32; 3]) -> bool {
    w.prop(ctrl, "formed") == Some("true")
}

fn unform(w: &World, ctrl: [i32; 3]) {
    w.set_prop(ctrl, "formed", "false");
    w.set_prop(ctrl, "lit", "false");
}

/// The forge hammer on a part of a structure or its controller: forms it if it is built right.
pub fn hammer_use(u: &mut ItemUse) -> bool {
    let w = u.world();
    // A held use finishes without a target: look again for the block the player faces.
    let Some(pos) = u.target().map(|(p, _)| p).or_else(|| w.look_at(u.player(), 6.0, false).map(|l| l.pos)) else {
        return false;
    };
    if crate::blueprint::hammer_build(&w, u.player(), pos) {
        return true;
    }
    let state = w.get(pos);
    for (i, k) in kinds().into_iter().enumerate() {
        let ctrl = if k.controller.is(state) { Some(pos) } else { controller_for(&w, k, pos) };
        let Some(ctrl) = ctrl else { continue };
        if is_formed(&w, ctrl) || crate::construct::building(ctrl) {
            return true;
        }
        if structure_ok(&w, k, ctrl) == Some(true) {
            // Built up before the player's eyes; the controller switches on when it is done.
            return crate::construct::start(&w, i, ctrl);
        }
    }
    // Not a structure: a ground slam that hits and throws back what stands around.
    slam(&w, u.player(), pos);
    true
}

/// Damage and reach of the hammer's slam.
const SLAM_DAMAGE: f32 = 7.0;
const SLAM_RADIUS: f64 = 3.5;

/// The charged hammer brought down on `pos`: sparks, a clang, and everything within reach but
/// `player` is hurt and thrown away from it.
fn slam(w: &World, player: u64, pos: [i32; 3]) {
    let c = [pos[0] as f64 + 0.5, pos[1] as f64 + 1.0, pos[2] as f64 + 0.5];
    w.spawn_particles(&Particle::named("build_pixel"), c).count(40).spread(1.2).speed(2.2);
    w.spawn_particles(&Particle::named("core:poof"), c).count(10).spread(0.8);
    w.play_sound(&Sound::named("construct.clank"), c, 1.0);
    for id in w.near_bodies(c, SLAM_RADIUS) {
        if id == player {
            continue;
        }
        let Some(e) = w.entity(id) else { continue };
        let d = [e.pos[0] - c[0], 0.0, e.pos[2] - c[2]];
        let len = (d[0] * d[0] + d[2] * d[2]).sqrt().max(0.3);
        let near = 1.0 - (len / SLAM_RADIUS).min(1.0);
        w.damage(id, SLAM_DAMAGE * (0.5 + 0.5 * near as f32), player, abi::damage::ATTACK);
        w.push(id, [d[0] / len * (0.6 + near), 0.45 + 0.3 * near, d[2] / len * (0.6 + near)]);
    }
}

/// Using a part of a formed structure opens its controller, unless the hand holds the hammer.
pub fn use_part(u: &mut Use) -> bool {
    let w = u.world();
    let player = u.player();
    let held = w.inventory(player).get(w.selected_slot(player));
    if !held.is_empty() && held.item == HAMMER.id() {
        return false;
    }
    for k in kinds() {
        let Some(ctrl) = controller_for(&w, k, u.pos()) else { continue };
        if !is_formed(&w, ctrl) {
            continue;
        }
        let id = w.block_entity(ctrl);
        if id != 0 {
            if crate::fluids::bucket_use(&w, player, id) {
                return true;
            }
            w.open_menu(player, k.menu, id);
            return true;
        }
    }
    false
}

/// Called from a controller's tick: whether it is formed, unforming it when a part went missing
/// (looked at once a second, and after time it missed).
pub fn formed_now(w: &World, k: Kind, id: u64, pos: [i32; 3], ticks: u32) -> bool {
    if !is_formed(w, pos) {
        return false;
    }
    if (ticks > 1 || (w.time() + id) % CHECK_EVERY == 0) && structure_ok(w, k, pos) == Some(false) {
        unform(w, pos);
        if let Some(front) = facing_at(w, pos) {
            crate::construct::flatten(w, k, pos, front);
        }
        return false;
    }
    true
}

pub fn set_lit(w: &World, pos: [i32; 3], lit: bool) {
    let want = if lit { "true" } else { "false" };
    if w.prop(pos, "lit") != Some(want) {
        w.set_prop(pos, "lit", want);
    }
}

/// Whether `out` still fits on top of `slot`.
pub fn fits(slot: ItemStack, out: ItemStack) -> bool {
    out.is_empty() || slot.is_empty() || (slot.stacks_with(&out) && slot.count + out.count <= max_stack(out.item))
}

pub fn put(slot: ItemStack, out: ItemStack) -> ItemStack {
    if out.is_empty() {
        slot
    } else if slot.is_empty() {
        out
    } else {
        slot.grow(out.count)
    }
}

// ---------------------------------------------------------------------------------------------
// Coke oven

fn tick_coke_ovens(b: &mut SystemBatch<Coking>) {
    let w = b.world();
    let k = COKE_OVEN_KIND;
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let inv = w.inventory(id);
        fill_buckets(&inv, s);
        s.formed = formed_now(&w, k, id, pos, ticks) as u32;
        if s.formed == 0 {
            s.work = 0;
            continue;
        }
        let mut left = ticks;
        let mut active = false;
        while left > 0 {
            let (input_slot, output_slot) = (inv.group("input"), inv.group("output"));
            let (input, output) = (input_slot.get(0), output_slot.get(0));
            let recipe = (!input.is_empty()).then(|| recipe_find(&COKING, &[input])).flatten();
            let Some(recipe) = recipe else {
                s.work = 0;
                s.work_max = 0;
                break;
            };
            let out = recipe.outputs().first().map_or(ItemStack::EMPTY, |o| o.0);
            let creosote = recipe.value(&CREOSOTE_MB).unwrap_or(0);
            // A full tank or output stops the oven, like a furnace with a full output.
            if !fits(output, out) || s.creosote + creosote > TANK {
                break;
            }
            active = true;
            s.work_max = recipe.time().max(1);
            let step = left.min(s.work_max.saturating_sub(s.work)).max(1);
            s.work += step;
            left -= step;
            if s.work >= s.work_max {
                let mut stacks = [input];
                if recipe.consume(&mut stacks) {
                    input_slot.set(0, stacks[0]);
                    output_slot.set(0, put(output, out));
                    s.creosote += creosote;
                }
                s.work = 0;
                fill_buckets(&inv, s);
            }
        }
        set_lit(&w, pos, active);
    }
}

/// An empty bucket in the oven's bucket slot comes out full of creosote.
fn fill_buckets(inv: &Inventory, s: &mut Coking) {
    let Some(bucket_in) = inv.find_group("bucket_in") else { return };
    let bucket_out = inv.group("bucket_out");
    let (empty, full) = (bucket_in.get(0), bucket_out.get(0));
    if s.creosote >= BUCKET_MB && !empty.is_empty() && empty.item == BUCKET.id() && full.is_empty() {
        bucket_in.set(0, empty.shrink(1));
        bucket_out.set(0, ItemStack::new(CREOSOTE_BUCKET.id(), 1));
        s.creosote -= BUCKET_MB;
    }
}

// ---------------------------------------------------------------------------------------------
// Blast furnace

fn tick_blast_furnaces(b: &mut SystemBatch<Blasting>) {
    let w = b.world();
    let k = BLAST_FURNACE_KIND;
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        s.formed = formed_now(&w, k, id, pos, ticks) as u32;
        if s.formed == 0 {
            s.work = 0;
            s.burn = 0;
            continue;
        }
        let inv = w.inventory(id);
        let mut left = ticks;
        while left > 0 {
            let (input_slot, fuel_slot) = (inv.group("input"), inv.group("fuel"));
            let (output_slot, slag_slot) = (inv.group("output"), inv.group("slag"));
            let (input, fuel, output, slag) = (input_slot.get(0), fuel_slot.get(0), output_slot.get(0), slag_slot.get(0));
            let recipe = (!input.is_empty()).then(|| recipe_find(&BLASTING, &[input])).flatten();
            let outs = recipe.as_ref().map(|r| r.outputs()).unwrap_or_default();
            let main = outs.first().map_or(ItemStack::EMPTY, |o| o.0);
            let extra = outs.get(1).map_or(ItemStack::EMPTY, |o| o.0);
            let Some(recipe) = recipe.filter(|_| fits(output, main) && fits(slag, extra)) else {
                // Nothing to do: the fire burns down and the work cools off.
                s.burn = s.burn.saturating_sub(left);
                s.work = 0;
                break;
            };
            if s.burn == 0 {
                match BLAST_FUEL.on_item(fuel.item).filter(|_| !fuel.is_empty()) {
                    Some(t) => {
                        s.burn = t;
                        s.burn_max = t;
                        fuel_slot.set(0, use_one(fuel));
                    }
                    None => break,
                }
            }
            s.work_max = recipe.time().max(1);
            let step = left.min(s.work_max.saturating_sub(s.work)).min(s.burn).max(1);
            s.work += step;
            s.burn = s.burn.saturating_sub(step);
            left -= step.min(left);
            if s.work >= s.work_max {
                let mut stacks = [input];
                if recipe.consume(&mut stacks) {
                    input_slot.set(0, stacks[0]);
                    output_slot.set(0, put(output, main));
                    slag_slot.set(0, put(slag, extra));
                }
                s.work = 0;
            }
        }
        set_lit(&w, pos, s.burn > 0);
    }
}

/// The block entity that takes items for the block at `pos`: its own (a chest, a furnace), or,
/// for any part of a formed multiblock, its controller's. 0 if none.
pub fn item_owner(w: &World, pos: [i32; 3]) -> u64 {
    let id = w.block_entity(pos);
    if id != 0 {
        return id;
    }
    for k in kinds() {
        if let Some(ctrl) = controller_for(w, k, pos) {
            if is_formed(w, ctrl) {
                return w.block_entity(ctrl);
            }
        }
    }
    0
}

/// Turns the machine part `body` (a kinematic entity whose model's +z is its front) to face
/// `front`, if it doesn't yet: set every tick, as a body spawned this tick can't be turned yet.
pub fn face_body(w: &World, body: u64, front: Dir) {
    let o = front.offset();
    let yaw = (o[0] as f32).atan2(o[2] as f32);
    if let Some(mut e) = w.entity(body) {
        if (e.yaw - yaw).abs() > 1e-3 {
            e.yaw = yaw;
            w.set_entity(body, &e);
        }
    }
}
