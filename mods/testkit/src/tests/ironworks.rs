//! The Ironworks mod in a real game: multiblocks formed with the forge hammer, their recipes, the
//! blueprint book, energy through cables, and water power. The player looks north in all of them;
//! structures face south, towards the player.

use std::time::Duration;

use weft_sdk::*;

use super::{add, at};
use crate::runner::{R, T};

value! {
    /// The boiler's state as Ironworks syncs it to the open menu.
    #[derive(Default)]
    struct BoilerView { formed: u32, layers: u32, fire: u32, fire_max: u32, water: u32, creosote: u32, steam: u32, boiling: u32 }
}
static BOILER: Component<BoilerView> = Component::named("ironworks:boiler");

/// Holds the forge hammer (hotbar slot 0) on `p` long enough to charge it.
async fn strike(t: &T, p: [i32; 3]) -> R {
    t.op("put me 0 ironworks:forge_hammer 1").await?;
    t.c().select(0);
    t.look_at(p);
    t.frames(3).await?;
    t.hold("core:use", 2.6);
    t.secs(3.0).await
}

/// Whether the controller at `ctrl` is formed, waiting out the construction (a few seconds,
/// longer for tall boilers).
async fn formed(t: &T, ctrl: [i32; 3], what: &str) -> Result<bool, String> {
    let mut b = String::new();
    for _ in 0..40 {
        b = t.block(ctrl).await?;
        if b.contains("formed=true") {
            break;
        }
        t.secs(0.25).await?;
    }
    Ok(t.check(b.contains("formed=true"), format!("{what} formed: {b}")))
}

fn item(name: &str) -> u32 {
    Item::lookup(name).unwrap_or(u32::MAX)
}

/// The assembly bench: placed by the player it takes two blocks; the arc furnace's core is put
/// together on its 5 x 5 grid through the menu; breaking one half takes both.
pub async fn ironworks_assembly(t: T) -> R {
    t.flat().await?;
    let f = t.feet();
    t.op("put me 0 ironworks:assembly_bench 1").await?;
    t.c().select(0);
    t.look_at(add(f, [0, -1, -3]));
    t.frames(3).await?;
    t.press("core:use");
    t.secs(0.5).await?;
    let found = t.op("find 8 ironworks:assembly_bench").await?;
    let v: Vec<i32> = found.split_whitespace().filter_map(|s| s.parse().ok()).collect();
    t.check(v.len() >= 3, format!("a bench placed: {found}"));
    let hit = [v[0], v[1], v[2]];
    let main = if t.block(hit).await?.contains("half=side") { add(hit, [-1, 0, 0]) } else { hit };
    let side = add(main, [1, 0, 0]);
    let (mb, sb) = (t.block(main).await?, t.block(side).await?);
    t.check(mb.contains("assembly_bench") && mb.contains("half=main"), format!("main half: {mb}"));
    t.check(sb.contains("assembly_bench") && sb.contains("half=side"), format!("side half, to the player's right: {sb}"));
    t.look_at(add(main, [0, -1, 1]));
    t.frames(5).await?;
    t.shot("bench").await?;

    // The ingredients in the hotbar (menu slots 53..61); the grid is 0..24, the result 25.
    let parts = [
        ("ironworks:steel_plate", 'p', 4),
        ("ironworks:cable", 'c', 8),
        ("ironworks:graphite", 'g', 4),
        ("ironworks:blast_bricks", 'B', 4),
        ("base:redstone_block", 'R', 4),
        ("ironworks:blast_furnace", 'F', 1),
    ];
    for (i, (name, _, n)) in parts.iter().enumerate() {
        t.op(&format!("put me {} {name} {n}", i + 1)).await?;
    }
    t.look_at(main);
    t.frames(2).await?;
    t.press("core:use");
    t.screen("core:menu").await?;
    let pattern = ["pcgcp", "cBRBc", "gRFRg", "cBRBc", "pcgcp"];
    for (i, (name, key, _)) in parts.iter().enumerate() {
        let hot = format!("slot:{}", 53 + i + 1);
        let id = item(name);
        t.click_ui(&hot, 0);
        t.until(&format!("{name} on the cursor"), Duration::from_secs(5), |t| t.c().cursor_stack().item == id).await?;
        for (row, line) in pattern.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                if ch == *key {
                    let cell = (row * 5 + col) as u32;
                    t.click_ui(&format!("slot:{cell}"), 1);
                    t.until(&format!("{name} in grid slot {cell}"), Duration::from_secs(5), |t| t.c().menu_slot(cell).item == id).await?;
                }
            }
        }
        t.until("an empty cursor", Duration::from_secs(5), |t| t.c().cursor_stack().is_empty()).await?;
    }
    let core = item("ironworks:arc_furnace");
    let made = t.until("the arc furnace in the result", Duration::from_secs(5), |t| t.c().menu_slot(25).item == core).await;
    t.check(made.is_ok(), "the 5x5 pattern makes the arc furnace core");
    t.shot("grid").await?;
    t.click_ui("slot:25", 0);
    let took = t.until("the core on the cursor", Duration::from_secs(5), |t| t.c().cursor_stack().item == core).await;
    t.check(took.is_ok(), "the core taken out of the result");
    t.check(t.c().menu_slot(12).is_empty(), "the grid used up");
    t.c().close_screen();
    t.no_screen().await?;

    // Breaking the side half takes the main half with it.
    t.op("mode creative").await?;
    t.look_at(side);
    t.frames(3).await?;
    t.press("core:attack");
    t.secs(0.5).await?;
    t.check_eq(t.block(main).await?, "core:air".into(), "main half gone with the side half");
    t.check_eq(t.block(side).await?, "core:air".into(), "side half broken");
    Ok(())
}

/// Striking an arc furnace builds it up: half way through some of its casing already shows the
/// formed shell while the controller is still off; at the end it is formed, and taking a block
/// away turns the shell back into plain casing.
pub async fn ironworks_construction(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    let a = add(f, [0, 1, -5]);
    t.fill(add(a, [-1, -1, -2]), add(a, [1, 1, 0]), "ironworks:arc_casing").await?;
    t.set(add(a, [0, 0, -1]), "air").await?;
    t.fill(add(a, [-1, 2, -1]), add(a, [1, 2, -1]), "ironworks:graphite_electrode").await?;
    t.set(a, "ironworks:arc_furnace[facing=south]").await?;
    t.op("put me 0 ironworks:forge_hammer 1").await?;
    t.c().select(0);
    t.look_at(add(a, [1, 0, 0]));
    t.frames(3).await?;
    t.hold("core:use", 2.6);
    // The hammer works for 2 s (blow after blow, glowing), then the blocks float up and land
    // again over about 8 s.
    t.secs(1.6).await?;
    t.shot("charging").await?;
    t.secs(1.3).await?;
    let corner = add(a, [-1, -1, 0]);
    let low = t.block(corner).await?;
    t.check(low == "core:air", format!("the casing lifted into the air: {low}"));
    t.check(!t.block(a).await?.contains("formed=true"), "not on until the build is done");
    t.look_at(add(a, [0, 1, 0]));
    t.shot("floating").await?;
    t.secs(2.2).await?;
    t.shot("falling").await?;
    t.secs(1.0).await?;
    let landed = t.block(corner).await?;
    t.check(landed.contains("piece=") && !landed.contains("piece=0"), format!("the bottom layer landed as the shell: {landed}"));
    t.shot("landing").await?;
    formed(&t, a, "arc furnace").await?;
    let top = t.block(add(a, [1, 1, 0])).await?;
    t.check(top.contains("grow=2") && !top.contains("piece=0"), format!("roof finished: {top}"));
    t.c().teleport([a[0] as f64 + 3.5, a[1] as f64 + 1.0, a[2] as f64 + 4.5]);
    t.frames(5).await?;
    t.look_at(add(a, [0, 0, -1]));
    t.frames(5).await?;
    t.shot("formed").await?;
    // An electrode pulled: it comes apart.
    t.set(add(a, [0, 2, -1]), "air").await?;
    t.secs(1.5).await?;
    let after = t.block(corner).await?;
    t.check(after.contains("piece=0") || !after.contains("piece="), format!("plain casing again: {after}"));
    t.check(!t.block(a).await?.contains("formed=true"), "unformed");
    Ok(())
}

