//! Iron track and the handcar.
//!
//! - **Iron track**: two iron rails on wooden sleepers. It lies straight, turns a quarter in a
//!   curve, or climbs one block in a slope. Put down, it joins the track beside it (a curve where
//!   two tracks meet at a corner, a slope toward track one block higher); the forge hammer turns
//!   it to its next shape.
//! - **Handcar**: a flat car with a see-saw lever, put on a track from its item. Stand on it and
//!   pump the lever (use the car): each stroke pushes it on, the way you look along the track;
//!   a stroke against the way it rolls brakes it. It rolls on by itself, slows down slowly,
//!   speeds up down slopes and slows climbing them, and stops at the end of the line. Sneak and
//!   use it to pick it up.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, SQRT_2};

use weft_sdk::signal::Frame;
use weft_sdk::*;

use crate::{HAMMER, TAB};

pub static TRACK: Block = Block::named("iron_track");
pub static HANDCAR_ITEM: Item = Item::named("handcar");
pub static HANDCAR: Entity = Entity::named("handcar");

value! {
    #[derive(Default)]
    pub struct Handcar {
        /// 1 while it stands on a track.
        pub on: u32,
        /// The track block it is on, the side it came in by (`Dir` face) and how far along it is.
        pub block: [i32; 3],
        pub entry: u32,
        pub t: f32,
        /// Blocks a second, the way it rolls (from `entry` to the other end).
        pub speed: f32,
        /// Ticks until the lever takes another stroke.
        pub cool: u32,
        /// The yaw it shows (the car looks the same both ways, so it never turns round).
        pub yaw: f32,
    }
}
pub static HANDCAR_STATE: Component<Handcar> = Component::named("ironworks:handcar");

/// The shapes, as the `shape` property names them: straights, curves (the two sides they join),
/// slopes (`up_n`: climbing toward the north).
const SHAPES: [&str; 10] = ["ns", "ew", "ne", "es", "sw", "wn", "up_n", "up_e", "up_s", "up_w"];

/// Top of the rails, blocks above the track block's floor.
const RAIL_TOP: f64 = 2.5 / 16.0;
/// Fastest it goes, blocks a second.
const MAX_SPEED: f32 = 9.0;
/// Speed a stroke adds.
const STROKE: f32 = 1.1;
/// Ticks between strokes.
const STROKE_TICKS: u32 = 6;
/// Speed lost each tick on the level, and the share kept.
const ROLL_LOSS: f32 = 0.012;
const DRAG: f32 = 0.996;
/// Speed gained (or lost) each tick on a slope.
const SLOPE_PULL: f32 = 0.16;

pub fn register(r: &mut Registry) {
    r.block(&TRACK)
        .prop("shape", SHAPES)
        .states(track_model)
        .not_solid()
        .hardness(0.7)
        .mineable("pickaxe")
        .sound_group("base:block.stone")
        .placement(place_track)
        .on_placed(|w, c| fit(w, c.pos))
        .on_use(hammer_track)
        .tab(&TAB);

    r.entity_component(&HANDCAR_STATE, Handcar::default(), component_flags::SAVE);
    r.entity(&HANDCAR)
        .size(1.0, 0.35)
        .health(20.0)
        .invulnerable()
        .solid()
        .kinematic()
        .carry_height(2.0)
        .no_egg()
        .attach(&HANDCAR_STATE)
        .model(handcar_model())
        .animations("handcar")
        .on_interact(pump)
        .on_tick(|t| {
            let w = t.world();
            for &id in t.ids() {
                tick_car(&w, id);
            }
        });
    r.item(&HANDCAR_ITEM).texture("handcar").max_stack(1).on_use(place_car).tab(&TAB);
}

// ------------------------------------------------------------------------------ track shapes

