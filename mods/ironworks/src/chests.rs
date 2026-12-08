//! Metal-bound chests: bigger than a wooden chest, each made from the one before it.
//!
//! - **Copper chest**: 36 slots (a wooden chest ringed with copper ingots).
//! - **Bronze chest**: 45 slots (a copper chest ringed with bronze).
//! - **Iron chest**: 54 slots (a bronze chest ringed with iron).
//! - **Steel chest**: 72 slots (an iron chest ringed with steel).

use weft_sdk::*;

use crate::TAB;

pub static COPPER_CHEST: Block = Block::named("copper_chest");
pub static BRONZE_CHEST: Block = Block::named("bronze_chest");
pub static IRON_CHEST: Block = Block::named("iron_chest");
pub static STEEL_CHEST: Block = Block::named("steel_chest");
static COPPER_MENU: Menu = Menu::named("copper_chest");
static BRONZE_MENU: Menu = Menu::named("bronze_chest");
static IRON_MENU: Menu = Menu::named("iron_chest");
static STEEL_MENU: Menu = Menu::named("steel_chest");

pub fn register(r: &mut Registry) {
    for (block, menu, metal, cols, rows, hardness) in [
        (&COPPER_CHEST, &COPPER_MENU, "copper", 9, 4, 3.0),
        (&BRONZE_CHEST, &BRONZE_MENU, "bronze", 9, 5, 3.5),
        (&IRON_CHEST, &IRON_MENU, "iron", 9, 6, 4.0),
        (&STEEL_CHEST, &STEEL_MENU, "steel", 12, 6, 5.0),
    ] {
        let (side, top, front) = (format!("{metal}_chest_side"), format!("{metal}_chest_top"), format!("{metal}_chest_front"));
        r.machine(block, menu)
            .block(move |b| {
                b.sound_group("base:block.stone")
                    .facing(Facings::HORIZONTAL, Toward::Player)
                    .states(move |p, s| {
                        let mut f = [side.as_str(); 6];
                        f[2] = top.as_str();
                        f[3] = top.as_str();
                        f[p.facing().face() as usize] = front.as_str();
                        s.faces(f).model_box([1.0, 0.0, 1.0], [15.0, 14.0, 15.0])
                    })
                    .hardness(hardness)
                    .mineable("pickaxe")
                    .tab(&TAB)
            })
            .group("chest", Slots::grid(cols, rows))
            .screen(|ui| {
                ui.panel("panel", S::col().pad(7.0).gap(4.0), |ui| {
                    ui.title();
                    ui.group("chest");
                    ui.player_inventory(true);
                });
            });
    }
}
