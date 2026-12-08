//! Casting: a pouring spout on a foundry's wall lets the metal at the bottom of its pool run down
//! into the casting table below it, where a stencil gives it its shape.
//!
//! - **Stencils**: ingot, plate, rod, gear and block; a steel plate with the shape pressed in.  A steel
//!   stencil is never used up; a sand one (cheap, eight from one imprint) crumbles after one cast.
//! - **Pouring spout**: placed against a formed foundry (on any of its blocks), its spout over a
//!   casting table. Using it starts pouring; it stops by itself when the stencil is full, the
//!   foundry runs dry or goes cold. A stream of metal shows while it pours.
//! - **Casting table**: holds the stencil and the cast. Full, the metal glows a few seconds, cools
//!   and sets; the cast lies in its result slot (an extractor can take it) and the table takes
//!   the next pour once it is out.

use weft_sdk::*;

use crate::TAB;
use crate::foundry;
use crate::metals::{self, METALS, SHAPES};
use crate::multiblock::{fits, put};

pub static SPOUT: Block = Block::named("pouring_spout");
pub static TABLE: Block = Block::named("casting_table");
static SPOUT_ENTITY: Entity = Entity::named("pouring_spout");
static TABLE_MENU: Menu = Menu::named("casting_table");

/// Millibuckets a pour moves per tick, and ticks a full cast takes to set.
const POUR_RATE: u32 = 10;
const COOL_TICKS: u32 = 60;

value! {
    #[derive(Default)]
    pub struct Pour { pub active: u32 }
}
static POUR: Component<Pour> = Component::named("ironworks:pour");

value! {
    #[derive(Default)]
    pub struct Cast { pub metal: u32, pub amount: u32, pub need: u32, pub cool: u32 }
}
static CAST: Component<Cast> = Component::named("ironworks:cast");

/// The stencil's shape (index into `SHAPES`) for an item.
fn stencil_shape(item: u32) -> Option<usize> {
    let name = item_name(item);
    let name = name.strip_prefix("ironworks:")?;
    let shape = name.strip_prefix("sand_").unwrap_or(name).strip_suffix("_stencil")?;
    SHAPES.iter().position(|(s, _)| *s == shape)
}

/// Whether `item` is a sand stencil, used up by its cast.
fn is_sand(item: u32) -> bool {
    item_name(item).starts_with("ironworks:sand_")
}