/// The two sides a shape joins, and for a slope the side it climbs to.
fn ends(shape: &str) -> (Dir, Dir, Option<Dir>) {
    use Dir::*;
    match shape {
        "ns" => (North, South, None),
        "ew" => (East, West, None),
        "ne" => (North, East, None),
        "es" => (East, South, None),
        "sw" => (South, West, None),
        "wn" => (West, North, None),
        "up_n" => (South, North, Some(North)),
        "up_e" => (West, East, Some(East)),
        "up_s" => (North, South, Some(South)),
        _ => (East, West, Some(West)),
    }
}

fn shape_at(w: &World, pos: [i32; 3]) -> Option<&'static str> {
    let state = w.get_loaded(pos)?;
    if !TRACK.is(state) {
        return None;
    }
    let s = w.prop(pos, "shape")?;
    SHAPES.iter().copied().find(|&x| x == s)
}

fn add(p: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

/// The way the track at `pos` would join toward `d`: whether there is track there that leads
/// back, at the same level (0), one up (1: a slope should climb to it) or one down (-1).
fn joins_toward(w: &World, pos: [i32; 3], d: Dir) -> Option<i32> {
    let o = d.offset();
    for dy in [0, 1, -1] {
        let p = add(pos, [o[0], dy, o[2]]);
        if let Some(s) = shape_at(w, p) {
            let (a, b, high) = ends(s);
            let back = d.opposite();
            let leads = match dy {
                // Level: its end toward us is its low one.
                0 => (a == back || b == back) && high != Some(back),
                // One up: its low end faces us (or it lies level, and we climb to it).
                1 => (a == back || b == back) && high != Some(back),
                // One down: its high end faces us, or level track we could slope down to.
                _ => high == Some(back) || (high.is_none() && (a == back || b == back)),
            };
            // Track that doesn't lead back still counts as "there", for straight track to head to.
            if leads || dy == 0 {
                return Some(dy);
            }
        }
    }
    None
}

/// Put down: straight the way the player looks, until `fit` sees what is around it.
fn place_track(p: &Place, props: &mut Props) {
    props.set("shape", if p.horizontal() % 2 == 0 { "ns" } else { "ew" });
}

/// Just put down: join the track around it.
fn fit(w: &World, pos: [i32; 3]) {

    let now = w.prop(pos, "shape").unwrap_or("ns").to_string();
    let sides = [Dir::North, Dir::East, Dir::South, Dir::West];
    let found: Vec<(Dir, i32)> = sides.iter().filter_map(|&d| joins_toward(w, pos, d).map(|dy| (d, dy))).collect();
    let keep = now.as_str();
    let shape = if let Some(&(d, _)) = found.iter().find(|(_, dy)| *dy == 1) {
        match d {
            Dir::North => "up_n",
            Dir::East => "up_e",
            Dir::South => "up_s",
            _ => "up_w",
        }
    } else {
        let level: Vec<Dir> = found.iter().map(|&(d, _)| d).collect();
        let has = |d: Dir| level.contains(&d);
        let pairs = [(Dir::North, Dir::East, "ne"), (Dir::East, Dir::South, "es"), (Dir::South, Dir::West, "sw"), (Dir::West, Dir::North, "wn")];
        if (has(Dir::North) || has(Dir::South)) && !(has(Dir::East) || has(Dir::West)) {
            "ns"
        } else if (has(Dir::East) || has(Dir::West)) && !(has(Dir::North) || has(Dir::South)) {
            "ew"
        } else if let Some(&(_, _, c)) = pairs.iter().find(|(a, b, _)| has(*a) && has(*b)) {
            if level.len() == 2 { c } else { keep }
        } else {
            keep
        }
    };
    if shape != keep {
        w.set_prop(pos, "shape", shape);
    }
}

/// The forge hammer turns track to its next shape.
fn hammer_track(u: &mut Use) -> bool {
    let w = u.world();
    let player = u.player();
    let held = w.inventory(player).get(w.selected_slot(player));
    if held.is_empty() || held.item != HAMMER.id() {
        return false;
    }
    let pos = u.pos();
    let now = w.prop(pos, "shape").unwrap_or("ns");
    let i = SHAPES.iter().position(|&s| s == now).unwrap_or(0);
    w.set_prop(pos, "shape", SHAPES[(i + 1) % SHAPES.len()]);
    w.play_sound(&Sound::named("construct.clank"), [pos[0] as f64 + 0.5, pos[1] as f64 + 0.2, pos[2] as f64 + 0.5], 0.4);
    true
}

// ------------------------------------------------------------------------------ track looks

const RAIL: &str = "iron_track_rail";
const SLEEPER: &str = "iron_track_sleeper";
/// The two rails, x from-to (texels).
const RAILS: [(f32, f32); 2] = [(2.5, 4.0), (12.0, 13.5)];
/// Each rail's middle, off the track's middle.
const GAUGE: f32 = 4.75;

fn auto(tex: &str) -> [(&str, [f32; 4]); 6] {
    [(tex, [-1.0, 0.0, 0.0, 0.0]); 6]
}

/// Straight track `from`..`to` texels along z, of a block facing north (sleepers every 4).
fn straight<'s>(mut s: State<'s>, frame: Frame, from: f32, to: f32, tilt: Option<([f32; 3], Dir, f32)>) -> State<'s> {
    let mut z = from + 1.0;
    while z + 2.0 <= to {
        s = s.framed_box_with(frame, [1.0, 0.0, z], [15.0, 1.0, z + 2.0], auto(SLEEPER), [0; 6], tilt);
        z += 4.0;
    }
    for (a, b) in RAILS {
        s = s.framed_box_with(frame, [a, 1.0, from], [b, 2.5, to], auto(RAIL), [0; 6], tilt);
    }
    s
}