/// A 3 x 3 x 3 cube of `brick` with `ctrl` in the middle of its south side.
async fn brick_cube(t: &T, ctrl: [i32; 3], brick: &str, controller: &str) -> R {
    t.fill(add(ctrl, [-1, -1, -2]), add(ctrl, [1, 1, 0]), brick).await?;
    t.set(ctrl, &format!("{controller}[facing=south]")).await
}

/// Built by hand, struck with the hammer, then two coal become two coke and a bucket of creosote.
pub async fn ironworks_coke_oven(t: T) -> R {
    t.flat().await?;
    let ctrl = add(t.feet(), [0, 1, -3]);
    brick_cube(&t, ctrl, "ironworks:coke_bricks", "ironworks:coke_oven").await?;
    t.check(!t.block(ctrl).await?.contains("formed=true"), "not formed before the hammer");
    strike(&t, add(ctrl, [1, 0, 0])).await?;
    formed(&t, ctrl, "coke oven").await?;
    t.shot("formed").await?;
    let o = at(ctrl);
    t.op(&format!("put {o} 0 base:coal 2")).await?;
    t.op(&format!("put {o} 2 base:bucket 1")).await?;
    t.cmd("/tick sprint 2000").await?;
    t.secs(2.0).await?;
    t.check_eq(t.wait_slot(&o, 1, 5.0).await?.0, "ironworks:coke".into(), "coal baked into coke");
    t.check_eq(t.slot(&o, 1).await?.1, 2, "one coke per coal");
    t.check_eq(t.wait_slot(&o, 3, 5.0).await?.0, "ironworks:creosote_bucket".into(), "a bucket of creosote");
    t.op(&format!("menu ironworks:coke_oven {o}")).await?;
    t.screen("core:menu").await?;
    t.frames(5).await?;
    t.shot("menu").await?;
    t.c().close_screen();
    t.no_screen().await
}

/// Iron and coke make steel and slag.
pub async fn ironworks_blast_furnace(t: T) -> R {
    t.flat().await?;
    let ctrl = add(t.feet(), [0, 1, -3]);
    brick_cube(&t, ctrl, "ironworks:blast_bricks", "ironworks:blast_furnace").await?;
    strike(&t, add(ctrl, [-1, 0, 0])).await?;
    formed(&t, ctrl, "blast furnace").await?;
    let o = at(ctrl);
    t.op(&format!("put {o} 0 base:iron_ingot 2")).await?;
    t.op(&format!("put {o} 1 ironworks:coke 4")).await?;
    t.cmd("/tick sprint 2700").await?;
    t.secs(2.0).await?;
    t.check_eq(t.wait_slot(&o, 2, 5.0).await?, ("ironworks:steel_ingot".into(), 2, 0), "two steel");
    t.check_eq(t.slot(&o, 3).await?.0, "ironworks:slag".into(), "and slag");
    t.secs(0.5).await?;
    t.shot("lit").await?;
    Ok(())
}

/// The blueprint book in survival: a phantom, the materials list, then the hammer builds it out
/// of the player's inventory, layer by layer, and forms it.
pub async fn ironworks_blueprint(t: T) -> R {
    t.flat().await?;
    let f = t.feet();
    t.op("put me 0 ironworks:forge_hammer 1").await?;
    t.op("give ironworks:coke_bricks 26").await?;
    t.op("give ironworks:coke_oven 1").await?;
    t.c().select(0);
    let ground = add(f, [0, -1, -4]);
    t.look_at(ground);
    t.frames(3).await?;
    t.press("ironworks:blueprints");
    t.screen("ironworks:blueprints").await?;
    t.frames(5).await?;
    t.shot("book").await?;
    t.click_ui("text:Coke Oven", 0);
    t.no_screen().await?;
    t.frames(10).await?;
    t.shot("phantom_follows").await?;
    t.press("ironworks:blueprints");
    t.secs(0.5).await?;
    t.shot("phantom_set").await?;
    t.hold("core:use", 1.2);
    t.secs(0.6).await?;
    t.shot("charging").await?;
    t.secs(1.0).await?;
    t.hold("core:use", 2.6);
    t.secs(4.0).await?;
    t.shot("built").await?;
    let found = t.op("find 10 ironworks:coke_oven").await?;
    t.check(!found.is_empty(), format!("a coke oven was built: '{found}'"));
    let p: Vec<i32> = found
        .split_whitespace()
        .take(3)
        .filter_map(|v| v.trim_matches(|c: char| !c.is_ascii_digit() && c != '-').parse().ok())
        .collect();
    if p.len() == 3 {
        formed(&t, [p[0], p[1], p[2]], "built coke oven").await?;
    }
    let inv = t.op("inv me").await?;
    t.check(!inv.contains("coke_bricks"), format!("the bricks came out of the inventory: {inv}"));
    Ok(())
}

/// A creosote power plant feeds an arc furnace through cables; the furnace makes steel.
pub async fn ironworks_power(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    // The plant, west: 3 x 3 casing, then casing and tanks, then a chimney.
    let p = add(f, [-4, 0, -3]);
    t.fill(add(p, [-1, 0, -2]), add(p, [1, 1, 0]), "ironworks:plant_casing").await?;
    t.fill(add(p, [-1, 1, -2]), add(p, [1, 1, -2]), "ironworks:creosote_tank").await?;
    t.fill(add(p, [0, 2, -2]), add(p, [0, 3, -2]), "bricks").await?;
    t.set(p, "ironworks:creosote_power_plant[facing=south]").await?;
    // The arc furnace, east: casing around a hollow middle, three electrodes on the roof.
    let a = add(f, [4, 1, -3]);
    t.fill(add(a, [-1, -1, -2]), add(a, [1, 1, 0]), "ironworks:arc_casing").await?;
    t.set(add(a, [0, 0, -1]), "air").await?;
    t.fill(add(a, [-1, 2, -1]), add(a, [1, 2, -1]), "ironworks:graphite_electrode").await?;
    t.set(a, "ironworks:arc_furnace[facing=south]").await?;
    // Cables in front of both.
    t.fill(add(p, [0, 0, 1]), add(f, [4, 0, -2]), "ironworks:cable").await?;
    t.set(add(a, [0, 0, 1]), "ironworks:cable").await?;
    strike(&t, add(p, [1, 0, 0])).await?;
    strike(&t, add(a, [-1, 1, 0])).await?;
    formed(&t, p, "power plant").await?;
    formed(&t, a, "arc furnace").await?;
    let (po, ao) = (at(p), at(a));
    t.op(&format!("put {po} 0 ironworks:creosote_bucket 1")).await?;
    t.op(&format!("put {ao} 0 base:iron_ingot 2")).await?;
    t.op(&format!("put {ao} 1 ironworks:coke 1")).await?;
    t.c().select(1);
    t.look_at(add(f, [0, 0, -3]));
    t.secs(2.0).await?;
    t.shot("running").await?;
    t.op(&format!("menu ironworks:creosote_power_plant {po}")).await?;
    t.screen("core:menu").await?;
    t.frames(5).await?;
    t.shot("plant_menu").await?;
    t.c().close_screen();
    t.no_screen().await?;
    t.check_eq(t.slot(&po, 1).await?.0, "base:bucket".into(), "the empty bucket comes back");
    t.cmd("/tick sprint 600").await?;
    t.secs(2.0).await?;
    t.op(&format!("menu ironworks:arc_furnace {ao}")).await?;
    t.screen("core:menu").await?;
    t.frames(5).await?;
    t.shot("arc_menu").await?;
    let e = t.c().view().menu_component(&ENERGY);
    t.note(format!("arc furnace energy: {:?}", e.map(|e| (e.stored, e.capacity))));
    t.c().close_screen();
    t.no_screen().await?;
    t.check_eq(t.wait_slot(&ao, 4, 5.0).await?.0, "ironworks:steel_ingot".into(), "the arc furnace made steel");
    Ok(())
}

