//! The bench supplier: a rack with a copper chute, set on top of a crafting table or an assembly
//! bench. Whenever a craft there uses up the last of an ingredient in a grid slot, the supplier
//! puts the same item back into that slot from the chests (and barrels) within three blocks of
//! it. Lay the recipe out once and keep crafting; shift-clicking the result crafts until the
//! chests run out. Using the supplier opens the bench under it.

use std::collections::HashMap;
use std::sync::Mutex;

use weft_sdk::signal::Frame;
use weft_sdk::*;

use crate::TAB;
use crate::workbench::{BENCH, BENCH_MENU};

pub static SUPPLIER: Block = Block::named("bench_supplier");
static CRAFTING_TABLE: Block = Block::named("base:crafting_table");
static CRAFTING_MENU: Menu = Menu::named("base:crafting_table");

/// Chests this far from the supplier (in each direction) are drawn from.
const REACH: i32 = 3;

/// Per player: the grid as it last stood, to know what an emptied slot held.
static PATTERN: Mutex<Option<HashMap<u64, Vec<ItemStack>>>> = Mutex::new(None);

pub fn register(r: &mut Registry) {
    r.block(&SUPPLIER)
        .states(supplier_model)
        .not_solid()
        .sound_group("base:block.wood")
        .hardness(2.0)
        .mineable("axe")
        .on_use(open_below)
        .tab(&TAB);

    for menu in [&CRAFTING_MENU, &BENCH_MENU] {
        r.menu_hook(menu, abi::menu_hook::CHANGE, remember);
        r.menu_hook(menu, abi::menu_hook::TAKE, refill);
    }
}

/// A plank tray on four posts, a rail round the top and a copper chute in the middle.
fn supplier_model<'s>(_: &Props, s: State<'s>) -> State<'s> {
    let frame = Frame::new(Dir::Down, Dir::North);
    let wood = [("bench_supplier_wood", [-1.0, 0.0, 0.0, 0.0]); 6];
    let copper = [("bench_supplier_copper", [-1.0, 0.0, 0.0, 0.0]); 6];
    let mut s = s.texture("bench_supplier_wood").framed_box(frame, [0.0, 0.0, 0.0], [16.0, 2.0, 16.0], wood);
    for (x, z) in [(0.0, 0.0), (14.0, 0.0), (0.0, 14.0), (14.0, 14.0)] {
        s = s.framed_box(frame, [x, 2.0, z], [x + 2.0, 9.0, z + 2.0], wood);
    }
    for (lo, hi) in [
        ([2.0, 7.0, 0.5], [14.0, 8.5, 1.5]),
        ([2.0, 7.0, 14.5], [14.0, 8.5, 15.5]),
        ([0.5, 7.0, 2.0], [1.5, 8.5, 14.0]),
        ([14.5, 7.0, 2.0], [15.5, 8.5, 14.0]),
    ] {
        s = s.framed_box(frame, lo, hi, wood);
    }
    s = s
        .framed_box(frame, [4.0, 6.0, 4.0], [12.0, 9.0, 12.0], copper)
        .framed_box(frame, [6.0, 2.0, 6.0], [10.0, 6.0, 10.0], copper);
    s.collision([0.0; 3], [16.0, 9.0, 16.0]).selection([0.0; 3], [16.0, 9.0, 16.0])
}

/// Using the supplier opens the bench under it.
fn open_below(u: &mut Use) -> bool {
    let w = u.world();
    let p = u.pos();
    let below = w.get([p[0], p[1] - 1, p[2]]);
    if CRAFTING_TABLE.is(below) {
        w.open_menu(u.player(), &CRAFTING_MENU, 0);
        true
    } else if BENCH.is(below) {
        w.open_menu(u.player(), &BENCH_MENU, 0);
        true
    } else {
        false
    }
}

fn is_bench(state: u32) -> bool {
    CRAFTING_TABLE.is(state) || BENCH.is(state)
}

/// The supplier serving the bench `player` works at: the one they look at, or one on top of the
/// bench they look at (either half of an assembly bench).
fn supplier_for(w: &World, player: u64) -> Option<[i32; 3]> {
    let hit = w.look_at(player, 6.0, false)?;
    if SUPPLIER.is(hit.state) {
        return Some(hit.pos);
    }
    if !is_bench(hit.state) {
        return None;
    }
    let p = hit.pos;
    [[0, 1, 0], [1, 1, 0], [-1, 1, 0], [0, 1, 1], [0, 1, -1]].into_iter().map(|o| [p[0] + o[0], p[1] + o[1], p[2] + o[2]]).find(|&q| {
        SUPPLIER.is(w.get(q)) && is_bench(w.get([q[0], q[1] - 1, q[2]]))
    })
}

fn remember(m: &MenuCtx) {
    let grid = m.group("grid");
    let cells: Vec<ItemStack> = (0..grid.len()).map(|i| grid.get(i)).collect();
    PATTERN.lock().unwrap().get_or_insert_with(HashMap::new).insert(m.player(), cells);
}

/// Inventories of the chests and barrels near `at`.
fn stores(w: &World, at: [i32; 3]) -> Vec<u64> {
    let mut out = Vec::new();
    for dx in -REACH..=REACH {
        for dy in -REACH..=REACH {
            for dz in -REACH..=REACH {
                let p = [at[0] + dx, at[1] + dy, at[2] + dz];
                let Some(state) = w.get_loaded(p) else { continue };
                let name = block_name(state);
                if !(name.contains("chest") || name.contains("barrel")) {
                    continue;
                }
                let id = w.block_entity(p);
                if id != 0 {
                    out.push(id);
                }
            }
        }
    }
    out
}

/// One of `want` out of the first store that has it.
fn take_one(w: &World, stores: &[u64], want: ItemStack) -> Option<ItemStack> {
    for &id in stores {
        let inv = w.inventory(id);
        for slot in 0..inv.size() {
            let s = inv.get(slot);
            if !s.is_empty() && s.item == want.item && s.data == want.data {
                inv.set(slot, s.shrink(1));
                return Some(ItemStack { count: 1, ..s });
            }
        }
    }
    None
}

/// After a craft: every grid slot it emptied gets its item back from the chests.
fn refill(m: &MenuCtx) {
    let w = m.world();
    let Some(pattern) = PATTERN.lock().unwrap().as_ref().and_then(|p| p.get(&m.player()).cloned()) else { return };
    let grid = m.group("grid");
    let empty: Vec<u32> = (0..grid.len()).filter(|&i| grid.get(i).is_empty() && pattern.get(i as usize).is_some_and(|s| !s.is_empty())).collect();
    if empty.is_empty() {
        return;
    }
    let Some(at) = supplier_for(&w, m.player()) else { return };
    let stores = stores(&w, at);
    for i in empty {
        if let Some(one) = take_one(&w, &stores, pattern[i as usize]) {
            grid.set(i, one);
        }
    }
}
