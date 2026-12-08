//! Metals: copper, silver and tin (new ores), three alloys made in the foundry (electrum from gold
//! and silver, rose gold from copper and gold, bronze from copper and tin), and the table every
//! liquid-metal part goes by.
//!
//! Molten metal is counted in millibuckets: an ingot is 100 mB, a block 900. What melts into what
//! is found by name (ingot, block, raw ore, plate, rod, gear of each metal), so another mod's
//! copper ingot melts too as long as it is tagged `ingots/copper`.
//!
//! `MOLTEN` is the glowing pool a foundry shows inside itself: one block per metal and height,
//! never placed by hand.

use std::sync::OnceLock;

use weft_sdk::*;

use crate::TAB;

pub static COPPER_ORE: Block = Block::named("copper_ore");
pub static SILVER_ORE: Block = Block::named("silver_ore");
pub static TIN_ORE: Block = Block::named("tin_ore");
pub static MOLTEN: Block = Block::named("molten_metal");

/// Millibuckets in an ingot and in a block.
pub const INGOT_MB: u32 = 100;
pub const BLOCK_MB: u32 = 900;

/// A metal that can be molten: its name, the ingot and block it casts into, and the color of its
/// glow (for channels and the casting table's light).
pub struct Metal {
    pub name: &'static str,
    pub ingot: &'static str,
    pub block: &'static str,
    pub raw: &'static str,
    pub light: [u8; 3],
    /// Heat it needs to melt, in degrees: coal reaches the soft metals, coke iron, only the
    /// electric foundry steel.
    pub melt: u32,
}

pub const METALS: [Metal; 9] = [
    Metal { name: "iron", ingot: "base:iron_ingot", block: "base:iron_block", raw: "base:raw_iron", light: [15, 7, 2], melt: 1500 },
    Metal { name: "gold", ingot: "base:gold_ingot", block: "base:gold_block", raw: "base:raw_gold", light: [15, 11, 3], melt: 1060 },
    Metal { name: "copper", ingot: "ironworks:copper_ingot", block: "ironworks:copper_block", raw: "ironworks:raw_copper", light: [15, 6, 3], melt: 1080 },
    Metal { name: "silver", ingot: "ironworks:silver_ingot", block: "ironworks:silver_block", raw: "ironworks:raw_silver", light: [12, 13, 15], melt: 960 },
    Metal { name: "steel", ingot: "ironworks:steel_ingot", block: "ironworks:steel_block", raw: "", light: [15, 9, 4], melt: 1700 },
    Metal { name: "electrum", ingot: "ironworks:electrum_ingot", block: "ironworks:electrum_block", raw: "", light: [15, 13, 6], melt: 1000 },
    Metal { name: "rose_gold", ingot: "ironworks:rose_gold_ingot", block: "ironworks:rose_gold_block", raw: "", light: [15, 8, 7], melt: 1050 },
    Metal { name: "tin", ingot: "ironworks:tin_ingot", block: "ironworks:tin_block", raw: "ironworks:raw_tin", light: [13, 13, 14], melt: 450 },
    Metal { name: "bronze", ingot: "ironworks:bronze_ingot", block: "ironworks:bronze_block", raw: "", light: [15, 9, 4], melt: 950 },
];

/// An alloy the foundry mixes by itself while hot: `parts` of `one` with `other_parts` of `other`
/// make that many parts of `into`.
pub struct Alloy {
    pub one: usize,
    pub parts: u32,
    pub other: usize,
    pub other_parts: u32,
    pub into: usize,
}

/// Electrum and rose gold half and half; bronze as real tin bronze is, about 88 % copper to 12 %
/// tin: seven parts copper to one of tin.
pub const ALLOYS: [Alloy; 3] = [
    Alloy { one: 1, parts: 1, other: 3, other_parts: 1, into: 5 },
    Alloy { one: 2, parts: 1, other: 1, other_parts: 1, into: 6 },
    Alloy { one: 2, parts: 7, other: 7, other_parts: 1, into: 8 },
];

/// Shapes a metal is cast or pressed into, with what each holds: (shape, mB).
pub const SHAPES: [(&str, u32); 5] = [("ingot", INGOT_MB), ("plate", INGOT_MB), ("rod", INGOT_MB / 2), ("gear", 2 * INGOT_MB), ("block", BLOCK_MB)];