/// A turbine under a waterfall and a wheel on a wheel generator's axle both make power.
pub async fn ironworks_water(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    let turbine = add(f, [4, 0, -2]);
    t.set(turbine, "ironworks:water_turbine").await?;
    t.set(add(turbine, [0, 6, 0]), "water").await?;
    // The player places the wheel on the ground ahead; the axle and generator go north of it.
    t.op("put me 0 ironworks:water_wheel 1").await?;
    t.c().select(0);
    t.look_at(add(f, [0, -1, -3]));
    t.frames(3).await?;
    t.press("core:use");
    t.secs(0.5).await?;
    let found = t.op("find 8 ironworks:water_wheel").await?;
    let v: Vec<i32> = found.split_whitespace().filter_map(|s| s.parse().ok()).collect();
    let w = [v[0], v[1], v[2]];
    let g = add(w, [0, 0, -2]);
    t.set(g, "ironworks:wheel_generator[facing=north]").await?;
    t.set(add(w, [0, 0, -1]), "ironworks:axle[axis=z]").await?;
    let wheel = t.block(w).await?;
    t.check(wheel.starts_with("ironworks:water_wheel"), format!("the wheel is placed: {wheel}"));
    t.check(wheel.contains("axis=z"), format!("along the axle: {wheel}"));
    t.check(t.count_near("water_wheel_body", 8.0).await? >= 1, "the big wheel turns up around it");
    t.set(add(w, [-1, 3, 0]), "water").await?;
    t.set(add(w, [1, 3, 0]), "water").await?;
    t.c().select(1);
    t.look_at(add(w, [0, 1, 0]));
    t.secs(4.0).await?;
    t.shot("water").await?;
    let stored = |t: &T| t.c().view().menu_component(&ENERGY).map_or(0, |e| e.stored);
    for (menu, pos, what) in [("water_turbine", turbine, "turbine"), ("wheel_generator", g, "wheel_generator")] {
        t.op(&format!("menu ironworks:{menu} {}", at(pos))).await?;
        t.screen("core:menu").await?;
        let ok = t
            .until(&format!("the {what} stores energy"), Duration::from_secs(6), |t| stored(t) > 0)
            .await;
        t.shot(what).await?;
        t.c().close_screen();
        t.no_screen().await?;
        ok?;
    }
    Ok(())
}

/// A boiler with three vessels boils water into steam, which runs through a steam pipe and a
/// pipe-and-cable block (made by using a steam pipe on a cable) into a steam engine.
pub async fn ironworks_steam(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    // The boiler: a 3 x 3 firebox with the base in the middle of its front, two layers of vessels.
    let boiler = add(f, [0, 0, -3]);
    t.fill(add(boiler, [-1, 0, -2]), add(boiler, [1, 0, 0]), "ironworks:boiler_firebox").await?;
    t.fill(add(boiler, [-1, 1, -2]), add(boiler, [1, 2, 0]), "ironworks:boiler_vessel").await?;
    t.set(boiler, "ironworks:boiler[facing=south]").await?;
    strike(&t, add(boiler, [1, 1, 0])).await?;
    formed(&t, boiler, "boiler").await?;
    // Out of its front: the pipe-and-cable block, a pipe, then the engine.
    let shared = add(boiler, [0, 0, 1]);
    t.set(shared, "ironworks:cable").await?;
    t.fill(add(boiler, [1, 0, 1]), add(boiler, [2, 0, 1]), "ironworks:steam_pipe").await?;
    let engine = add(boiler, [3, 0, 1]);
    t.set(engine, "ironworks:steam_engine[facing=south]").await?;
    // The steam pipe goes into the cable's block.
    t.op("put me 0 ironworks:steam_pipe 4").await?;
    t.c().select(0);
    look_point(&t, [shared[0] as f64 + 0.72, shared[1] as f64 + 0.72, shared[2] as f64 + 0.72]);
    t.frames(3).await?;
    t.press("core:use");
    t.secs(0.5).await?;
    let both = t.block(shared).await?;
    t.check(both.starts_with("ironworks:steam_cable"), format!("cable and pipe share the block: {both}"));
    let o = at(boiler);
    // A water source under the base keeps it topped up.
    t.set(add(boiler, [0, -1, -1]), "water").await?;
    t.op(&format!("put {o} 0 base:coal 8")).await?;
    t.op(&format!("put {o} 1 base:water_bucket 1")).await?;
    t.secs(1.0).await?;
    t.check_eq(t.slot(&o, 2).await?.0, "base:bucket".into(), "the water bucket comes back empty");
    t.op(&format!("put {o} 1 base:water_bucket 1")).await?;
    t.c().select(1);
    t.look_at(add(boiler, [1, 1, 0]));
    t.secs(2.0).await?;
    t.shot("boiling").await?;
    t.op(&format!("menu ironworks:boiler {o}")).await?;
    t.screen("core:menu").await?;
    t.frames(5).await?;
    t.shot("boiler_menu").await?;
    let layers = t.c().view().menu_component(&BOILER).map(|s| s.layers);
    t.check_eq(layers, Some(2), "two layers of vessels");
    t.c().close_screen();
    t.no_screen().await?;
    t.check(t.block(boiler).await?.contains("lit=true"), "the boiler burns");
    t.cmd("/tick sprint 400").await?;
    t.secs(2.0).await?;
    t.op(&format!("menu ironworks:steam_engine {}", at(engine))).await?;
    t.screen("core:menu").await?;
    let stored = |t: &T| t.c().view().menu_component(&ENERGY).map_or(0, |e| e.stored);
    let ok = t
        .until("the steam engine makes energy", Duration::from_secs(5), |t| stored(t) > 0)
        .await;
    t.frames(3).await?;
    t.shot("engine_menu").await?;
    t.c().close_screen();
    t.no_screen().await?;
    ok
}

/// The steam fist: a punch sends a pig flying; switched to launch mode, it kicks the player up
/// about three blocks off the ground.
pub async fn ironworks_steam_fist(t: T) -> R {
    t.flat().await?;
    let f = t.feet();
    t.op("put me 0 ironworks:steam_fist 1").await?;
    t.c().select(0);
    let pig: u64 = t
        .op(&format!("spawn base:pig {}", at(add(f, [0, 0, -2]))))
        .await?
        .trim()
        .parse()
        .map_err(|e| format!("pig id: {e}"))?;
    t.secs(0.5).await?;
    let where_ = |s: &str| -> [f64; 3] {
        let v: Vec<f64> = s.split_whitespace().skip(1).take(3).filter_map(|v| v.parse().ok()).collect();
        if v.len() == 3 { [v[0], v[1], v[2]] } else { [0.0; 3] }
    };
    let before = where_(&t.op(&format!("entity {pig}")).await?);
    t.look_at(add(f, [0, 0, -2]));
    t.frames(3).await?;
    t.press("core:attack");
    t.secs(1.5).await?;
    let after = where_(&t.op(&format!("entity {pig}")).await?);
    let flew = ((after[0] - before[0]).powi(2) + (after[2] - before[2]).powi(2)).sqrt();
    t.check(flew > 6.0, format!("the pig flies far: {flew:.1} blocks"));
    t.shot("punched").await?;
    let (_, _, used) = t.slot("me", 0).await?;
    t.check(used >= 50, format!("the punch used steam: damage {used}"));

    // Sneak + use: launch mode.
    t.c().look(0.0, -30.0);
    t.hold("core:sneak", 0.6);
    t.secs(0.2).await?;
    t.press("core:use");
    t.secs(0.8).await?;
    t.shot("launch_mode").await?;
    t.look_at(add(t.feet(), [0, -1, 0]));
    t.frames(3).await?;
    let y0 = t.state().pos[1];
    t.press("core:use");
    t.secs(0.15).await?;
    let (_, _, d) = t.slot("me", 0).await?;
    t.note(format!("after launch: fist damage {d}, vel {:?}, y {:.2} (from {y0:.2})", t.state().vel, t.state().pos[1]));
    let r = t
        .until("kicked up into the air", Duration::from_secs(2), |t| t.state().pos[1] > y0 + 2.4)
        .await;
    t.shot("launched").await?;
    r?;
    let peak = std::cell::Cell::new(y0);
    t.until("down again", Duration::from_secs(4), |t| {
        peak.set(peak.get().max(t.state().pos[1]));
        t.state().pos[1] <= y0 + 0.01
    })
    .await?;
    t.note(format!("launch peak {:.2} blocks", peak.get() - y0));
    t.check(peak.get() - y0 < 4.5, "not much more than 3 blocks");
    Ok(())
}

/// Turns the local player to look at point `p` from its eyes.
fn look_point(t: &T, p: [f64; 3]) {
    let s = t.state();
    let eye = [s.pos[0], s.pos[1] + t.c().entity(0).map_or(1.62, |e| e.size[2] as f64), s.pos[2]];
    let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
    let yaw = (-d[0]).atan2(-d[2]).to_degrees() as f32;
    let pitch = d[1].atan2((d[0] * d[0] + d[2] * d[2]).sqrt()).to_degrees() as f32;
    t.c().look(yaw, pitch);
}

