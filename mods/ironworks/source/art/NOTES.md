# Ironworks art: inventory, how it was made, and code notes

The Ironworks mod (`mods/ironworks`, as of cc42683f7) came with
placeholder art: every block and item texture is 16 px (our house style is 32 px), flat colours,
no shading. This file lists every asset the code uses, its state, what replaces it, and the code
issues found on the way.

The scripts beside this file make the art: `iw_derive.py` (art made in code from approved art,
animation strips, glow masks), `iw_gui.py` (GUI bars), `iw_entities.py` (entity skins),
`iw_render.py` (review renders of the code models), `batches/iw_*.tsv` (the generated block
batches), `item_jobs.json` (item prompts), `build.sh` (runs them all), `look.txt` (the in-game
look script).

Status words: **placeholder** = the 16 px flat stand-in it replaced, **new** = redone at 32 px,
**derived** = made in code from our approved base-game art (recolour, merge, strip).

## How the art is made

| What | How |
|---|---|
| Metal blocks (tin, silver, bronze, electrum, rose gold, steel) | derived: the base game's approved `iron_block` gradient-mapped onto each metal's ramp; `copper_block` is the base game's own |
| Ores (copper, tin, silver) | derived: the base game's graded ores (tile 0, on our stone); silver = tin's marks recoloured galena-dark with silver glints |
| Ingots, raw ores | derived: the base game's approved copper/tin/bronze/steel ingots and raw copper/tin as they are; silver, electrum, rose gold ingots recoloured from iron's; raw silver from raw iron |
| Oil buckets | derived: the base game's water bucket, the water recoloured to crude oil, diesel, creosote |
| Molten metals (9) and oils (3) | derived: 16 looping frames drawn like our lava and water (`derive.py`'s drift), in each metal's heat ramp; molten `_e` masks as strips |
| Bricks, casings, machine faces, chests, pipes, tracks, benches | new: generated with the block master prompt (`block-textures`), 4 a image, our approved tiles (furnace, iron block, bricks, steel plate, crucible, forge…) attached as the style key |
| Lit/running fronts | generated beside their cold front, then derived: only the fire pixels (grown by one) pasted onto the cold front so the two never drift; `_idle` (not built yet) = the cold front duller and darker; `_e` masks redrawn at 32 px from the fire |
| Items (tools, materials, stencils, molds…) | new: `game-art`'s `art.py item` (item master prompt, our key); steel plate/rod/gear recoloured from iron's; stencil and mold shapes cut into one generated blank each in code so all five shapes match |
| GUI bars and gauges | new, in code (`iw_gui.py`): the base UI kit's bronze bar frame (`attack_bar`) at 2 image px a GUI px, fills per contents (energy current, steam, water, creosote, molten metal); the flame is the kit's own |
| Entities (pear, handcar, rig beam, water wheel, parachute) | new, in code: each code model's box unwrap painted at 2× (32 texels a block) from our materials with the box models' light (top lit, sides, bottom dark) |

## Blocks

Face order in code: -X, +X, -Y, +Y, -Z, +Z. `[-1,0,0,0]` UV = crop by the box's position.

| Block | Textures | Model | Glow / anim | State |
|---|---|---|---|---|
| coke_block, steel_block | same name | cube | – | placeholder → new / derived |
| copper/silver/tin_ore | `{m}_ore` | cube | – | placeholder → derived |
| copper/silver/electrum/rose_gold/tin/bronze_block | `{m}_block` | cube | – | placeholder → derived |
| molten_metal (9 metals, level 1..16) | `molten_{m}` | slab 16×level×16, UV stretched (see issue 2) | `_e` + `.anim` 16 frames | placeholder → derived |
| coke_bricks, blast_bricks, foundry_bricks | same | cube | – | placeholder → new |
| Controllers: coke_oven, blast_furnace, arc_furnace, foundry, electric_foundry, creosote_power_plant, steam_press, boiler, nodding_rig | side texture + `{front}_idle` (not formed) / `{front}` (formed) / `{front}_lit` | cube | `_lit_e` on all but press and rig | placeholder → new + derived |
| arc_casing (formed 48³ shell) | `arc_casing`, `arc_frame`, `arc_panel`, `arc_trim`, `arc_vent` | framed boxes | `arc_panel_e`, `arc_trim_e` (always on) | placeholder → new |
| graphite_electrode (wear 0..3, arc) | `graphite_electrode(_lit)` | 6×(16..7)×6 | none | placeholder → new |
| plant_casing, press_casing, boiler_firebox, rig_base(+_top) | same | cube | – | placeholder → new |
| creosote_tank | `creosote_tank(_top)` | cube | – | placeholder → new |
| foundry_window | `foundry_window` | cube, cutout | – | placeholder → new |
| heating_coil | `heating_coil`, `heating_coil_top`, bottom `foundry_bricks` | cube | `heating_coil_top_e` | placeholder → new |
| press_head | `press_head`, `_top`, `_bottom` | cube | – | placeholder → new |
| boiler_vessel | `boiler_vessel(_top)` | cube | – | placeholder → new |
| steam_engine, oil_still, diesel_generator | `_side`, `_top`, `_front` / `_front_running` | cube | – | placeholder → new |
| rig_frame | `rig_frame` | 12×16×12 box, cutout | – | placeholder → new |
| asphalt, treated_planks | same | cube | – | placeholder → new |
| water_turbine | `_top` / `_top_spin` (8 frames), `_side`, `_bottom` | cube | `.anim` | placeholder → new |
| wheel_generator, steel_wheel_generator | `{n}`, `{n}_back` | cube | – | placeholder → new |
| axle, water_wheel (hub) | `axle`, `water_wheel_hub` | rod 3×3×16 (+ hub 8³) | – | placeholder → new |
| cable, gold_wire, silver_wire, steam_pipe, steam_cable | same | off-centre lanes (issue 3) | – | placeholder → new (painted as an even material so any band reads) |
| liquid_pipe | `liquid_pipe` | core 6³, arms, flanges | – | placeholder → new |
| glass_tank | `glass_tank` + liquid `{oil}_still` | box + liquid | `_still` anim | placeholder → new |
| crude_oil, diesel, creosote | `{n}_still` (also flowing) | liquid | `.anim` 16 frames | placeholder → derived |
| metal_drain | `metal_drain_front`, `_side`, top `foundry_bricks` | cube | – | placeholder → new |
| metal_channel, pouring_spout | `foundry_bricks` + molten | boxes | molten anim | (uses the above) |
| casting_table | `foundry_bricks`, `casting_table_top`; stencil `casting_stencil` / `sand_casting_stencil`; cast molten or `{m}_block` | boxes | – | placeholder → new |
| bessemer_converter | `bessemer_stand` (+ pear entity) | plate + 2 posts | – | placeholder → new |
| blasting_charge | `blasting_charge` | 8×8×5 | – | placeholder → new |
| blasting_plunger | `_side`, `_top`, `_rod` | box, rod, T-bar | – | placeholder → new |
| copper/bronze/iron/steel_chest | `{m}_chest_side`, `_top`, `_front` | 14³ box (sides show u 1..15, v 2..16) | – | placeholder → new |
| conveyor_belt | top `conveyor_{n,s,e,w}` (8-frame strips), side `conveyor_side` (UV v 13..16), `conveyor_bottom` | 16×3×16 | `.anim` | placeholder → new |
| extractor | `_front`, `_back`, `_side`, `_top` | cube | – | placeholder → new |
| boat_helm | `boat_helm` | post + wheel bars | – | placeholder → new |
| boat_coal_engine | `_side`, `_top`, `boat_engine_bottom`, `_front` / `_front_lit` | cube | `_front_lit_e` | placeholder → new |
| boat_steam_engine | `_side`, `_top`, `boat_engine_bottom`, `_front` | cube | – | placeholder → new |
| iron_track (10 shapes) | `iron_track_rail`, `iron_track_sleeper` | sleepers + rails | – | placeholder → new |
| assembly_bench (2 cells) | `assembly_bench_top`, `_wood`, `_blueprint`, `_steel` | boxes | – | placeholder → new |
| bench_supplier | `bench_supplier_wood`, `_copper` | boxes | – | placeholder → new |

Unused block textures: none. Missing: `iron_block`, `gold_block` (issue 1).

## Items (43, all placeholders, all used, all named in en_us.lang)

forge_hammer, coke, slag, graphite, bitumen, shot_wire, steam_canister, steam_fist, treated_boat,
handcar, parachute → **new** (art.py). raw_copper/silver/tin, copper/silver/electrum/rose_gold/tin/
bronze/steel ingots, crude_oil/diesel/creosote buckets → **derived**. iron_plate/rod/gear → **new**,
steel_plate/rod/gear → **derived** (iron's recoloured). ingot/plate/rod/gear/block stencils, the
five sand stencils, plate/rod/gear molds → **new** blank + shapes cut in code.

## GUI

| File | Used | State |
|---|---|---|
| `ironworks_energy(_fill)` 80×8 → right | energy bars (arc, electric foundry, plant, engine, turbines, rig, still, generator); also the liquid tank gauges at 80×6 (issue 7) | placeholder → new |
| `ironworks_flame(_fill)` 14×14 ↑ | coal foundry, boiler | placeholder → the kit's flame |
| `ironworks_metal(_fill)` 14×44 ↑ | foundry | placeholder → new |
| `ironworks_tank(_fill)` 12×44 ↑ | coke oven, power plant, boiler (creosote) | placeholder → new |
| `ironworks_water(_fill)` 12×44 ↑ | boiler | placeholder → new |
| `ironworks_steam(_fill)` 12×44 ↑ | boiler, press | placeholder → new |
| `ironworks_steam_bar(_fill)` 80×8 → | steam engine | placeholder → new |
| `icon.png` 64×64 | the mod list's icon (engine) | placeholder → new |

## Entities

UVs are box unwraps in model pixels; the declared UV size (`Model::uv`) is what the shader divides
by, so a 2× picture lines up with no code change (`model.wgsl:49,59`).

| Entity | Parts (cube @ uv) | UV / PNG | Animations |
|---|---|---|---|
| bessemer_pear (reshaped) | foot 6×2×6 @0,40; lower 9×3×9 @0,16; belly 11×5×11 @0,0; shoulder 9×3×9 @0,28; neck 7×2×7 @24,40; mouth 5×2×5 @0,50; pins 16×3×3 @22,50 | 64×64 / 64×64 | blow, tip, tipped, right |
| handcar | deck 14×2×22 @0,0; beams 12×1.5×2 @76,0; wheels 1×5×5 @0,24; post 3×9×3 @12,24; handle 5×2×2 @24,24; lever beam 2×1×19 @0,36; bars 12×2×1.5 @44,36 | 128×64 / 128×64 | pump |
| nodding_rig_beam (reshaped) | bearing 6×3×6 @96,64, gearbox 8×9×8 @68,88; beam 4×4×52 @0,0; horsehead 6×8×6 @0,64, 7×6×7 @24,64, 6×6×6 @52,64; wireline 1×28.5×1 @52,80; equalizer 17×3×3 @68,80; pitman arms 1×27×1 @60,80; crank arms 2×6.5×5 @0,80; shaft 10×2×2 @24,80 | 128×128 / 128×128 | nod |
| water_wheel_body | spokes 72×3×3, paddles 8×2×14, rims 30×4×4, **all @0,0** (issue 4) | 256×256 / 64×64 | spin_slow, spin, spin_fast |
| parachute_canopy | 48×2×48 @0,0; 40×2×40 @0,50; 30×2×30 @0,92; 16×2×16 @160,50; cords 0.5×36×0.5 @192,0 | 256×128 / 256×128 | none |
| parachute pack (worn) | player skin layout | 64×32 | – |

Particle `build_pixel` (8×8 white, tinted by each particle type): fine as it is (a plain square the
engine tints). Sounds: construct clank/done, bessemer roar, blasting boom: not art, untouched.

## Should animate, and how

Block animation: `<name>.png` as a vertical strip of square frames + `<name>.anim`
(`frametime`, `interpolate`, `frames`); a `_e` mask must be a strip with the same frames. No code
change needed for any of these, the states exist:

| Block | State that runs | Animation now |
|---|---|---|
| Lit fronts: coke oven, blast furnace, foundry, electric foundry, boiler, power plant, boat coal engine | `lit` | fire flicker, 4-frame strip + `_e` strip, frametime 3, interpolated |
| arc_furnace_front_lit, graphite_electrode_lit (`arc`) | `lit` / `arc` | arc crackle, 4 frames + `_e` |
| oil_still_front_running, diesel_generator_front_running | `running` | fire / gauge flicker, 4 frames + `_e` |
| steam_engine_front_running, steam_press_front_lit | `running` / `lit` | steam wisps rising, 4 frames, frametime 4 |
| conveyor_north/south/east/west (the belt top) | always moving | scrolls along its run, 8 frames at 4 px (the code's 2 px a tick at 16 px) |
| water_turbine_top_spin | `spinning` | the runner turns, 8 frames over a quarter turn, housing still |
| molten metals, oils | always | 16-frame drift like the base game's lava, molten ones with `_e` |
| nodding_rig_front_lit | `lit` | still (a green lamp; nothing moves on the face) |
| Entities: pear, handcar, rig, water wheel, parachute | code animations | unchanged, new skins |

Picture-only state props (game logic unchanged; each set from what the code already tracks):

| Block | Prop | Shows |
|---|---|---|
| wheel_generator, steel_wheel_generator | `running` (power > 0) | `{n}_back_running`: the hub turns, 4 frames at 0/22.5/45/67.5° |
| extractor | `running` (it pulled an item) | `extractor_front_running`: the ring marches round its frame |
| arc_casing | `lit` (the arc is lit) | `arc_panel`/`arc_trim` pulse; `_off` when cold |
| heating_coil | `lit` (the electric foundry heats) | `heating_coil_top` pulses; `_off` when cold |
| metal_channel | `flow` at full | `molten_{m}_flow` runs along the channel |
| pouring_spout stream | `pouring` | `molten_{m}_fall` scrolls down |

## Model code changed with the art

`Part::cube` origins are relative to the part's pivot (`client/models.rs:165`), but four parts
were written as if absolute, so they sat a pivot's offset away from where they were meant:

- `oil.rs` beam_model: the crank hung 26 px below its meant place (3.5 blocks under the beam, apart
  from it) and the beam floated 3 px over its bearing. Now relative, and rebuilt as a pumpjack: a stepped curved horsehead with the wireline off its face, an equalizer
  under the tail with two pitman arms down to the crank shaft, the crank's counterweight arms, a
  gearbox on the base block carrying the shaft; the beam's hanging counterweight is gone. Same
  bones (`bearing`, `beam`, `crank`), so `nodding_rig_beam.animation.json` is unchanged.
- `bessemer.rs` pear_model: stepped into an egg (6-9-11-9-7-5 wide, mouth a pixel forward) on the
  same pins at the same height, belly 11 wide to stay clear of the posts; same bone `pear`.
- `track.rs` handcar lever: floated 15 px over its post; boxes now relative to the pivot.
- `parachute.rs` cords: hung at twice their offset (44 px out, off the canopy) and turned 38
  radians; now relative, and 38° (issue 5 below, fixed).

- `oil.rs` wireline: lengthened 5 px so the rod reaches the wellhead (the controller under the
  horsehead).

Checked in game on a build of this branch: every block, front (cold, lit, running), animation,
GUI and entity skin.

## Code issues seen (not fixed)

1. Cold iron and gold casts ask for `iron_block` / `gold_block` unqualified (casting.rs:170-172), so they resolve to missing `ironworks:` textures and show the magenta checker; they need `base:iron_block`, `base:gold_block`.
2. The molten pool's sides squash the whole texture into `level` px (metals.rs:150-151 UV `[0,0,16,16]`); every other box crops (`-1`). Shows through foundry windows.
3. Cable lanes are off-centre: power core at 10..13 (silver 9.5..13.5), steam at 2..8 (cable.rs:36-47); only those bands of the textures show.
4. Water wheel declares a 256×256 UV with a 64×64 PNG, and every cube uses uv (0,0) (water.rs:228-238): all parts sample one patch, so the texture must stay an even plank tile; a real skin needs per-cube UVs.
5. ~~Parachute cords: `.rotation(±38.0, …)` is radians~~ fixed with the art (above).
6. The blast furnace's flame gauge uses base's `flame` class (multiblock.rs:228), the others `ironworks_flame`.
7. Liquid gauges reuse the energy bar at 80×6 (fluids.rs:448) while its art is 80×8; no liquid bar art.
8. No glow for the nodding rig (colour [0,0,0], oil.rs:246); `steam_press_front_lit`, `nodding_rig_front_lit`, `graphite_electrode_lit` have no `_e`.
9. ~~`arc_panel_e`, `arc_trim_e`, `heating_coil_top_e` glow all the time~~ fixed with the `lit` props (above).
10. Helper entities without `.no_egg()` get nameless spawn eggs: casting.rs:92, channel.rs:48, conveyor.rs:56 and 76, fluids.rs:163, blasting.rs:129.
11. `src/cable.rs.new` is an empty leftover file.
12. The arc furnace controller stays a full cube inside the formed shell, whose front wall is set back 2–5 px (arc.rs:91-99), so it sticks out.
13. Bessemer posts reach y 17 (bessemer.rs:97-98); auto UV clamps to 0..16, so their top pixel stretches.
14. The boat helm has no facing (always in the x-y plane); the rig frame's A-frame look must come from cutout transparency; the blasting charge's "fuse cap" isn't modelled; liquids have no `_flow` texture.

Also: this branch's base textures are still 16 px; the 32 px Ironworks art matches the newer 32 px
base art, not this branch's.