/// A curve joining north and east of a block facing north: arcs about the north-east corner.
fn curve<'s>(mut s: State<'s>, frame: Frame) -> State<'s> {
    let at = |r: f32, a: f32| [16.0 - r * a.cos(), r * a.sin()];
    for a in [15.0f32, 45.0, 75.0] {
        let m = at(8.0, a.to_radians());
        s = s.framed_box_with(
            frame,
            [m[0] - 6.5, 0.0, m[1] - 1.0],
            [m[0] + 6.5, 1.0, m[1] + 1.0],
            auto(SLEEPER),
            [0; 6],
            Some(([m[0], 0.0, m[1]], Dir::Up, a)),
        );
    }
    for r in [8.0 - GAUGE, 8.0 + GAUGE] {
        let n = if r > 8.0 { 6 } else { 3 };
        let step = 90.0 / n as f32;
        for k in 0..n {
            let a = (k as f32 + 0.5) * step;
            let m = at(r, a.to_radians());
            let half = r * (step / 2.0).to_radians().sin() + 0.35;
            s = s.framed_box_with(
                frame,
                [m[0] - 0.75, 1.0, m[1] - half],
                [m[0] + 0.75, 2.5, m[1] + half],
                auto(RAIL),
                [0; 6],
                Some(([m[0], 1.0, m[1]], Dir::Up, a)),
            );
        }
    }
    s
}

fn track_model<'s>(p: &Props, s: State<'s>) -> State<'s> {
    let shape = p.get("shape");
    let front = |d: Dir| Frame::new(Dir::Down, d);
    let s = s.texture(RAIL);
    match shape {
        "ns" => straight(s, front(Dir::North), 0.0, 16.0, None).selection([0.0; 3], [16.0, 2.5, 16.0]),
        "ew" => straight(s, front(Dir::East), 0.0, 16.0, None).selection([0.0; 3], [16.0, 2.5, 16.0]),
        "ne" | "es" | "sw" | "wn" => {
            let d = match shape {
                "ne" => Dir::North,
                "es" => Dir::East,
                "sw" => Dir::South,
                _ => Dir::West,
            };
            curve(s, front(d)).selection([0.0; 3], [16.0, 2.5, 16.0])
        }
        _ => {
            let d = ends(shape).2.unwrap_or(Dir::North);
            // Laid along the slope: from the low (south) edge up to the high one.
            let long = 16.0 * SQRT_2 as f32;
            let s = straight(s, front(d), 16.0 - long, 16.0, Some(([8.0, 0.0, 16.0], Dir::East, 45.0)));
            s.selection([0.0; 3], [16.0, 4.0, 16.0])
                .selection([0.0, 4.0, 0.0], [16.0, 8.0, 12.0])
                .selection([0.0, 8.0, 0.0], [16.0, 12.0, 8.0])
                .selection([0.0, 12.0, 0.0], [16.0, 16.0, 4.0])
        }
    }
}