/// Waits for a boat to stop gliding; where it stopped.
async fn stopped(t: &T, id: u64) -> Result<[f64; 3], String> {
    let mut last = entity_pos(t, id).await?;
    for _ in 0..30 {
        t.secs(0.4).await?;
        let now = entity_pos(t, id).await?;
        if (now[0] - last[0]).abs() + (now[2] - last[2]).abs() < 0.02 {
            return Ok(now);
        }
        last = now;
    }
    Err(format!("entity {id} never stopped, still moving at {last:?}"))
}

/// Where entity `id` is, from the `entity` op.
async fn entity_pos(t: &T, id: u64) -> Result<[f64; 3], String> {
    let s = t.op(&format!("entity {id}")).await?;
    let v: Vec<f64> = s.split_whitespace().skip(1).take(3).filter_map(|v| v.parse().ok()).collect();
    if v.len() == 3 { Ok([v[0], v[1], v[2]]) } else { Err(format!("no position in '{s}'")) }
}

/// The steam press fed by belts: a chest of ingots and a mold, an extractor and a belt carry them
/// into the press; it stamps plates with steam from a boiler; a second extractor and belt carry
/// the plates out into another chest.
pub async fn ironworks_press(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    // The boiler, two layers, a water source under it, coal in it.
    let boiler = add(f, [2, 0, -3]);
    t.fill(add(boiler, [-1, 0, -2]), add(boiler, [1, 0, 0]), "ironworks:boiler_firebox").await?;
    t.fill(add(boiler, [-1, 1, -2]), add(boiler, [1, 2, 0]), "ironworks:boiler_vessel").await?;
    t.set(boiler, "ironworks:boiler[facing=south]").await?;
    t.set(add(boiler, [0, -1, -1]), "water").await?;
    strike(&t, add(boiler, [0, 1, 0])).await?;
    formed(&t, boiler, "boiler").await?;
    let o = at(boiler);
    t.op(&format!("put {o} 0 base:coal 16")).await?;
    t.op(&format!("put {o} 1 base:water_bucket 1")).await?;
    // The press: its controller faces south, the casing to its right (west), heads on top.
    let press = add(boiler, [-3, 0, 1]);
    t.set(press, "ironworks:steam_press[facing=south]").await?;
    t.set(add(press, [-1, 0, 0]), "ironworks:press_casing").await?;
    t.fill(add(press, [-1, 1, 0]), add(press, [0, 1, 0]), "ironworks:press_head").await?;
    // Steam: pipes from the boiler's front to the press's side.
    t.fill(add(boiler, [-2, 0, 1]), add(boiler, [0, 0, 1]), "ironworks:steam_pipe").await?;
    strike(&t, add(press, [0, 1, 0])).await?;
    formed(&t, press, "steam press").await?;
    // In: chest -> extractor -> two belts running north into the press.
    let chest_in = add(press, [0, 0, 4]);
    t.set(chest_in, "base:chest").await?;
    t.set(add(press, [0, 0, 3]), "ironworks:extractor[facing=north]").await?;
    t.fill(add(press, [0, 0, 1]), add(press, [0, 0, 2]), "ironworks:conveyor_belt[facing=south]").await?;
    let ci = at(chest_in);
    t.op(&format!("put {ci} 0 ironworks:plate_mold 1")).await?;
    t.op(&format!("put {ci} 1 base:iron_ingot 6")).await?;
    // Out: an extractor west of the casing, a belt running west, a chest.
    t.set(add(press, [-2, 0, 0]), "ironworks:extractor[facing=west]").await?;
    t.set(add(press, [-3, 0, 0]), "ironworks:conveyor_belt[facing=east]").await?;
    let chest_out = add(press, [-4, 0, 0]);
    t.set(chest_out, "base:chest").await?;
    // Away from the belts, or the player picks up what rides on them.
    t.cmd(&format!("/tp {} {} {}", f[0] + 4, f[1], f[2] + 3)).await?;
    t.secs(0.3).await?;
    t.look_at(add(press, [0, 0, 1]));
    t.secs(2.5).await?;
    t.shot("belts").await?;
    let p = at(press);
    let mold = t.slot(&p, 0).await?.0;
    t.check_eq(mold, "ironworks:plate_mold".into(), "the belt put the mold in the mold slot");
    t.cmd("/tick sprint 1200").await?;
    t.secs(2.0).await?;
    let co = at(chest_out);
    let count = |inv: &str| -> u32 {
        inv.split_whitespace()
            .filter(|s| s.contains("ironworks:iron_plate"))
            .filter_map(|s| s.rsplit(':').next()?.parse::<u32>().ok())
            .sum()
    };
    let mut inv = String::new();
    for _ in 0..20 {
        inv = t.op(&format!("inv {co}")).await?;
        if count(&inv) >= 4 {
            break;
        }
        t.secs(1.0).await?;
    }
    t.note(format!("press: {} | out chest: {inv}", t.op(&format!("inv {p}")).await?));
    t.shot("pressed").await?;
    let n = count(&inv);
    t.check(n >= 4, format!("iron plates in the far chest: {n}"));
    Ok(())
}

/// The treated boat, driven: put on a pond, the player takes the helm and steers it north; it
/// glides on when let go; with a coal engine on its deck it goes faster; sneak + use on the helm
/// picks it up again.
pub async fn ironworks_boat(t: T) -> R {
    t.flat().await?;
    let f = t.feet();
    t.fill(add(f, [-5, -3, -2]), add(f, [5, -1, -60]), "water").await?;
    t.op("put me 0 ironworks:treated_boat 1").await?;
    t.op("put me 1 ironworks:boat_coal_engine 1").await?;
    t.op("put me 2 base:coal 4").await?;
    t.c().select(0);
    let spot = add(f, [0, -1, -4]);
    t.look_at(spot);
    t.frames(3).await?;
    t.press("core:use");
    t.secs(0.5).await?;
    let near = t.op(&format!("near {} 4", at(spot))).await?;
    let boat: u64 = near
        .split_whitespace()
        .find(|s| s.ends_with(":ironworks:treated_boat"))
        .and_then(|s| s.split(':').next()?.parse().ok())
        .ok_or(format!("no boat on the water: {near}"))?;
    t.check_eq(t.op(&format!("sblock {boat} 0 1 0")).await?, "ironworks:boat_helm".into(), "the boat has its helm");
    t.check_eq(t.slot("me", 0).await?.0, "-".into(), "the boat item was used");
    let b0 = entity_pos(&t, boat).await?;
    // Aboard, on the deck cell behind the helm's left.
    t.cmd(&format!("/tp {:.2} {:.2} {:.2}", b0[0] - 1.0, b0[1] + 1.05, b0[2] - 1.0)).await?;
    t.secs(0.6).await?;
    t.shot("aboard").await?;

    // Take the helm, look north, hold forward.
    let helm = [b0[0], b0[1] + 1.5, b0[2]];
    look_point(&t, helm);
    t.frames(3).await?;
    t.press("core:use");
    t.secs(0.3).await?;
    t.c().look(0.0, -35.0);
    t.frames(2).await?;
    let start = entity_pos(&t, boat).await?;
    t.hold("core:forward", 3.0);
    t.secs(1.5).await?;
    t.shot("steering").await?;
    t.secs(1.5).await?;
    let end = entity_pos(&t, boat).await?;
    let went = start[2] - end[2];
    t.note(format!("by hand: {went:.1} blocks north in 3 s, sideways {:.2}", end[0] - start[0]));
    t.check(went > 6.0, format!("the boat goes north when steered: {went:.1} blocks"));
    let me = t.state().pos;
    let (dx, dz) = (me[0] - end[0], me[2] - end[2]);
    t.check((dx * dx + dz * dz).sqrt() < 2.5 && me[1] > end[1] + 0.5, format!("the player stays aboard: {me:?} vs boat {end:?}"));
    // Let go of the keys: it glides on.
    t.secs(1.0).await?;
    let glide = entity_pos(&t, boat).await?;
    t.check(end[2] - glide[2] > 1.0, format!("it glides on: {:.1} blocks in 1 s", end[2] - glide[2]));
    // Sneak lets go of the helm.
    t.hold("core:sneak", 0.4);
    t.secs(0.6).await?;

    // A coal engine on the deck two blocks to the right, out of the way to the helm, fed with coal.
    let b1 = stopped(&t, boat).await?;
    t.c().select(1);
    look_point(&t, [b1[0] + 1.0, b1[1] + 0.999, b1[2] - 1.0]);
    t.frames(3).await?;
    t.note(format!("aiming to place the engine at: {}", t.op("look").await?));
    t.press("core:use");
    t.secs(0.4).await?;
    let engine = t.op(&format!("sblock {boat} 1 1 -1")).await?;
    t.check(engine.starts_with("ironworks:boat_coal_engine"), format!("engine on the deck: {engine}"));
    t.c().select(2);
    look_point(&t, [b1[0] + 1.0, b1[1] + 1.5, b1[2] - 1.0]);
    t.frames(3).await?;
    t.note(format!("aiming the coal at: {}", t.op("look").await?));
    t.press("core:use");
    t.secs(0.4).await?;
    t.check_eq(t.slot("me", 2).await?.1, 3, "a coal went into the engine");

    // Steer again, faster now.
    look_point(&t, [b1[0], b1[1] + 1.5, b1[2]]);
    t.frames(3).await?;
    t.press("core:use");
    t.secs(0.3).await?;
    t.c().look(0.0, -35.0);
    t.frames(2).await?;
    let start = entity_pos(&t, boat).await?;
    t.hold("core:forward", 3.0);
    t.press("core:perspective");
    t.secs(1.5).await?;
    t.shot("engine").await?;
    t.secs(1.5).await?;
    t.press("core:perspective");
    t.frames(2).await?;
    t.press("core:perspective");
    let end = entity_pos(&t, boat).await?;
    let fast = start[2] - end[2];
    t.note(format!("with the coal engine: {fast:.1} blocks in 3 s"));
    t.check(fast > went * 1.5, format!("faster with the engine: {fast:.1} vs {went:.1}"));
    t.hold("core:sneak", 0.4);
    t.secs(0.6).await?;

    // Breaking the helm: the boat and the engine back into the inventory.
    let b2 = stopped(&t, boat).await?;
    t.c().select(3);
    look_point(&t, [b2[0], b2[1] + 1.5, b2[2]]);
    t.frames(3).await?;
    t.note(format!("aiming at the helm: {}", t.op("look").await?));
    t.hold("core:attack", 4.0);
    t.secs(4.5).await?;
    let inv = t.op("inv me").await?;
    t.check(inv.contains("ironworks:treated_boat") && inv.contains("ironworks:boat_coal_engine"), format!("picked up: {inv}"));
    t.check(t.op(&format!("entity {boat}")).await.is_err(), "the boat is gone from the water");
    Ok(())
}

