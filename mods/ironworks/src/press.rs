//! The steam press: a small multiblock that stamps iron and steel ingots into plates, rods and
//! gears, run on steam from pipes.
//!
//! Shape (2 wide, 1 deep, 2 tall), the controller at the bottom left of the front:
//! - bottom: the controller and a press casing to its right
//! - top: two press heads
//!
//! The mold in its mold slot decides the shape and is never used up; ingots go in the input slot
//! (conveyors fill it too) and the stamped parts come out in the output slot.

use weft_sdk::*;

use crate::TAB;
use crate::multiblock::{self, Expect, Kind, fits, put, ratio, set_lit, status_line};
use crate::steam::{STEAM, SteamTank};

pub static PRESS: Block = Block::named("steam_press");
pub static PRESS_CASING: Block = Block::named("press_casing");
pub static PRESS_HEAD: Block = Block::named("press_head");
static PRESS_MENU: Menu = Menu::named("steam_press");
pub static PRESSING: RecipeKind = RecipeKind::named("pressing");

pub const KIND: Kind = Kind { controller: &PRESS, menu: &PRESS_MENU, layout: press_layout };

pub static PLATE_MOLD: Item = Item::named("plate_mold");
pub static ROD_MOLD: Item = Item::named("rod_mold");
pub static GEAR_MOLD: Item = Item::named("gear_mold");
static IRON: Tag = Tag::named("ingots/iron");
static STEEL: Tag = Tag::named("ingots/steel");

/// Ticks per stamping, and the steam it uses each tick.
const PRESS_TICKS: u32 = 60;
const STEAM_PER_TICK: u32 = 8;
const STEAM_TANK: u32 = 4_000;

/// What each mold makes: (mold, metal, ingots it takes, part, how many).
fn shapes() -> [(&'static Item, &'static Tag, u32, &'static str, u32); 6] {
    [
        (&PLATE_MOLD, &IRON, 1, "iron_plate", 1),
        (&PLATE_MOLD, &STEEL, 1, "steel_plate", 1),
        (&ROD_MOLD, &IRON, 1, "iron_rod", 2),
        (&ROD_MOLD, &STEEL, 1, "steel_rod", 2),
        (&GEAR_MOLD, &IRON, 2, "iron_gear", 1),
        (&GEAR_MOLD, &STEEL, 2, "steel_gear", 1),
    ]
}

value! {
    #[derive(Default)]
    pub struct Press { pub formed: u32, pub work: u32, pub work_max: u32 }
}
static PRESS_STATE: Component<Press> = Component::named("ironworks:steam_press");

/// A cell `across` to the right and `up` above the controller.
fn cell(ctrl: [i32; 3], front: Dir, across: i32, up: i32) -> [i32; 3] {
    let o = front.offset();
    let r = [-o[2], 0, o[0]];
    [ctrl[0] + r[0] * across, ctrl[1] + up, ctrl[2] + r[2] * across]
}

fn press_layout(ctrl: [i32; 3], front: Dir) -> Vec<([i32; 3], Expect)> {
    vec![
        (cell(ctrl, front, 1, 0), Expect::Block(&PRESS_CASING)),
        (cell(ctrl, front, 0, 1), Expect::Block(&PRESS_HEAD)),
        (cell(ctrl, front, 1, 1), Expect::Block(&PRESS_HEAD)),
    ]
}

pub fn register(r: &mut Registry) {
    for (mold, tex) in [(&PLATE_MOLD, "plate_mold"), (&ROD_MOLD, "rod_mold"), (&GEAR_MOLD, "gear_mold")] {
        r.item(mold).texture(tex).max_stack(1).tag("press_molds").tab(&TAB);
    }
    for (metal, tag) in [("iron", "iron"), ("steel", "steel")] {
        for part in ["plate", "rod", "gear"] {
            let name: &'static str = Box::leak(format!("{metal}_{part}").into_boxed_str());
            let item: &'static Item = Box::leak(Box::new(Item::named(name)));
            r.item(item).texture(name).tag(&format!("{part}s/{tag}")).tab(&TAB);
        }
    }

    r.block(&PRESS_CASING)
        .texture("press_casing")
        .hardness(4.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);
    r.block(&PRESS_HEAD)
        .textures("press_head_top", "press_head", "press_head_bottom")
        .hardness(4.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .on_use(multiblock::use_part)
        .tab(&TAB);

    // Shown in the recipe viewer; the press itself goes by `shapes`.
    r.recipe_kind(&PRESSING).inputs(3, 1).outputs(1, 1);
    for (mold, metal, n, part, count) in shapes() {
        let metal = format!("#{}", metal.name());
        let mut ins = vec![mold.name(), metal.as_str()];
        if n == 2 {
            ins.push(metal.as_str());
        }
        r.shapeless(&PRESSING, part, count, &ins, PRESS_TICKS);
    }

    r.entity_component(&PRESS_STATE, Press::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&PRESS_STATE, tick_presses);
    r.machine(&PRESS, &PRESS_MENU)
        .block(|b| multiblock::controller_block(b, "press_casing", "steam_press_front", [10, 10, 12]))
        .group("mold", Slots::single().limit(1).accepts("press_molds").tooltip("ironworks.press.mold_slot"))
        .group("input", Slots::single())
        .group("output", Slots::single().output())
        .recipes(&PRESSING)
        .attach(&PRESS_STATE)
        .attach_with(&STEAM, SteamTank { stored: 0, capacity: STEAM_TANK })
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                status_line(ui, |c| c.menu_component(&PRESS_STATE).is_some_and(|s| s.formed != 0));
                ui.row(S::row().gap(6.0), |ui| {
                    ui.spacer();
                    ui.group("mold");
                    ui.group("input");
                    ui.recipe_arrow_bind(|c| c.menu_component(&PRESS_STATE).map_or(0.0, |s| ratio(s.work, s.work_max)));
                    ui.group("output");
                    ui.progress_bind_dir("ironworks_steam", S::default().size(12.0, 44.0), abi::ui_dir::UP, |c| {
                        c.menu_component(&STEAM).map_or(0.0, |s| ratio(s.stored, s.capacity))
                    });
                    ui.spacer();
                });
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&STEAM).unwrap_or_default();
                    out.set("ironworks.engine.steam", &[Arg::Int(s.stored as i64), Arg::Int(s.capacity as i64)]);
                });
                ui.player_inventory(true);
            });
        });
}

