//! The assembly bench: a two-block wooden workbench with a 5 x 5 crafting grid, for the parts too
//! big for a crafting table. Only the assembly recipes work on it (`ASSEMBLY`); the arc furnace's
//! core is the first of them.
//!
//! Placed, it takes the cell to the right of the one aimed at (as seen by the player placing it);
//! breaking either half takes both and gives one bench back.

use weft_sdk::*;

use crate::TAB;

pub static BENCH: Block = Block::named("assembly_bench");
pub static BENCH_MENU: Menu = Menu::named("assembly_bench");
pub static ASSEMBLY: RecipeKind = RecipeKind::named("assembly");

const GRID: u32 = 5;

/// The second half of a bench whose main half is at `pos` facing `front`: to the right of the
/// player who placed it (the bench faces them).
fn side_of(pos: [i32; 3], front: Dir) -> [i32; 3] {
    let o = front.offset();
    [pos[0] + o[2], pos[1], pos[2] - o[0]]
}

fn main_of(side: [i32; 3], front: Dir) -> [i32; 3] {
    let o = front.offset();
    [side[0] - o[2], side[1], side[2] + o[0]]
}

/// The bench's boxes, in pixels of the whole bench written facing north: the main half is
/// x 0..16, the side half x -16..0.
type Part = ([f32; 3], [f32; 3], &'static str);

fn bench_boxes() -> Vec<Part> {
    let wood = "assembly_bench_wood";
    let mut b: Vec<Part> = vec![
        // The top, a little proud of the legs.
        ([-15.5, 12.0, 0.5], [15.5, 14.0, 15.5], "assembly_bench_top"),
        // The apron under it, front and back.
        ([-14.0, 10.0, 2.0], [14.0, 12.0, 3.0], wood),
        ([-14.0, 10.0, 13.0], [14.0, 12.0, 14.0], wood),
        // The shelf low down.
        ([-13.0, 3.0, 3.0], [13.0, 4.0, 13.0], "assembly_bench_top"),
        // The blueprint lying on the main half.
        ([1.5, 14.0, 2.5], [14.0, 14.25, 12.5], "assembly_bench_blueprint"),
        // On the side half: a saw, its blade and handle,
        ([-14.0, 14.0, 2.5], [-5.0, 14.4, 5.5], "assembly_bench_steel"),
        ([-5.0, 14.0, 2.5], [-2.0, 15.0, 5.5], wood),
        // a hammer, its handle and head,
        ([-12.5, 14.0, 9.5], [-3.0, 15.0, 10.5], wood),
        ([-5.5, 14.0, 7.5], [-2.5, 16.0, 12.5], "assembly_bench_steel"),
        // and a small vise at the end.
        ([-15.0, 14.0, 12.0], [-12.0, 16.0, 15.0], "assembly_bench_steel"),
    ];
    for (x, z) in [(-14.0, 1.0), (12.0, 1.0), (-14.0, 13.0), (12.0, 13.0)] {
        b.push(([x, 0.0, z], [x + 2.0, 12.0, z + 2.0], wood));
    }
    b
}

/// The part of `b` inside the cell whose x starts at `x0` (0 main, -16 side), in that cell's own
/// pixels; `None` if it lies outside.
fn clip(b: &Part, x0: f32) -> Option<Part> {
    let (lo, hi) = (b.0[0].max(x0), b.1[0].min(x0 + 16.0));
    (hi > lo).then(|| ([lo - x0, b.0[1], b.0[2]], [hi - x0, b.1[1], b.1[2]], b.2))
}

pub fn register(r: &mut Registry) {
    let boxes = bench_boxes();
    r.block(&BENCH)
        .facing(Facings::HORIZONTAL, Toward::Player)
        .prop("half", ["main", "side"])
        .states(move |p, mut s| {
            let frame = p.frame();
            let x0 = if p.is("half", "main") { 0.0 } else { -16.0 };
            for (lo, hi, tex) in boxes.iter().filter_map(|b| clip(b, x0)) {
                let f = (tex, [-1.0, 0.0, 0.0, 0.0]);
                s = s.framed_box(frame, lo, hi, [f; 6]);
            }
            s.framed_collision(frame, [0.0, 0.0, 0.5], [16.0, 14.0, 15.5])
                .framed_selection(frame, [0.0, 0.0, 0.5], [16.0, 16.0, 15.5])
        })
        .sound_group("base:block.wood")
        .hardness(2.5)
        .mineable("axe")
        .drops_nothing()
        .opens(&BENCH_MENU)
        .on_placed(|w, c| place_side(w, c.pos))
        .on_broken(|w, c| broken(w, c))
        .tab(&TAB);

    r.recipe_kind(&ASSEMBLY).inputs(GRID, GRID).outputs(1, 1);

    r.menu(&BENCH_MENU)
        .group("grid", Slots::grid(GRID, GRID))
        .group("result", Slots::single().output().large())
        .player_inventory()
        .recipes(&ASSEMBLY)
        .on_change(craft_result)
        .on_take(consume_grid)
        .screen(|ui| {
            ui.panel("panel", S::col().pad(7.0).gap(4.0).stretch(), |ui| {
                ui.title();
                ui.row(S::row().gap(8.0), |ui| {
                    ui.spacer();
                    ui.group("grid");
                    ui.recipe_arrow();
                    ui.group("result");
                    ui.spacer();
                });
                ui.player_inventory(true);
            });
        });
}

/// The main half was set down: the side half goes next to it, or (no room) the bench comes back.
fn place_side(w: &World, pos: [i32; 3]) {
    if w.prop(pos, "half") != Some("main") {
        return;
    }
    let Some(front) = w.prop(pos, "facing").and_then(Dir::from_name) else { return };
    let side = side_of(pos, front);
    let there = w.get(side);
    if there == 0 || state_flags(there) & abi::block_flags::REPLACEABLE != 0 {
        w.set(side, BENCH.with(&[("facing", front.name()), ("half", "side")]));
    } else {
        w.set(pos, 0);
        give_back(w, pos);
    }
}

fn broken(w: &World, c: &BlockChange) {
    let half = state_prop(c.state, "half");
    let Some(front) = state_prop(c.state, "facing").and_then(Dir::from_name) else { return };
    let (main, other) = if half == Some("side") {
        (main_of(c.pos, front), main_of(c.pos, front))
    } else {
        (c.pos, side_of(c.pos, front))
    };
    if BENCH.is(w.get(other)) {
        w.set(other, 0);
    }
    if c.player == 0 || !w.creative(c.player) {
        give_back(w, main);
    }
}

fn give_back(w: &World, pos: [i32; 3]) {
    if let Some(item) = Item::lookup("ironworks:assembly_bench") {
        w.spawn_item([pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5], ItemStack::new(item, 1));
    }
}

/// The `result` slot shows what the `grid` makes.
fn craft_result(m: &MenuCtx) {
    let grid = m.group("grid");
    let cells: Vec<ItemStack> = (0..grid.len()).map(|i| grid.get(i)).collect();
    m.group("result").set(0, recipe_match(&ASSEMBLY, &cells, grid.cols(), grid.rows()));
}

/// Takes one of each ingredient; the last of a stack leaves its `remainder` (a bucket).
fn consume_grid(m: &MenuCtx) {
    let grid = m.group("grid");
    for i in 0..grid.len() {
        let s = grid.get(i);
        if !s.is_empty() {
            grid.set(i, use_one(s));
        }
    }
}