value! {
    /// The foundry's state as Ironworks syncs it to the open menu.
    #[derive(Default)]
    struct FoundryView { formed: u32, hot: u32, melting: u32, burn: u32, burn_max: u32, total: u32, metals: [u32; 9], progress: [u32; 6], progress_max: [u32; 6], heat: u32, fuel_heat: u32, too_cold: u32 }
}
static FOUNDRY: Component<FoundryView> = Component::named("ironworks:foundry");

/// A 5 x 5 x 3 foundry facing south with `ctrl` in the middle of its front's bottom row.
async fn foundry(t: &T, ctrl: [i32; 3], controller: &str) -> R {
    t.fill(add(ctrl, [-2, 0, -4]), add(ctrl, [2, 2, 0]), "ironworks:foundry_bricks").await?;
    t.fill(add(ctrl, [-1, 1, -3]), add(ctrl, [1, 2, -1]), "air").await?;
    t.fill(add(ctrl, [-1, 1, 0]), add(ctrl, [1, 2, 0]), "ironworks:foundry_window").await?;
    t.set(ctrl, &format!("{controller}[facing=south]")).await
}

/// The foundry's state, read through its menu.
async fn foundry_view(t: &T, ctrl: [i32; 3]) -> Result<FoundryView, String> {
    t.op(&format!("menu ironworks:foundry {}", at(ctrl))).await?;
    t.screen("core:menu").await?;
    t.frames(5).await?;
    let v = t.c().view().menu_component(&FOUNDRY).unwrap_or_default();
    Ok(v)
}

/// A coal-fired foundry melts gold and silver into a visible pool, mixes them into electrum, leaves
/// iron solid (too cold), and a pouring spout casts an electrum ingot in a sand ingot stencil,
/// which the cast uses up.
pub async fn ironworks_foundry(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    let c = add(f, [0, 0, -4]);
    foundry(&t, c, "ironworks:foundry").await?;
    strike(&t, add(c, [1, 0, 0])).await?;
    formed(&t, c, "foundry").await?;
    let o = at(c);
    t.op(&format!("put {o} 0 base:gold_ingot 2")).await?;
    t.op(&format!("put {o} 1 ironworks:silver_ingot 2")).await?;
    t.op(&format!("put {o} 2 base:iron_ingot 1")).await?;
    t.op(&format!("put {o} 6 base:coal 4")).await?;
    t.cmd("/tick sprint 400").await?;
    t.secs(2.0).await?;
    let pool = t.block(add(c, [0, 1, -2])).await?;
    t.check(pool.contains("molten_metal"), format!("a molten pool inside: {pool}"));
    let v = foundry_view(&t, c).await?;
    t.shot("menu").await?;
    t.c().close_screen();
    t.no_screen().await?;
    t.note(format!("foundry metals: {:?}, total {}, hot {}", v.metals, v.total, v.hot));
    t.check(v.total == 400, format!("four ingots melted: {} mB", v.total));
    t.check(v.metals[5] == 400, format!("gold and silver mixed into electrum: {:?}", v.metals));
    t.check(v.hot == 1, "still hot, keeping the pool molten");
    t.check(v.heat == 1200, format!("a coal fire: {} degrees", v.heat));
    t.check(v.too_cold == 1 && v.metals[0] == 0, format!("too cold for iron: too_cold {}, iron {} mB", v.too_cold, v.metals[0]));
    t.check_eq(t.slot(&o, 2).await?.0, "base:iron_ingot".into(), "the iron stays solid in its slot");
    t.c().teleport([c[0] as f64 + 0.5, c[1] as f64 + 4.0, c[2] as f64 + 2.5]);
    t.frames(5).await?;
    t.look_at(add(c, [0, 1, -2]));
    t.frames(10).await?;
    t.shot("pool").await?;

    // A spout on the east wall, a table under it with an ingot stencil.
    let spout = add(c, [3, 2, -2]);
    let table = add(spout, [0, -1, 0]);
    t.set(table, "ironworks:casting_table").await?;
    t.set(spout, "ironworks:pouring_spout[facing=east]").await?;
    let to = at(table);
    t.op(&format!("put {to} 0 ironworks:sand_ingot_stencil 2")).await?;
    t.c().teleport([spout[0] as f64 + 2.5, c[1] as f64, spout[2] as f64 + 0.5]);
    t.frames(5).await?;
    t.c().select(8);
    t.look_at(spout);
    t.frames(5).await?;
    t.press("core:use");
    t.secs(0.4).await?;
    t.shot("pouring").await?;
    t.check_eq(t.wait_slot(&to, 1, 10.0).await?.0, "ironworks:electrum_ingot".into(), "an electrum ingot cast");
    t.check_eq(t.slot(&to, 0).await?.1, 1, "one sand stencil used up by the cast");
    t.shot("cast").await?;
    Ok(())
}

/// A drain on a blast furnace runs its steel down a metal channel into a foundry.
pub async fn ironworks_metal_drain(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    let c = add(f, [0, 0, -4]);
    foundry(&t, c, "ironworks:foundry").await?;
    let b = add(f, [-6, 1, -4]);
    brick_cube(&t, b, "ironworks:blast_bricks", "ironworks:blast_furnace").await?;
    strike(&t, add(c, [1, 0, 0])).await?;
    formed(&t, c, "foundry").await?;
    t.c().teleport([b[0] as f64 + 0.5, f[1] as f64, b[2] as f64 + 3.5]);
    t.frames(5).await?;
    strike(&t, add(b, [-1, 0, 0])).await?;
    formed(&t, b, "blast furnace").await?;
    // The drain against the furnace's east side, the channel between it and the foundry's wall.
    let drain = add(b, [2, -1, -1]);
    let channel = add(drain, [1, 0, 0]);
    t.set(drain, "ironworks:metal_drain[facing=east]").await?;
    t.set(channel, "ironworks:metal_channel").await?;
    t.secs(0.3).await?;
    let ch = t.block(channel).await?;
    t.check(ch.contains("east=true") && ch.contains("west=true"), format!("the channel joins drain and foundry: {ch}"));
    t.op(&format!("put {} 2 ironworks:steel_ingot 3", at(b))).await?;
    t.c().teleport([channel[0] as f64 + 0.5, c[1] as f64 + 2.0, channel[2] as f64 + 3.5]);
    t.frames(5).await?;
    t.look_at(channel);
    let mut seen = String::new();
    for _ in 0..20 {
        seen = t.block(channel).await?;
        if !seen.contains("metal=0") {
            break;
        }
        t.secs(0.1).await?;
    }
    t.check(!seen.contains("metal=0"), format!("metal runs in the channel: {seen}"));
    t.shot("flowing").await?;
    t.secs(2.5).await?;
    let (item, n, _) = t.slot(&at(b), 2).await?;
    t.check(n == 0 || item == "core:air", format!("the furnace's steel all drained: {item} x{n}"));
    let pool = t.block(add(c, [0, 1, -2])).await?;
    t.check(pool.contains("molten_metal") && pool.contains("metal=4"), format!("molten steel in the foundry: {pool}"));
    let v = foundry_view(&t, c).await?;
    t.c().close_screen();
    t.no_screen().await?;
    t.check(v.metals[4] == 300, format!("three ingots of steel arrived: {:?}", v.metals));
    Ok(())
}

