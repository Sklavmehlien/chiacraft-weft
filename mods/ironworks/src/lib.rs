//! Ironworks: heavy industry for Weft.
//!
//! - Materials: coke, steel, slag, and the bricks the furnaces are built from.
//! - The forge hammer, which turns a correctly built pile of bricks into a working multiblock.
//! - The coke oven (coal into coke and creosote) and the blast furnace (iron and coke into steel),
//!   both 3 x 3 x 3 structures with a controller in the middle of one side (`multiblock.rs`).
//! - Thin cables that join the engine's energy network and reach out to the machines beside them
//!   without changing them (`cable.rs`).

mod arc;
mod bessemer;
mod blasting;
mod blueprint;
mod boat;
mod cable;
mod casting;
mod channel;
mod construct;
mod conveyor;
mod fist;
mod fluids;
mod foundry;
mod hammer;
mod metals;
mod oil;
mod plant;
mod press;
mod steam;
mod water;
mod workbench;
mod multiblock;
mod overlay;
mod track;
mod supplier;
mod chests;
mod parachute;

use weft_sdk::*;

declare_mod!(deps: ["base"], init: init);

pub static TAB: CreativeTab = CreativeTab::named("ironworks");

pub static HAMMER: Item = Item::named("forge_hammer");
pub static COKE: Item = Item::named("coke");
pub static STEEL_INGOT: Item = Item::named("steel_ingot");
pub static SLAG: Item = Item::named("slag");

pub static COKE_BLOCK: Block = Block::named("coke_block");
pub static STEEL_BLOCK: Block = Block::named("steel_block");

use base_api::{CRAFTING, FUEL};

/// Ticks one item of it burns in a blast furnace.
pub static BLAST_FUEL: Component<u32> = Component::named("ironworks:blast_fuel_ticks");

fn init(r: &mut Registry) {
    r.creative_tab(&TAB, &HAMMER);
    materials(r);
    multiblock::register(r);
    arc::register(r);
    plant::register(r);
    water::register(r);
    blueprint::register(r);
    cable::register(r);
    steam::register(r);
    fist::register(r);
    press::register(r);
    conveyor::register(r);
    boat::register(r);
    construct::register(r);
    hammer::register(r);
    workbench::register(r);
    metals::register(r);
    foundry::register(r);
    channel::register(r);
    casting::register(r);
    bessemer::register(r);
    blasting::register(r);
    fluids::register(r);
    oil::register(r);
    overlay::register(r);
    track::register(r);
    supplier::register(r);
    chests::register(r);
    parachute::register(r);
    recipes(r);
}

fn materials(r: &mut Registry) {
    r.item(&HAMMER)
        .max_stack(1)
        .durability(500)
        .attack_damage(3.0)
        .handheld()
        .use_ticks(blueprint::CHARGE_TICKS)
        .use_pose(abi::use_pose::STRIKE)
        .on_use(multiblock::hammer_use)
        .tab(&TAB);

    // Coke burns hotter and longer than coal, in any furnace of any mod.
    r.item(&COKE)
        .tag("coke")
        .tag("blast_fuel")
        .set(&FUEL, 3200)
        .set(&BLAST_FUEL, 1200)
        .tab(&TAB);
    r.item(&STEEL_INGOT).tag("ingots/steel").tab(&TAB);
    r.item(&SLAG).tag("slag").tab(&TAB);

    r.block(&COKE_BLOCK)
        .texture("coke_block")
        .hardness(3.0)
        .mineable("pickaxe")
        .tag("storage_blocks/coke")
        .tag("blast_fuel")
        .set(&FUEL, 32000)
        .set(&BLAST_FUEL, 12000)
        .tab(&TAB);
    r.block(&STEEL_BLOCK)
        .texture("steel_block")
        .hardness(5.0)
        .mineable("pickaxe")
        .needs_tool(0)
        .tag("storage_blocks/steel")
        .tab(&TAB);
}