pub fn register(r: &mut Registry) {
    for (shape, _) in SHAPES {
        let name: &'static str = Box::leak(format!("{shape}_stencil").into_boxed_str());
        r.item(Item::generated(name.into())).texture(name).max_stack(1).tag("casting_stencils").tab(&TAB);
        let sand: &'static str = Box::leak(format!("sand_{shape}_stencil").into_boxed_str());
        r.item(Item::generated(sand.into())).texture(sand).max_stack(16).tag("casting_stencils").tab(&TAB);
    }

    // The spout, on a wall: a short channel sticking out with a lip pointing down, and the
    // stream under it while it pours.
    r.block(&SPOUT)
        .facing(Facings::HORIZONTAL, Toward::Player)
        .prop("pouring", 0..=(METALS.len() as u32))
        .states(|p, s| {
            let frame = p.frame();
            let brick = ("foundry_bricks", [-1.0, 0.0, 0.0, 0.0]);
            let mut s = s
                .framed_box(frame, [5.0, 8.0, 10.0], [11.0, 10.0, 16.0], [brick; 6])
                .framed_box(frame, [5.0, 10.0, 10.0], [6.0, 12.0, 16.0], [brick; 6])
                .framed_box(frame, [10.0, 10.0, 10.0], [11.0, 12.0, 16.0], [brick; 6])
                .framed_box(frame, [6.0, 6.0, 10.0], [10.0, 8.0, 12.0], [brick; 6]);
            let pouring = p.int("pouring") as usize;
            if pouring > 0 {
                let m = &METALS[pouring - 1];
                let tex = format!("molten_{}", m.name);
                let f = (tex.as_str(), [-1.0, 0.0, 0.0, 0.0]);
                // The falling stream: the metal pouring down (a strip that scrolls down).
                let fall = format!("molten_{}_fall", m.name);
                let g = (fall.as_str(), [-1.0, 0.0, 0.0, 0.0]);
                s = s
                    .framed_box(frame, [7.0, 0.0, 10.5], [9.0, 6.0, 12.5], [g; 6])
                    .framed_box(frame, [6.5, 8.5, 11.0], [9.5, 9.5, 16.0], [f; 6])
                    .light_rgb(m.light[0], m.light[1], m.light[2]);
            }
            s.framed_selection(frame, [5.0, 6.0, 10.0], [11.0, 12.0, 16.0])
                .framed_collision(frame, [5.0, 6.0, 10.0], [11.0, 12.0, 16.0])
        })
        .hardness(2.0)
        .mineable("pickaxe")
        .on_use(use_spout)
        .tab(&TAB);
    drop(r.entity(&SPOUT_ENTITY).flags(abi::entity_flags::NO_GRAVITY | abi::entity_flags::INVULNERABLE));
    r.entity_component(&POUR, Pour::default(), component_flags::SAVE);
    r.attach(&SPOUT_ENTITY, &POUR);
    r.block_entity(&SPOUT, &SPOUT_ENTITY, 0);
    r.system(&POUR, tick_spouts);

    r.entity_component(&CAST, Cast::default(), component_flags::SAVE | component_flags::SYNC_MENU);
    r.system(&CAST, tick_tables);
    r.machine(&TABLE, &TABLE_MENU)
        .block(|b| {
            b.prop("stencil", 0..=(SHAPES.len() as u32))
                .prop("sand", ["false", "true"])
                .prop("metal", 0..=(METALS.len() as u32))
                .prop("fill", 0..=4)
                .prop("hot", ["false", "true"])
                .states(table_model)
                .hardness(2.5)
                .mineable("pickaxe")
                .tab(&TAB)
        })
        .group("stencil", Slots::single().limit(16).accepts("casting_stencils").tooltip("ironworks.casting.stencil_slot"))
        .group("result", Slots::single().output())
        .attach(&CAST)
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                ui.row(S::row().gap(8.0), |ui| {
                    ui.spacer();
                    ui.group("stencil");
                    ui.recipe_arrow_bind(|c| {
                        c.menu_component(&CAST).map_or(0.0, |s| {
                            if s.need == 0 {
                                0.0
                            } else if s.amount < s.need {
                                s.amount as f32 / s.need as f32 * 0.5
                            } else {
                                0.5 + s.cool as f32 / COOL_TICKS as f32 * 0.5
                            }
                        })
                    });
                    ui.group("result");
                    ui.spacer();
                });
                ui.text_bind(|c, out| {
                    let s = c.menu_component(&CAST).unwrap_or_default();
                    if s.need == 0 {
                        out.set("ironworks.casting.empty", &[]);
                    } else if s.amount < s.need {
                        out.set("ironworks.casting.filling", &[Arg::Int(s.amount as i64), Arg::Int(s.need as i64)]);
                    } else {
                        out.set("ironworks.casting.cooling", &[]);
                    }
                });
                ui.player_inventory(true);
            });
        });
}