// ------------------------------------------------------------------------------ the path

fn xz(d: Dir) -> [f64; 2] {
    let o = d.offset();
    [o[0] as f64, o[2] as f64]
}

/// Where along a track block of `shape`, entered by `entry`, a car is at `t` (0..1), from the
/// block's corner.
fn point(shape: &str, entry: Dir, t: f64) -> [f64; 3] {
    let (a, b, high) = ends(shape);
    let exit = if entry == a { b } else { a };
    let (ea, eb) = (xz(entry), xz(exit));
    let (x, z) = if ea[0] * eb[0] + ea[1] * eb[1] == 0.0 {
        // A quarter circle about the corner between the two ends.
        let c = [0.5 + 0.5 * (ea[0] + eb[0]), 0.5 + 0.5 * (ea[1] + eb[1])];
        let (s, k) = (t * FRAC_PI_2).sin_cos();
        (c[0] - 0.5 * (eb[0] * k + ea[0] * s), c[1] - 0.5 * (eb[1] * k + ea[1] * s))
    } else {
        (0.5 + 0.5 * ea[0] * (1.0 - t) + 0.5 * eb[0] * t, 0.5 + 0.5 * ea[1] * (1.0 - t) + 0.5 * eb[1] * t)
    };
    let y = match high {
        Some(h) if h == exit => t,
        Some(_) => 1.0 - t,
        None => 0.0,
    };
    [x, y, z]
}

/// Blocks along the track through one block.
fn length(shape: &str) -> f64 {
    let (a, b, high) = ends(shape);
    if high.is_some() {
        SQRT_2
    } else if a.opposite() == b {
        1.0
    } else {
        FRAC_PI_4
    }
}

fn other_end(shape: &str, entry: Dir) -> Dir {
    let (a, b, _) = ends(shape);
    if entry == a { b } else { a }
}

/// The track a car leaving `block` (of `shape`) by `exit` rolls onto: its block, shape and the
/// side it comes in by.
fn next(w: &World, block: [i32; 3], shape: &str, exit: Dir) -> Option<([i32; 3], &'static str, Dir)> {
    let o = exit.offset();
    let up = (ends(shape).2 == Some(exit)) as i32;
    let entry = exit.opposite();
    let there = add(block, [o[0], up, o[2]]);
    if let Some(s) = shape_at(w, there) {
        let (a, b, high) = ends(s);
        if (a == entry || b == entry) && high != Some(entry) {
            return Some((there, s, entry));
        }
    }
    let below = add(there, [0, -1, 0]);
    if let Some(s) = shape_at(w, below) {
        if ends(s).2 == Some(entry) {
            return Some((below, s, entry));
        }
    }
    None
}

// ------------------------------------------------------------------------------ the car

/// The car: a plank deck on four iron wheels, a post in the middle carrying the see-saw lever
/// with a handle bar at each end. Its +z is along the track.
fn handcar_model() -> Model {
    let parts = vec![
        Part::new("car", [0.0, 0.0, 0.0])
            .cube([-7.0, 4.0, -11.0], [14.0, 2.0, 22.0], [0.0, 0.0])
            .cube([-6.0, 2.5, -10.0], [12.0, 1.5, 2.0], [76.0, 0.0])
            .cube([-6.0, 2.5, 8.0], [12.0, 1.5, 2.0], [76.0, 0.0])
            .cube([-8.0, 0.0, -9.0], [1.0, 5.0, 5.0], [0.0, 24.0])
            .cube([7.0, 0.0, -9.0], [1.0, 5.0, 5.0], [0.0, 24.0])
            .cube([-8.0, 0.0, 4.0], [1.0, 5.0, 5.0], [0.0, 24.0])
            .cube([7.0, 0.0, 4.0], [1.0, 5.0, 5.0], [0.0, 24.0])
            .cube([-1.5, 6.0, 6.0], [3.0, 9.0, 3.0], [12.0, 24.0])
            .cube([-2.5, 14.0, 6.5], [5.0, 2.0, 2.0], [24.0, 24.0]),
        // Boxes relative to the pivot on top of the post.
        Part::new("lever", [0.0, 15.0, 7.5])
            .cube([-1.0, -0.5, -9.5], [2.0, 1.0, 19.0], [0.0, 36.0])
            .cube([-6.0, -1.0, -11.0], [12.0, 2.0, 1.5], [44.0, 36.0])
            .cube([-6.0, -1.0, 9.5], [12.0, 2.0, 1.5], [44.0, 36.0])
            .child_of(0),
    ];
    Model::from(parts).uv(128, 64)
}