/// The item of `metal` in `shape`, if there is one (iron plates, steel gears, copper blocks ...).
pub fn product(metal: usize, shape: &str) -> Option<u32> {
    let m = METALS.get(metal)?;
    match shape {
        "ingot" => Item::lookup(m.ingot),
        "block" => Item::lookup(m.block),
        _ => Item::lookup(&format!("ironworks:{}_{shape}", m.name)),
    }
}

/// What an item melts into: (metal, mB).
pub fn melts(item: u32) -> Option<(usize, u32)> {
    static TABLE: OnceLock<Vec<(u32, usize, u32)>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = Vec::new();
        for (i, m) in METALS.iter().enumerate() {
            for (shape, mb) in SHAPES {
                if let Some(id) = product(i, shape) {
                    t.push((id, i, mb));
                }
            }
            if let Some(id) = (!m.raw.is_empty()).then(|| Item::lookup(m.raw)).flatten() {
                t.push((id, i, INGOT_MB));
            }
        }
        t
    });
    table.iter().find(|e| e.0 == item).map(|e| (e.1, e.2))
}

pub fn register(r: &mut Registry) {
    // Ores: copper all through the stone, tin in the upper stone, silver only deep down.
    for (ore, metal, tier) in [(&COPPER_ORE, "copper", tool_tier::STONE), (&SILVER_ORE, "silver", tool_tier::IRON), (&TIN_ORE, "tin", tool_tier::STONE)] {
        r.block(ore)
            .texture(&format!("{metal}_ore"))
            .sound_group("base:block.stone")
            .hardness(3.0)
            .mineable("pickaxe")
            .needs_tool(tier)
            .drops(&format!("raw_{metal}"), 1)
            .tag("ores")
            .tag(&format!("ores/{metal}"))
            .tab(&TAB);
    }
    r.ore(&COPPER_ORE).y(i32::MIN, 96).veins(10).size(9).replace("#stone_ore_replaceables");
    r.ore(&SILVER_ORE).y(i32::MIN, 24).veins(2).size(6).replace("#stone_ore_replaceables");
    r.ore(&TIN_ORE).y(0, 80).veins(8).size(8).replace("#stone_ore_replaceables");

    for metal in ["copper", "silver", "tin"] {
        let raw: &'static str = Box::leak(format!("raw_{metal}").into_boxed_str());
        r.item(Item::generated(raw.into())).texture(raw).tag(&format!("raw_ores/{metal}")).tab(&TAB);
    }
    // Ingots and blocks of the new metals; base packs and unpacks them by their tags.
    for metal in ["copper", "silver", "electrum", "rose_gold", "tin", "bronze"] {
        let ingot: &'static str = Box::leak(format!("{metal}_ingot").into_boxed_str());
        r.item(Item::generated(ingot.into())).texture(ingot).tag(&format!("ingots/{metal}")).tab(&TAB);
        let block: &'static str = Box::leak(format!("{metal}_block").into_boxed_str());
        let handle: &'static Block = Box::leak(Box::new(Block::named(block)));
        r.block(handle)
            .texture(block)
            .sound_group("base:block.stone")
            .hardness(5.0)
            .mineable("pickaxe")
            .needs_tool(tool_tier::STONE)
            .tag(&format!("ore_blocks/{metal}"))
            .tag(&format!("storage_blocks/{metal}"))
            .tab(&TAB);
    }

    // The pool inside a foundry: a slab of glowing metal `level` sixteenths high.
    r.block(&MOLTEN)
        .prop("metal", 0..=(METALS.len() as u32 - 1))
        .prop("level", 1..=16)
        .states(|p, s| {
            let m = &METALS[p.int("metal") as usize];
            let h = p.int("level") as f32;
            let tex = format!("molten_{}", m.name);
            let f = (tex.as_str(), [0.0, 0.0, 16.0, 16.0]);
            s.model_box_faces([0.0; 3], [16.0, h, 16.0], [f; 6])
                .collision([0.0; 3], [0.0; 3])
                .selection([0.0; 3], [0.0; 3])
                .light_rgb(m.light[0], m.light[1], m.light[2])
        })
        .not_solid()
        .replaceable()
        .unbreakable()
        .drops_nothing();
}

/// The pool block of `metal` at `level` sixteenths.
pub fn molten(metal: usize, level: u32) -> u32 {
    MOLTEN.with(&[("metal", &metal.to_string()), ("level", &level.clamp(1, 16).to_string())])
}