/// The table: four legs and a thick top, the stencil sunk into it, the metal in the stencil.
fn table_model<'s>(p: &Props, s: State<'s>) -> State<'s> {
    let brick = |t: &'static str| (t, [-1.0, 0.0, 0.0, 0.0]);
    let mut s = s
        .texture("foundry_bricks")
        .model_box_faces([0.0, 10.0, 0.0], [16.0, 15.0, 16.0], [brick("foundry_bricks"), brick("foundry_bricks"), brick("foundry_bricks"), brick("casting_table_top"), brick("foundry_bricks"), brick("foundry_bricks")]);
    for (x, z) in [(1.0, 1.0), (12.0, 1.0), (1.0, 12.0), (12.0, 12.0)] {
        s = s.model_box_faces([x, 0.0, z], [x + 3.0, 10.0, z + 3.0], [brick("foundry_bricks"); 6]);
    }
    let stencil = p.int("stencil") as usize;
    if stencil > 0 {
        let f = brick(if p.is("sand", "true") { "sand_casting_stencil" } else { "casting_stencil" });
        s = s.model_box_faces([2.0, 15.0, 2.0], [14.0, 15.5, 14.0], [f; 6]);
    }
    let (metal, fill) = (p.int("metal") as usize, p.int("fill") as f32);
    if metal > 0 && fill > 0.0 {
        let m = &METALS[metal - 1];
        let hot = p.is("hot", "true");
        let tex = if hot { format!("molten_{}", m.name) } else { m.block.rsplit(':').next().unwrap_or("iron_block").to_string() };
        let tex: &'static str = Box::leak(tex.into_boxed_str());
        let f = brick(tex);
        // Shaped like what it casts: a bar, a thin sheet, a rod, a disc, a whole slab.
        let (lo, hi) = match SHAPES[stencil.max(1) - 1].0 {
            "plate" => ([3.0, 15.5, 3.0], [13.0, 15.5 + 0.25 * fill, 13.0]),
            "rod" => ([7.0, 15.5, 2.0], [9.0, 15.5 + 0.5 * fill, 14.0]),
            "gear" => ([4.0, 15.5, 4.0], [12.0, 15.5 + 0.5 * fill, 12.0]),
            "block" => ([2.5, 15.5, 2.5], [13.5, 15.5 + 0.5 * fill, 13.5]),
            _ => ([5.0, 15.5, 3.0], [11.0, 15.5 + 0.5 * fill, 13.0]),
        };
        s = s.model_box_faces(lo, hi, [f; 6]);
        if hot {
            s = s.light_rgb(m.light[0], m.light[1], m.light[2]);
        }
    }
    s.collision([0.0; 3], [16.0, 15.5, 16.0]).selection([0.0; 3], [16.0, 16.0, 16.0])
}

/// What the table at `pos` (its entity) still takes, and of which metal: `None` if it can't take
/// any (no stencil, a cast waiting, cooling).
fn table_wants(w: &World, table: u64, metal: usize) -> Option<u32> {
    let inv = w.inventory(table);
    let stencil = inv.group("stencil").get(0);
    let shape = (!stencil.is_empty()).then(|| stencil_shape(stencil.item)).flatten()?;
    let product = metals::product(metal, SHAPES[shape].0)?;
    if !fits(inv.group("result").get(0), ItemStack::new(product, 1)) || !inv.group("result").get(0).is_empty() {
        return None;
    }
    let c = w.component(table, &CAST)?;
    if c.need == 0 {
        return Some(SHAPES[shape].1);
    }
    (c.metal as usize == metal + 1 && c.amount < c.need).then(|| c.need - c.amount)
}

fn use_spout(u: &mut Use) -> bool {
    let w = u.world();
    let id = w.block_entity(u.pos());
    let Some(p) = w.component_mut(id, &POUR) else { return false };
    p.active = (p.active == 0) as u32;
    true
}

fn tick_spouts(b: &mut SystemBatch<Pour>) {
    let w = b.world();
    for (id, s, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let mut pouring = 0;
        if s.active != 0 {
            pouring = pour(&w, pos, ticks);
            if pouring == 0 {
                s.active = 0;
            }
        }
        let want = pouring.to_string();
        if w.prop(pos, "pouring") != Some(want.as_str()) {
            w.set_prop(pos, "pouring", &want);
        }
    }
}