fn recipes(r: &mut Registry) {
    r.shaped(&CRAFTING, "forge_hammer", 1, &[" ii", " si", "s  "], &[('i', "#ingots/iron"), ('s', "#stick")]);

    r.shaped(&CRAFTING, "coke_bricks", 3, &["cbc", "bsb", "cbc"], &[('c', "base:clay"), ('b', "base:bricks"), ('s', "base:sandstone")]);
    r.shaped(&CRAFTING, "blast_bricks", 3, &["bcb", "cic", "bcb"], &[('b', "base:bricks"), ('c', "#coke"), ('i', "#ingots/iron")]);
    r.shaped(&CRAFTING, "coke_oven", 1, &["bbb", "bfb", "bbb"], &[('b', "coke_bricks"), ('f', "base:furnace")]);
    r.shaped(&CRAFTING, "blast_furnace", 1, &["bbb", "bfb", "bbb"], &[('b', "blast_bricks"), ('f', "base:furnace")]);

    r.shaped(&CRAFTING, "arc_casing", 4, &["sis", "ibi", "sis"], &[('s', "#ingots/steel"), ('i', "#ingots/iron"), ('b', "blast_bricks")]);
    // The arc furnace's core is too big for a crafting table: it is put together on the bench.
    r.shaped(&CRAFTING, "assembly_bench", 1, &["iii", "ttt", "t t"], &[('i', "#ingots/iron"), ('t', "treated_planks")]);
    r.shaped(
        &workbench::ASSEMBLY,
        "arc_furnace",
        1,
        &["pcgcp", "cBRBc", "gRFRg", "cBRBc", "pcgcp"],
        &[
            ('p', "#plates/steel"),
            ('c', "cable"),
            ('g', "graphite"),
            ('B', "blast_bricks"),
            ('R', "base:redstone_block"),
            ('F', "blast_furnace"),
        ],
    );
    r.shaped(&CRAFTING, "graphite_electrode", 1, &[" s ", " g ", " g "], &[('s', "#ingots/steel"), ('g', "graphite")]);

    r.shaped(&CRAFTING, "plant_casing", 4, &["isi", "sbs", "isi"], &[('i', "#ingots/iron"), ('s', "#ingots/steel"), ('b', "base:bricks")]);
    r.shaped(&CRAFTING, "creosote_tank", 1, &["sgs", "g g", "sgs"], &[('s', "#ingots/steel"), ('g', "base:glass")]);
    r.shaped(&CRAFTING, "bessemer_converter", 1, &["i i", "ibi", "sss"], &[('i', "#ingots/iron"), ('b', "blast_bricks"), ('s', "#ingots/steel")]);
    r.shaped(&CRAFTING, "blasting_charge", 2, &[" s ", "cgc", "cgc"], &[('s', "#string"), ('c', "base:clay"), ('g', "base:gunpowder")]);
    r.shaped(&CRAFTING, "shot_wire", 16, &["cs"], &[('c', "#ingots/copper"), ('s', "#string")]);
    r.shaped(&CRAFTING, "blasting_plunger", 1, &[" i ", "prp", "ppp"], &[('i', "#ingots/iron"), ('p', "#planks/*"), ('r', "base:redstone")]);
    // Comforts
    r.shaped(&CRAFTING, "bench_supplier", 1, &["c c", "pCp", "ppp"], &[('c', "#ingots/copper"), ('p', "#planks/*"), ('C', "base:chest")]);
    r.shaped(&CRAFTING, "copper_chest", 1, &["ccc", "cCc", "ccc"], &[('c', "#ingots/copper"), ('C', "base:chest")]);
    r.shaped(&CRAFTING, "bronze_chest", 1, &["bbb", "bCb", "bbb"], &[('b', "#ingots/bronze"), ('C', "copper_chest")]);
    r.shaped(&CRAFTING, "iron_chest", 1, &["iii", "iCi", "iii"], &[('i', "#ingots/iron"), ('C', "bronze_chest")]);
    r.shaped(&CRAFTING, "steel_chest", 1, &["sss", "sCs", "sss"], &[('s', "#ingots/steel"), ('C', "iron_chest")]);
    r.shaped(&CRAFTING, "parachute", 1, &["www", "s s", " l "], &[('w', "base:wool"), ('s', "#string"), ('l', "base:leather")]);
    // Track
    r.shaped(&CRAFTING, "iron_track", 16, &["i i", "ipi", "i i"], &[('i', "#ingots/iron"), ('p', "#planks/*")]);
    r.shaped(&CRAFTING, "handcar", 1, &[" s ", "ppp", "i i"], &[('s', "#ingots/steel"), ('p', "#planks/*"), ('i', "#ingots/iron")]);
    // Oil
    r.shaped(&CRAFTING, "liquid_pipe", 8, &["iii", "   ", "iii"], &[('i', "#ingots/iron")]);
    r.shaped(&CRAFTING, "glass_tank", 1, &["igi", "g g", "igi"], &[('i', "#ingots/iron"), ('g', "base:glass")]);
    r.shaped(&CRAFTING, "rig_base", 3, &["sss", "ici", "iii"], &[('s', "#ingots/steel"), ('i', "#ingots/iron"), ('c', "liquid_pipe")]);
    r.shaped(&CRAFTING, "rig_frame", 2, &["s s", " s ", "s s"], &[('s', "#ingots/steel")]);
    r.shaped(&CRAFTING, "nodding_rig", 1, &["sps", "pPp", "scs"], &[('s', "#ingots/steel"), ('p', "liquid_pipe"), ('P', "base:piston"), ('c', "cable")]);
    r.shaped(&CRAFTING, "oil_still", 1, &["cpc", "gtg", "ckc"], &[('c', "#ingots/copper"), ('p', "liquid_pipe"), ('g', "base:glass"), ('t', "glass_tank"), ('k', "cable")]);
    r.shaped(&CRAFTING, "diesel_generator", 1, &["sps", "PFP", "scs"], &[('s', "#ingots/steel"), ('p', "liquid_pipe"), ('P', "base:piston"), ('F', "base:furnace"), ('c', "cable")]);
    r.shapeless(&CRAFTING, "asphalt", 8, &["bitumen", "base:gravel", "base:gravel", "base:gravel", "base:gravel", "base:sand", "base:sand", "base:sand", "base:sand"], 0);
    r.shaped(&CRAFTING, "creosote_power_plant", 1, &["sps", "pFp", "scs"], &[('s', "#ingots/steel"), ('p', "base:piston"), ('F', "base:furnace"), ('c', "cable")]);

    r.shaped(&CRAFTING, "axle", 4, &[" i ", " s ", " i "], &[('i', "#ingots/iron"), ('s', "#stick")]);
    r.shaped(&CRAFTING, "water_wheel", 1, &["ppp", "pap", "ppp"], &[('p', "#planks/*"), ('a', "axle")]);
    r.shaped(&CRAFTING, "water_turbine", 1, &["iii", "aRa", "ici"], &[('i', "#ingots/iron"), ('a', "axle"), ('R', "base:redstone_block"), ('c', "cable")]);
    r.shaped(&CRAFTING, "wheel_generator", 1, &["iai", "cRc", "iii"], &[('i', "#ingots/iron"), ('a', "axle"), ('R', "base:redstone_block"), ('c', "cable")]);
    r.shaped(&CRAFTING, "steel_wheel_generator", 1, &["sas", "cGc", "sss"], &[('s', "#ingots/steel"), ('a', "axle"), ('G', "wheel_generator"), ('c', "cable")]);

    // Wire tiers: copper (the first, `cable`), gold, silver; each carries four times the last.
    r.shaped(&CRAFTING, "cable", 12, &["ccc", "rrr", "ccc"], &[('c', "#ingots/copper"), ('r', "base:redstone")]);
    r.shaped(&CRAFTING, "gold_wire", 12, &["ggg", "rcr", "ggg"], &[('g', "#ingots/gold"), ('r', "base:redstone"), ('c', "cable")]);
    r.shaped(&CRAFTING, "silver_wire", 12, &["sss", "eRe", "sss"], &[('s', "#ingots/silver"), ('e', "#ingots/electrum"), ('R', "base:redstone_block")]);

    // The foundry and what goes with it.
    r.shaped(&CRAFTING, "foundry_bricks", 4, &["bib", "iBi", "bib"], &[('b', "base:bricks"), ('i', "#ingots/iron"), ('B', "blast_bricks")]);
    r.shapeless(&CRAFTING, "foundry_window", 1, &["foundry_bricks", "#glass"], 0);
    r.shaped(&CRAFTING, "foundry", 1, &["fff", "fFf", "fff"], &[('f', "foundry_bricks"), ('F', "base:furnace")]);
    r.shaped(&CRAFTING, "heating_coil", 2, &["iri", "rgr", "iri"], &[('i', "#ingots/iron"), ('r', "#ingots/rose_gold"), ('g', "gold_wire")]);
    r.shaped(&CRAFTING, "electric_foundry", 1, &["rgr", "gFg", "rgr"], &[('r', "#ingots/rose_gold"), ('g', "gold_wire"), ('F', "foundry")]);
    r.shaped(&CRAFTING, "metal_channel", 6, &["b b", "bbb"], &[('b', "foundry_bricks")]);
    r.shaped(&CRAFTING, "metal_drain", 1, &["fif", "i i", "fcf"], &[('f', "foundry_bricks"), ('i', "#ingots/iron"), ('c', "metal_channel")]);
    r.shaped(&CRAFTING, "pouring_spout", 1, &["f f", " f "], &[('f', "foundry_bricks")]);
    r.shaped(&CRAFTING, "casting_table", 1, &["fff", "f f", "f f"], &[('f', "foundry_bricks")]);
    // A stencil: a steel plate with the shape pressed into it.
    for (shape, imprint) in [("ingot", "#ingots/iron"), ("plate", "#plates/iron"), ("rod", "#rods/iron"), ("gear", "#gears/iron"), ("block", "base:iron_block")] {
        r.shapeless(&CRAFTING, &format!("{shape}_stencil"), 1, &["#plates/steel", "#plates/steel", imprint], 0);
        // Eight sand ones from the same imprint, each good for one cast.
        r.shaped(&CRAFTING, &format!("sand_{shape}_stencil"), 8, &["sss", "sis", "sss"], &[('s', "base:sand"), ('i', imprint)]);
    }
    r.shaped(&CRAFTING, "steam_pipe", 8, &["iii", "b b", "iii"], &[('i', "#ingots/iron"), ('b', "base:bricks")]);

    r.shaped(&CRAFTING, "boiler", 1, &["iii", "iFi", "bbb"], &[('i', "#ingots/iron"), ('F', "base:furnace"), ('b', "base:bricks")]);
    r.shaped(&CRAFTING, "boiler_vessel", 4, &["ipi", "i i", "iii"], &[('i', "#ingots/iron"), ('p', "steam_pipe")]);
    r.shaped(&CRAFTING, "boiler_firebox", 4, &["bbb", "bcb", "bbb"], &[('b', "base:bricks"), ('c', "base:coal")]);
    r.shaped(&CRAFTING, "steam_engine", 1, &["iii", "pPp", "ici"], &[('i', "#ingots/iron"), ('p', "steam_pipe"), ('P', "base:piston"), ('c', "cable")]);
    r.shaped(&CRAFTING, "steam_fist", 1, &[" p ", "sPs", "svs"], &[('s', "#ingots/steel"), ('p', "steam_pipe"), ('P', "base:piston"), ('v', "boiler_vessel")]);

    r.shaped(&CRAFTING, "treated_planks", 8, &["ppp", "pcp", "ppp"], &[('p', "#planks/*"), ('c', "creosote_bucket")]);
    r.shaped(&CRAFTING, "plate_mold", 1, &["ss", "ss"], &[('s', "#ingots/steel")]);
    r.shaped(&CRAFTING, "rod_mold", 1, &[" s ", "s s", " s "], &[('s', "#ingots/steel")]);
    r.shaped(&CRAFTING, "gear_mold", 1, &["s s", " s ", "s s"], &[('s', "#ingots/steel")]);
    r.shaped(&CRAFTING, "steam_press", 1, &["ppp", "iPi", "iii"], &[('p', "steam_pipe"), ('P', "base:piston"), ('i', "#ingots/iron")]);
    r.shaped(&CRAFTING, "press_casing", 2, &["isi", "s s", "isi"], &[('i', "#ingots/iron"), ('s', "#ingots/steel")]);
    r.shaped(&CRAFTING, "press_head", 2, &["sss", "sPs"], &[('s', "#ingots/steel"), ('P', "base:piston")]);
    r.shaped(&CRAFTING, "conveyor_belt", 8, &["www", "iri"], &[('w', "base:wool"), ('i', "#ingots/iron"), ('r', "base:redstone")]);
    r.shaped(&CRAFTING, "extractor", 1, &["iii", "cPc", "iii"], &[('i', "#ingots/iron"), ('c', "conveyor_belt"), ('P', "base:piston")]);
    r.shaped(&CRAFTING, "steam_canister", 1, &[" p ", "i i", "iii"], &[('p', "steam_pipe"), ('i', "#ingots/iron")]);
    r.shaped(&CRAFTING, "boat_helm", 1, &[" s ", "sis", " s "], &[('s', "#stick"), ('i', "#ingots/iron")]);
    r.shaped(&CRAFTING, "treated_boat", 1, &["pHp", "ppp"], &[('p', "treated_planks"), ('H', "boat_helm")]);
    r.shaped(&CRAFTING, "boat_coal_engine", 1, &["iii", "iFi", "pPp"], &[('i', "#ingots/iron"), ('F', "base:furnace"), ('P', "base:piston"), ('p', "treated_planks")]);
    r.shaped(&CRAFTING, "boat_steam_engine", 1, &["ivi", "pPp", "iii"], &[('i', "#ingots/iron"), ('v', "boiler_vessel"), ('p', "steam_pipe"), ('P', "base:piston")]);

    r.shaped(&CRAFTING, "coke_block", 1, &["ccc", "ccc", "ccc"], &[('c', "coke")]);
    r.shapeless(&CRAFTING, "coke", 9, &["coke_block"], 0);
    r.shaped(&CRAFTING, "steel_block", 1, &["sss", "sss", "sss"], &[('s', "steel_ingot")]);
    r.shapeless(&CRAFTING, "steel_ingot", 9, &["steel_block"], 0);
}