/// The oil chain: a diesel generator filled with a bucket powers a nodding rig and an oil still
/// over cables; the rig pumps crude through pipes into a glass tank, the tank feeds the still, and
/// the still's diesel runs on into a second glass tank.
pub async fn ironworks_oil(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    let c = add(f, [0, 0, -5]);
    // The rig faces south: base behind the wellhead, the frame on its middle.
    t.fill(add(c, [0, 0, -3]), add(c, [0, 0, -1]), "ironworks:rig_base").await?;
    t.fill(add(c, [0, 1, -2]), add(c, [0, 2, -2]), "ironworks:rig_frame").await?;
    t.set(c, "ironworks:nodding_rig[facing=south]").await?;
    let generator = add(c, [-3, 0, 0]);
    let still = add(c, [5, 0, 0]);
    t.set(generator, "ironworks:diesel_generator[facing=south]").await?;
    t.set(still, "ironworks:oil_still[facing=south]").await?;
    // Cables along the front of all three; pipes rig -> tank -> still -> tank.
    t.fill(add(c, [-3, 0, 1]), add(c, [5, 0, 1]), "ironworks:cable").await?;
    t.fill(add(c, [1, 0, 0]), add(c, [2, 0, 0]), "ironworks:liquid_pipe").await?;
    t.set(add(c, [3, 0, 0]), "ironworks:glass_tank").await?;
    t.set(add(c, [4, 0, 0]), "ironworks:liquid_pipe").await?;
    t.set(add(c, [6, 0, 0]), "ironworks:liquid_pipe").await?;
    t.set(add(c, [7, 0, 0]), "ironworks:glass_tank").await?;
    t.c().teleport([c[0] as f64 + 3.5, c[1] as f64, c[2] as f64 - 0.5]);
    t.frames(5).await?;
    t.look_at(add(c, [0, 0, -1]));
    t.frames(3).await?;
    t.note(format!("aiming the hammer at: {}", t.op("look").await?));
    strike(&t, add(c, [0, 0, -1])).await?;
    t.shot("struck").await?;
    formed(&t, c, "nodding rig").await?;
    // Diesel into the generator from a bucket.
    t.op("put me 1 ironworks:diesel_bucket 1").await?;
    t.c().teleport([generator[0] as f64 + 0.5, c[1] as f64, generator[2] as f64 + 3.5]);
    t.frames(5).await?;
    t.c().select(1);
    t.look_at(generator);
    t.frames(3).await?;
    t.note(format!("aiming the bucket at: {}", t.op("look").await?));
    for _ in 0..3 {
        t.press("core:use");
        t.secs(0.3).await?;
    }
    t.c().teleport([c[0] as f64 + 2.5, c[1] as f64, c[2] as f64 + 6.5]);
    t.frames(5).await?;
    t.look_at(add(c, [2, 1, -1]));
    t.secs(3.0).await?;
    t.shot("rig").await?;
    for _ in 0..8 {
        t.cmd("/tick sprint 200").await?;
        t.secs(0.5).await?;
    }
    t.secs(2.0).await?;
    let pipe = t.block(add(c, [1, 0, 0])).await?;
    t.check(pipe.contains("west=true") && pipe.contains("east=true"), format!("the pipe joins the rig and the next pipe: {pipe}"));
    let tank1 = t.block(add(c, [3, 0, 0])).await?;
    let tank2 = t.block(add(c, [7, 0, 0])).await?;
    t.note(format!("crude tank: {tank1} | diesel tank: {tank2}"));
    t.check(tank2.contains("fluid=2") && !tank2.contains("level=0"), format!("diesel reached the far tank: {tank2}"));
    let ro = at(c);
    t.op(&format!("menu ironworks:nodding_rig {ro}")).await?;
    t.screen("core:menu").await?;
    t.frames(5).await?;
    t.shot("rig_menu").await?;
    t.c().close_screen();
    t.no_screen().await?;
    t.op(&format!("menu ironworks:oil_still {}", at(still))).await?;
    t.screen("core:menu").await?;
    t.frames(5).await?;
    t.shot("still_menu").await?;
    t.c().close_screen();
    t.no_screen().await?;
    t.c().teleport([c[0] as f64 + 6.5, c[1] as f64 + 2.0, c[2] as f64 + 4.5]);
    t.frames(5).await?;
    t.look_at(add(c, [2, 0, -1]));
    t.secs(1.5).await?;
    t.shot("running").await?;
    // The status card: the hammer held, looking at the rig.
    t.op("put me 0 ironworks:forge_hammer 1").await?;
    t.c().select(0);
    t.c().teleport([c[0] as f64 + 2.5, c[1] as f64, c[2] as f64 + 3.5]);
    t.frames(5).await?;
    t.look_at(c);
    t.secs(1.0).await?;
    t.shot("status_card").await?;
    Ok(())
}

/// The Bessemer converter: a coke-fired foundry melts iron, a spout pours it into the converter
/// under it, the converter blows it into steel and tips the steel into a casting table in front.
pub async fn ironworks_bessemer(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    let c = add(f, [0, 0, -4]);
    foundry(&t, c, "ironworks:foundry").await?;
    strike(&t, add(c, [1, 0, 0])).await?;
    formed(&t, c, "foundry").await?;
    let o = at(c);
    t.op(&format!("put {o} 0 base:iron_ingot 5")).await?;
    t.op(&format!("put {o} 6 ironworks:coke 8")).await?;
    t.cmd("/tick sprint 400").await?;
    t.secs(2.0).await?;
    // A spout on the east wall, the converter under it facing east, a table in front of that.
    let spout = add(c, [3, 2, -2]);
    let conv = add(spout, [0, -1, 0]);
    let table = add(conv, [1, 0, 0]);
    t.set(add(conv, [0, -1, 0]), "base:stone").await?;
    t.set(add(table, [0, -1, 0]), "base:stone").await?;
    t.set(conv, "ironworks:bessemer_converter[facing=east]").await?;
    t.set(table, "ironworks:casting_table").await?;
    t.set(spout, "ironworks:pouring_spout[facing=east]").await?;
    let to = at(table);
    t.op(&format!("put {to} 0 ironworks:ingot_stencil 1")).await?;
    t.c().teleport([conv[0] as f64 + 2.5, c[1] as f64, conv[2] as f64 + 2.5]);
    t.frames(5).await?;
    t.c().select(8);
    t.look_at(spout);
    t.frames(5).await?;
    t.note(format!("aiming at: {}", t.op("look").await?));
    t.press("core:use");
    t.secs(7.0).await?;
    t.look_at(conv);
    t.frames(5).await?;
    t.shot("blowing").await?;
    let co = at(conv);
    t.op(&format!("menu ironworks:bessemer_converter {co}")).await?;
    t.screen("core:menu").await?;
    t.frames(5).await?;
    t.shot("menu").await?;
    t.c().close_screen();
    t.no_screen().await?;
    t.cmd("/tick sprint 640").await?;
    t.secs(1.5).await?;
    t.c().teleport([conv[0] as f64 + 0.5, c[1] as f64 + 1.0, conv[2] as f64 + 3.0]);
    t.frames(5).await?;
    t.look_at(conv);
    t.frames(10).await?;
    t.shot("tipped").await?;
    t.c().teleport([conv[0] as f64 + 3.5, c[1] as f64, conv[2] as f64 + 0.5]);
    t.frames(5).await?;
    t.look_at(conv);
    t.frames(10).await?;
    t.shot("tipped_east").await?;
    t.check_eq(t.wait_slot(&to, 1, 10.0).await?.0, "ironworks:steel_ingot".into(), "the converter poured a steel ingot");
    t.check_eq(t.slot(&co, 0).await?.0, "ironworks:slag".into(), "a lump of slag left in the converter");
    Ok(())
}