/// Puts a car on the track looked at.
fn place_car(u: &mut ItemUse) -> bool {
    let w = u.world();
    let Some((pos, _)) = u.target() else { return false };
    let Some(shape) = shape_at(&w, pos) else { return false };
    let (entry, _, _) = ends(shape);
    let p = point(shape, entry, 0.5);
    let at = [pos[0] as f64 + p[0], pos[1] as f64 + p[1] + RAIL_TOP, pos[2] as f64 + p[2]];
    if !w.near(at, 0.9, Some(&HANDCAR)).is_empty() {
        return true;
    }
    let id = w.spawn(&HANDCAR, at);
    if id == 0 {
        return false;
    }
    if let Some(s) = w.component_mut(id, &HANDCAR_STATE) {
        *s = Handcar { on: 1, block: pos, entry: entry.face(), t: 0.5, ..Handcar::default() };
        s.yaw = yaw_of(shape, entry, 0.5, 0.0);
    }
    if !w.creative(u.player()) {
        u.set_stack(u.stack().shrink(1));
    }
    true
}

/// Which way the track runs there, as a yaw closest to `was` (the car is the same both ways).
fn yaw_of(shape: &str, entry: Dir, t: f64, was: f32) -> f32 {
    let (a, b) = (point(shape, entry, (t - 0.02).max(0.0)), point(shape, entry, (t + 0.02).min(1.0)));
    let mut yaw = (b[0] - a[0]).atan2(b[2] - a[2]) as f32;
    let pi = PI as f32;
    while yaw - was > pi / 2.0 {
        yaw -= pi;
    }
    while was - yaw > pi / 2.0 {
        yaw += pi;
    }
    yaw
}

/// Along the track, the way the car rolls, in x and z.
fn heading(shape: &str, entry: Dir, t: f64) -> [f64; 2] {
    let (a, b) = (point(shape, entry, (t - 0.02).max(0.0)), point(shape, entry, (t + 0.02).min(1.0)));
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let l = (dx * dx + dz * dz).sqrt().max(1e-6);
    [dx / l, dz / l]
}