/// One tick of pouring from the foundry behind the spout at `pos` into the table under it: the
/// metal poured (index + 1), 0 if nothing could run.
fn pour(w: &World, pos: [i32; 3], ticks: u32) -> usize {
    let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) else { return 0 };
    let o = front.offset();
    let behind = [pos[0] - o[0], pos[1], pos[2] - o[2]];
    let foundry = foundry::foundry_at(w, behind);
    let below = [pos[0], pos[1] - 1, pos[2]];
    let table = if TABLE.is(w.get(below)) { w.block_entity(below) } else { 0 };
    let converter = if crate::bessemer::CONVERTER.is(w.get(below)) { w.block_entity(below) } else { 0 };
    if foundry == 0 || (table == 0 && converter == 0) {
        return 0;
    }
    let Some((metal, _)) = foundry::bottom(w, foundry) else { return 0 };
    if converter != 0 {
        let want = crate::bessemer::wants(w, converter, metal).min(POUR_RATE * ticks);
        let n = foundry::drain(w, foundry, metal, want);
        crate::bessemer::charge(w, converter, n);
        return if n > 0 { metal + 1 } else { 0 };
    }
    let Some(want) = table_wants(w, table, metal) else { return 0 };
    let n = foundry::drain(w, foundry, metal, want.min(POUR_RATE * ticks));
    if cast_into(w, table, metal, n) == 0 {
        return 0;
    }
    metal + 1
}

/// Pours up to `mb` of `metal` into the casting table `table`; how much it took.
pub fn cast_into(w: &World, table: u64, metal: usize, mb: u32) -> u32 {
    let Some(want) = table_wants(w, table, metal) else { return 0 };
    let n = want.min(mb);
    if n == 0 {
        return 0;
    }
    let inv = w.inventory(table);
    let stencil = inv.group("stencil").get(0);
    let need = stencil_shape(stencil.item).map_or(0, |s| SHAPES[s].1);
    if let Some(c) = w.component_mut(table, &CAST) {
        if c.need == 0 {
            *c = Cast { metal: metal as u32 + 1, amount: 0, need, cool: 0 };
        }
        c.amount += n;
    }
    n
}

fn tick_tables(b: &mut SystemBatch<Cast>) {
    let w = b.world();
    for (id, c, ticks) in b.iter_mut() {
        let Some(st) = w.entity(id) else { continue };
        let pos = st.block_pos();
        let inv = w.inventory(id);
        let stencil = inv.group("stencil").get(0);
        let shape = (!stencil.is_empty()).then(|| stencil_shape(stencil.item)).flatten();
        // The stencil taken out half way: the metal spills (is lost).
        if shape.is_none() && c.need > 0 {
            *c = Cast::default();
        }
        if c.need > 0 && c.amount >= c.need {
            c.cool += ticks;
            if c.cool >= COOL_TICKS {
                let metal = c.metal as usize - 1;
                if let Some(item) = shape.and_then(|s| metals::product(metal, SHAPES[s].0)) {
                    let result = inv.group("result");
                    result.set(0, put(result.get(0), ItemStack::new(item, 1)));
                    if is_sand(stencil.item) {
                        inv.group("stencil").set(0, stencil.shrink(1));
                    }
                }
                *c = Cast::default();
            }
        }
        // What the table shows: the stencil, and the metal in it (molten, or set until taken).
        let result = inv.group("result").get(0);
        let (metal, fill, hot) = if c.need > 0 {
            (c.metal, (c.amount * 4).div_ceil(c.need).min(4), true)
        } else if !result.is_empty() {
            (metals::melts(result.item).map_or(0, |(m, _)| m as u32 + 1), 4, false)
        } else {
            (0, 0, false)
        };
        let want = [
            ("stencil", shape.map_or(0, |s| s + 1).to_string()),
            ("sand", (!stencil.is_empty() && is_sand(stencil.item)).to_string()),
            ("metal", metal.to_string()),
            ("fill", fill.to_string()),
            ("hot", hot.to_string()),
        ];
        for (k, v) in &want {
            if w.prop(pos, k) != Some(v.as_str()) {
                w.set_prop(pos, k, v);
            }
        }
    }
}