/// Blasting: a charge on a stone wall, its shot wire carried from the charge to a plunger, the
/// plunger pushed: the wall gets a hole and its stone drops.
pub async fn ironworks_blasting(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    t.fill(add(f, [-3, 0, -9]), add(f, [3, 4, -4]), "base:stone").await?;
    let charge = add(f, [0, 1, -3]);
    t.set(charge, "ironworks:blasting_charge[facing=south]").await?;
    let plunger = add(f, [3, 0, 1]);
    t.set(plunger, "ironworks:blasting_plunger[facing=south,pressed=up]").await?;
    t.op("put me 1 ironworks:shot_wire 4").await?;
    t.c().select(1);
    t.look_at(charge);
    t.frames(3).await?;
    t.note(format!("aiming the wire at: {}", t.op("look").await?));
    t.press("core:use");
    t.secs(0.3).await?;
    t.c().teleport([f[0] as f64 + 1.5, f[1] as f64, f[2] as f64 + 2.5]);
    t.frames(5).await?;
    t.look_at(add(f, [0, 1, -2]));
    t.secs(1.0).await?;
    t.shot("carrying_wire").await?;
    t.look_at(plunger);
    t.frames(3).await?;
    t.press("core:use");
    t.secs(0.8).await?;
    t.c().select(5);
    t.look_at(add(f, [0, 1, -3]));
    t.secs(1.0).await?;
    t.shot("wired").await?;
    t.look_at(plunger);
    t.frames(3).await?;
    t.press("core:use");
    t.secs(0.5).await?;
    t.look_at(add(f, [0, 1, -4]));
    t.frames(4).await?;
    t.shot("blast").await?;
    t.secs(2.0).await?;
    t.shot("crater").await?;
    let hole = t.block(add(f, [0, 1, -5])).await?;
    t.check(hole.contains("air"), format!("the stone in front of the charge is gone: {hole}"));
    let edge = t.block(add(f, [0, 1, -9])).await?;
    t.check(edge.contains("stone"), format!("the far side of the wall stands: {edge}"));
    let drops = t.op("entities item").await.unwrap_or_default();
    t.note(format!("dropped: {}", drops.chars().take(200).collect::<String>()));
    Ok(())
}

/// Track with a curve and a slope; a handcar put on it rolls when pumped, round the curve and
/// on, and comes back down the slope if it doesn't make it up.
pub async fn ironworks_track(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    // North from the player six blocks, a curve to the east, four east, a slope up, three high.
    for dz in 1..=6 {
        t.set(add(f, [0, 0, -dz]), "ironworks:iron_track[shape=ns]").await?;
    }
    t.set(add(f, [0, 0, -7]), "ironworks:iron_track[shape=es]").await?;
    for dx in 1..=4 {
        t.set(add(f, [dx, 0, -7]), "ironworks:iron_track[shape=ew]").await?;
    }
    t.set(add(f, [5, 0, -7]), "ironworks:iron_track[shape=up_e]").await?;
    t.fill(add(f, [6, 0, -7]), add(f, [8, 0, -7]), "base:stone").await?;
    for dx in 6..=8 {
        t.set(add(f, [dx, 1, -7]), "ironworks:iron_track[shape=ew]").await?;
    }
    t.c().teleport([f[0] as f64 - 2.5, f[1] as f64, f[2] as f64 + 1.5]);
    t.frames(5).await?;
    t.look_at(add(f, [-3, 3, -9]));
    t.secs(0.5).await?;
    t.shot("layout").await?;

    let car = add(f, [0, 0, -2]);
    let id: u64 = t.op(&format!("spawn ironworks:handcar {} {} {}", car[0], car[1], car[2])).await?.parse().map_err(|e| format!("{e}"))?;
    t.secs(0.3).await?;
    let start = t.op(&format!("entity {id}")).await?;
    t.note(format!("car put down: {start}"));
    t.op(&format!("onto {id} 0.4")).await?;
    t.secs(0.4).await?;
    t.c().look(0.0, -82.0);
    t.secs(0.2).await?;
    t.shot("on_car").await?;
    t.note(format!("aiming: {}", t.op("look").await?));
    for _ in 0..6 {
        t.press("core:use");
        t.secs(0.35).await?;
    }
    t.shot("pumping").await?;
    let moving = t.op(&format!("entity {id}")).await?;
    t.note(format!("after pumping: {moving}"));
    let z_of = |s: &str| s.split_whitespace().nth(3).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let x_of = |s: &str| s.split_whitespace().nth(1).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    t.check(z_of(&moving) < z_of(&start) - 1.0, format!("pumped, it rolls north: {start} -> {moving}"));
    t.secs(1.5).await?;
    t.shot("riding").await?;
    t.secs(2.5).await?;
    let later = t.op(&format!("entity {id}")).await?;
    t.note(format!("later: {later}"));
    t.check(x_of(&later) > f[0] as f64 + 1.0, format!("it went round the curve and on east: {later}"));
    t.secs(4.0).await?;
    let end = t.op(&format!("entity {id}")).await?;
    t.note(format!("at rest: {end}"));
    t.cmd(&format!("/tp {} {} {}", f[0] as f64 + 3.5, f[1] + 2, f[2] as f64 - 3.5)).await?;
    t.frames(5).await?;
    t.look_at(add(f, [5, 0, -7]));
    t.secs(0.5).await?;
    t.shot("slope").await?;
    t.cmd(&format!("/tp {} {} {}", f[0] as f64 + 10.5, f[1] + 2, f[2] as f64 - 4.0)).await?;
    t.frames(5).await?;
    t.look_at(add(f, [8, 1, -7]));
    t.secs(0.5).await?;
    t.shot("car").await?;

    // Laying: a track put where track lies to its south and its east curves to join them.
    let a = add(f, [-1, 0, -1]);
    t.set(add(f, [-1, 0, 0]), "ironworks:iron_track[shape=ns]").await?;
    t.op("put me 0 ironworks:iron_track 8").await?;
    t.c().select(0);
    t.cmd(&format!("/tp {} {} {}", a[0] as f64 - 0.5, a[1], a[2] as f64 - 1.5)).await?;
    t.frames(5).await?;
    t.look_at(add(a, [0, -1, 0]));
    t.frames(3).await?;
    t.note(format!("aiming the track at: {}", t.op("look").await?));
    t.shot("laying").await?;
    t.press("core:use");
    t.secs(0.4).await?;
    let laid = t.block(a).await?;
    t.note(format!("laid: {laid}"));
    t.check(laid.contains("shape=es"), format!("laid track curves to join its neighbours: {laid}"));
    Ok(())
}