fn tick_car(w: &World, id: u64) {
    let Some(mut st) = w.entity(id) else { return };
    let Some(mut s) = w.component(id, &HANDCAR_STATE).copied() else { return };
    s.cool = s.cool.saturating_sub(1);

    // Find the track it was put on (or lies on after loading).
    let shape = if s.on != 0 { shape_at(w, s.block) } else { None };
    let Some(mut shape) = shape.or_else(|| {
        let p = st.block_pos();
        for b in [p, add(p, [0, -1, 0])] {
            if let Some(sh) = shape_at(w, b) {
                s.on = 1;
                s.block = b;
                s.entry = ends(sh).0.face();
                s.t = 0.5;
                s.speed = 0.0;
                return Some(sh);
            }
        }
        None
    }) else {
        // Off the track: it stays where it is.
        s.on = 0;
        st.vel = [0.0; 3];
        w.set_entity(id, &st);
        if let Some(c) = w.component_mut(id, &HANDCAR_STATE) { *c = s; }
        return;
    };
    let mut entry = Dir::from_face(s.entry);
    if !matches!(entry, d if d == ends(shape).0 || d == ends(shape).1) {
        entry = ends(shape).0;
    }

    // Slopes pull it down; it slows by itself.
    if let Some(high) = ends(shape).2 {
        s.speed += if other_end(shape, entry) == high { -SLOPE_PULL } else { SLOPE_PULL };
    }
    if s.speed < 0.0 {
        entry = other_end(shape, entry);
        s.t = 1.0 - s.t;
        s.speed = -s.speed;
    }
    s.speed = ((s.speed - ROLL_LOSS) * DRAG).clamp(0.0, MAX_SPEED);

    // Roll along, block to block.
    let mut left = s.speed as f64 / 20.0;
    let mut t = s.t as f64;
    while left > 0.0 {
        let len = length(shape);
        let ahead = next(w, s.block, shape, other_end(shape, entry));
        // At the end of the line it stops with its wheels still on the track.
        let end = if ahead.is_some() { 1.0 } else { 1.0 - 0.45 / len };
        let room = (end - t) * len;
        if left <= room {
            t += left / len;
            break;
        }
        left -= room.max(0.0);
        match ahead {
            Some((b, sh, e)) => {
                s.block = b;
                shape = sh;
                entry = e;
                t = 0.0;
            }
            None => {
                t = end;
                s.speed = 0.0;
                break;
            }
        }
    }
    s.t = t as f32;
    s.entry = entry.face();

    let p = point(shape, entry, t);
    let to = [s.block[0] as f64 + p[0], s.block[1] as f64 + p[1] + RAIL_TOP, s.block[2] as f64 + p[2]];
    st.vel = [(to[0] - st.pos[0]) * 20.0, (to[1] - st.pos[1]) * 20.0, (to[2] - st.pos[2]) * 20.0];
    s.yaw = yaw_of(shape, entry, t, s.yaw);
    st.yaw = s.yaw;
    w.set_entity(id, &st);
    if let Some(c) = w.component_mut(id, &HANDCAR_STATE) { *c = s; }
}

/// A stroke of the lever: on the way the player looks along the track, or a brake against it.
/// Sneaking picks the car up.
fn pump(e: &mut EntityEvent) {
    let w = e.world();
    let (car, player) = (e.entity(), e.other());
    let Some(me) = w.entity(player) else { return };
    if me.pose == abi::pose::CROUCH {
        w.remove(car);
        let left = if w.creative(player) { ItemStack::EMPTY } else { w.inventory(player).insert(ItemStack::new(HANDCAR_ITEM.id(), 1)) };
        if !left.is_empty() {
            w.spawn_item([me.pos[0], me.pos[1] + 0.5, me.pos[2]], left);
        }
        e.handled();
        return;
    }
    let Some(mut s) = w.component(car, &HANDCAR_STATE).copied() else { return };
    if s.on == 0 || s.cool > 0 {
        return;
    }
    let Some(shape) = shape_at(&w, s.block) else { return };
    s.cool = STROKE_TICKS;
    let mut entry = Dir::from_face(s.entry);
    let along = heading(shape, entry, s.t as f64);
    let look = [-(me.yaw as f64).sin(), -(me.yaw as f64).cos()];
    let ahead = along[0] * look[0] + along[1] * look[1] >= 0.0;
    if s.speed < 0.05 && !ahead {
        // Standing still, it starts off the way the player looks.
        entry = other_end(shape, entry);
        s.t = 1.0 - s.t;
        s.entry = entry.face();
        s.speed = STROKE;
    } else if ahead {
        s.speed = (s.speed + STROKE).min(MAX_SPEED);
    } else {
        s.speed = (s.speed - STROKE * 1.5).max(0.0);
    }
    if let Some(c) = w.component_mut(car, &HANDCAR_STATE) { *c = s; }
    w.play_animation(car, "pump", false);
    w.play_sound(&Sound::named("construct.clank"), [me.pos[0], me.pos[1] + 0.8, me.pos[2]], 0.15);
    e.handled();
}