/// What the press makes from `input` with `mold`: (ingots it takes, the part).
fn shape_for(mold: ItemStack, input: ItemStack) -> Option<(u32, ItemStack)> {
    if mold.is_empty() || input.is_empty() {
        return None;
    }
    shapes().into_iter().find_map(|(m, metal, n, part, count)| {
        if m.id() != mold.item || !metal.on_item(input.item) {
            return None;
        }
        Some((n, ItemStack::new(Item::lookup(&format!("ironworks:{part}"))?, count)))
    })
}

fn tick_presses(b: &mut SystemBatch<Press>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let inv = w.inventory(id);
        s.formed = multiblock::formed_now(&w, KIND, id, pos, ticks) as u32;
        if s.formed == 0 {
            s.work = 0;
            set_lit(&w, pos, false);
            continue;
        }
        let (mold_slot, input_slot, output_slot) = (inv.group("mold"), inv.group("input"), inv.group("output"));
        let mut left = ticks;
        let mut active = false;
        while left > 0 {
            let input = input_slot.get(0);
            let Some((n, part)) = shape_for(mold_slot.get(0), input).filter(|(n, _)| input.count >= *n) else {
                s.work = 0;
                s.work_max = 0;
                break;
            };
            let output = output_slot.get(0);
            if !fits(output, part) {
                break;
            }
            let steam = w.component(id, &STEAM).map_or(0, |t| t.stored);
            let step = left.min(PRESS_TICKS.saturating_sub(s.work)).min(steam / STEAM_PER_TICK);
            if step == 0 {
                break;
            }
            if let Some(t) = w.component_mut(id, &STEAM) {
                t.stored -= step * STEAM_PER_TICK;
            }
            active = true;
            s.work_max = PRESS_TICKS;
            s.work += step;
            left -= step;
            if s.work >= PRESS_TICKS {
                input_slot.set(0, input.shrink(n));
                output_slot.set(0, put(output, part));
                s.work = 0;
                if ticks == 1 {
                    if let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) {
                        let bed = cell(pos, front, 0, 0);
                        let o = front.offset();
                        w.spawn_particles(
                            &Particle::named("core:poof"),
                            [bed[0] as f64 + 0.5 + o[0] as f64 * 0.6, bed[1] as f64 + 0.9, bed[2] as f64 + 0.5 + o[2] as f64 * 0.6],
                        )
                        .count(6)
                        .spread(0.3)
                        .speed(0.1);
                    }
                }
            }
        }
        set_lit(&w, pos, active);
    }
}