/// The bench supplier refills a crafting grid from a chest; the metal chests' sizes; a long fall
/// under a parachute, gliding, a steam fist blast, and a landing without harm.
pub async fn ironworks_comforts(t: T) -> R {
    t.flat().await?;
    let f = t.feet();
    let item = |n: &str| Item::lookup(n).unwrap_or(u32::MAX);

    // The supplier on a crafting table, a chest of planks beside it.
    let table = add(f, [2, 0, 0]);
    let chest = add(f, [3, 0, 0]);
    t.set(table, "base:crafting_table").await?;
    t.set(add(table, [0, 1, 0]), "ironworks:bench_supplier").await?;
    t.set(chest, "base:chest[facing=west]").await?;
    t.op(&format!("insert {} {} {} birch_planks 20", chest[0], chest[1], chest[2])).await?;
    t.op("put me 0 birch_planks 2").await?;
    t.c().select(0);
    t.look_at(table);
    t.frames(2).await?;
    t.press("core:use");
    t.screen("core:menu").await?;
    // Crafting table: 0-8 grid, 9 result, 10-36 main, 37-45 hotbar.
    let (planks, stick) = (item("base:birch_planks"), item("base:stick"));
    t.click_ui("slot:37", 0);
    t.until("planks on the cursor", Duration::from_secs(5), |t| t.c().cursor_stack().item == planks).await?;
    t.click_ui("slot:0", 1);
    t.frames(3).await?;
    t.click_ui("slot:3", 1);
    t.until("sticks in the result", Duration::from_secs(5), |t| t.c().menu_slot(9).item == stick).await?;
    for n in 1..=3 {
        t.secs(0.6).await?;
        t.click_ui("slot:9", 0);
        let refilled = t
            .until("the grid refilled", Duration::from_secs(3), |t| {
                t.c().cursor_stack().count == 4 * n && t.c().menu_slot(0).item == planks && t.c().menu_slot(3).item == planks
            })
            .await;
        let c = t.c();
        t.note(format!("craft {n}: cursor {} x{}, grid {} {}", c.cursor_stack().item, c.cursor_stack().count, c.menu_slot(0).count, c.menu_slot(3).count));
        t.check(refilled.is_ok(), format!("craft {n}: the supplier put planks back in the grid"));
    }
    t.shot("supplied").await?;
    let left = t.op(&format!("inv {} {} {}", chest[0], chest[1], chest[2])).await?;
    t.note(format!("the chest after three crafts: {left}"));
    t.check(left.contains("birch_planks:14"), format!("six planks came out of the chest: {left}"));
    t.c().close_screen();
    t.no_screen().await?;

    // The metal chests.
    for (i, (name, slots)) in [("copper_chest", 36u32), ("bronze_chest", 45), ("iron_chest", 54), ("steel_chest", 72)].into_iter().enumerate() {
        let at = add(f, [-3 + 2 * i as i32, 0, -3]);
        t.set(at, &format!("ironworks:{name}[facing=east]")).await?;
        t.look_at(at);
        t.frames(3).await?;
        t.note(format!("aiming at the {name}: {}", t.op("look").await?));
        t.press("core:use");
        t.screen("core:menu").await?;
        t.frames(5).await?;
        let n = t.c().menu().map_or(0, |m| m[2]);
        t.check_eq(n, slots + 36, &format!("{name}: its slots and the player's"));
        if name != "copper_chest" {
            t.shot(name).await?;
        }
        t.c().close_screen();
        t.no_screen().await?;
    }

    // The parachute, worn; the steam fist in launch mode.
    t.op("mode survival").await?;
    t.op("put me 37 ironworks:parachute").await?;
    t.note(format!("worn: {}", t.op("inv me").await?));
    t.op("put me 1 ironworks:steam_fist").await?;
    t.c().select(1);
    t.look_at(add(f, [0, -1, 2]));
    t.hold("core:sneak", 0.6);
    t.frames(4).await?;
    t.press("core:use");
    t.secs(0.8).await?;
    let health = t.state().health;
    t.cmd(&format!("/tp {} {} {}", f[0] as f64 + 0.5, f[1] + 40, f[2] as f64 + 0.5)).await?;
    t.c().look(0.0, 0.0);
    t.secs(1.5).await?;
    let a = t.state().pos;
    let canopy = t.op(&format!("near {} {} {} 5", a[0].floor(), a[1].floor() + 2.0, a[2].floor())).await?;
    t.check(canopy.contains("parachute_canopy"), format!("the canopy opened above: {canopy}"));
    t.secs(1.0).await?;
    let b = t.state().pos;
    let (sink, ahead) = (a[1] - b[1], a[2] - b[2]);
    t.note(format!("in a second: sank {sink:.2}, went north {ahead:.2}"));
    t.check(sink > 0.5 && sink < 4.0, format!("it sinks slowly: {sink:.2} a second"));
    t.check(ahead > 4.0, format!("it glides where you look: {ahead:.2} a second"));
    t.c().look(0.0, 50.0);
    t.secs(0.2).await?;
    t.shot("canopy").await?;
    t.c().look(0.0, 0.0);
    t.press("core:use");
    t.secs(0.5).await?;
    let c = t.state().pos;
    t.secs(0.5).await?;
    let d = t.state().pos;
    let fast = c[2] - d[2];
    t.note(format!("after the blast: {fast:.2} in half a second (gliding {:.2})", ahead / 2.0));
    t.check(fast > ahead / 2.0 + 0.5, format!("the fist's blast speeds the glide: {fast:.2} in half a second"));
    let fist = t.slot("me", 1).await?;
    t.note(format!("the fist after the blast: {fist:?}"));
    t.until("landed", Duration::from_secs(30), |t| t.state().pos[1] < f[1] as f64 + 0.1).await?;
    t.secs(1.0).await?;
    let after = t.state().health;
    t.check(after >= health, format!("landed unhurt from 40 blocks: {health} -> {after}"));
    let gone = t.op(&format!("near {} {} {} 6", d[0].floor(), f[1] as f64, d[2].floor())).await.unwrap_or_default();
    t.note(format!("near the landing: {gone}"));
    Ok(())
}

/// Seven parts copper and one of tin melted in a coal-fired foundry mix into bronze (extra tin
/// stays tin), which casts into a bronze ingot; raw tin smelts into a tin ingot.
pub async fn ironworks_bronze(t: T) -> R {
    t.flat().await?;
    t.op("mode creative").await?;
    let f = t.feet();
    let c = add(f, [0, 0, -4]);
    foundry(&t, c, "ironworks:foundry").await?;
    strike(&t, add(c, [1, 0, 0])).await?;
    formed(&t, c, "foundry").await?;
    let o = at(c);
    // Seven copper to one tin make bronze; the second tin is left over.
    for (slot, n) in [(0, 2), (1, 2), (2, 2), (3, 1)] {
        t.op(&format!("put {o} {slot} ironworks:copper_ingot {n}")).await?;
    }
    t.op(&format!("put {o} 4 ironworks:raw_tin 2")).await?;
    t.op(&format!("put {o} 6 base:coal 8")).await?;
    t.cmd("/tick sprint 400").await?;
    t.secs(2.0).await?;
    let v = foundry_view(&t, c).await?;
    t.c().close_screen();
    t.no_screen().await?;
    t.note(format!("foundry metals: {:?}, total {}", v.metals, v.total));
    t.check(v.metals[8] == 800, format!("700 mB copper and 100 mB tin mixed into 800 mB bronze: {:?}", v.metals));
    t.check(v.metals[7] == 100 && v.metals[2] == 0, format!("the extra tin is left, no copper: {:?}", v.metals));
    let spout = add(c, [3, 2, -2]);
    let table = add(spout, [0, -1, 0]);
    t.set(table, "ironworks:casting_table").await?;
    t.set(spout, "ironworks:pouring_spout[facing=east]").await?;
    let to = at(table);
    t.op(&format!("put {to} 0 ironworks:sand_ingot_stencil 2")).await?;
    t.c().teleport([spout[0] as f64 + 2.5, c[1] as f64, spout[2] as f64 + 0.5]);
    t.frames(5).await?;
    t.c().select(8);
    t.look_at(spout);
    t.frames(5).await?;
    // The bottom of the pool pours first: the leftover tin, then the bronze.
    t.press("core:use");
    t.check_eq(t.wait_slot(&to, 1, 10.0).await?.0, "ironworks:tin_ingot".into(), "the leftover tin cast first");
    t.op(&format!("put {to} 1 ironworks:tin_ingot 0")).await?;
    t.secs(0.5).await?;
    t.press("core:use");
    t.check_eq(t.wait_slot(&to, 1, 10.0).await?.0, "ironworks:bronze_ingot".into(), "then a bronze ingot");
    t.shot("cast").await?;

    // Raw tin in a furnace.
    let furnace = add(f, [-3, 0, 0]);
    t.set(furnace, "base:furnace[facing=east]").await?;
    let fo = at(furnace);
    t.op(&format!("put {fo} 0 ironworks:raw_tin 1")).await?;
    t.op(&format!("put {fo} 1 base:coal 1")).await?;
    t.cmd("/tick sprint 300").await?;
    t.check_eq(t.wait_slot(&fo, 2, 10.0).await?.0, "ironworks:tin_ingot".into(), "raw tin smelts into a tin ingot");
    // Tin ore and the metal blocks are there to be found and placed.
    for b in ["ironworks:tin_ore", "ironworks:tin_block", "ironworks:bronze_block", "ironworks:molten_metal[metal=8,level=8]"] {
        let p = add(f, [2, 0, 2]);
        t.set(p, b).await?;
        let got = t.block(p).await?;
        t.check(got.starts_with(b.split('[').next().unwrap_or(b)), format!("{b} placed: {got}"));
    }
    Ok(())
}
