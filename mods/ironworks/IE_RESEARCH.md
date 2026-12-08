# Immersive Engineering: Research Notes for Ironworks

Source: github.com/BluSunrize/ImmersiveEngineering, branch `1.21.1` (the repo's current main line). Read on 2026-12-07. Numbers come from source, generated recipe JSON, `IEServerConfig` and the manual `.txt` files. Values marked *(unverified)* are from memory and were not confirmed in source.

## License (read first)

- **Code and assets:** "Blu's License of Common Sense" (the `LICENSE` file). You may not redistribute the project, source or compiled, without BluSunrize's permission. For art and models: "always ask for permission before copying assets", always credit, and only addons may remix assets.
- **Third-party assets** listed in the README: some sounds are CC BY 4.0 or CC BY 3.0, and some bricks and textures are MIT (from Engineer's Decor).
- **Our policy:** take mechanics and ideas only. Do not copy code, names (for example "Engineer's Hammer" or "Treated Wood"), textures, models, sounds or the manual text. Every number below is a balance reference to re-tune, not a value to copy.
- **Immersive Petroleum** (Flaxbeard, used for §6): no license file is visible on the GitHub repo page, so treat it as all rights reserved. Ideas only.

---

## 1. Bessemer converter (IE counterparts: blast furnace + improved blast furnace)

**What IE does.** IE has no tilting converter. Steel comes from a brick multiblock, and every machine part is static.
- **Inputs:** iron plus solid fuel.
- **Outputs:** steel to the front and slag to the back.
- **Processing (`FurnaceHandler`):**
  - Progress counts down and burn time counts down alongside it.
  - When fuel runs out, progress *freezes*. It does not reset.
  - Fuel is only consumed when a valid recipe has room in the output.
  - Inputs are consumed only at completion.
- **Improved furnace:**
  - A hopper on top feeds it. It ejects into inventories every 8 ticks.
  - Up to two preheaters (fixed side offsets) each add +1 to the speed multiplier while they hold power.
  - The speed multiplier also multiplies fuel burn, so preheaters make the furnace faster but not more fuel-efficient.

**Key numbers.**
- Steel takes 1200 ticks (60 s) per ingot, and coke burns for 1200 ticks, so 1 coke makes 1 steel.
- A preheater uses 32 Flux/t and has an 8000 buffer. Two preheaters give 3x speed.
- Preheater fan: 20°/tick, wrapped at π because the fan is 2-fold symmetric.
- Smoke particles rise from a fixed top position.

**Rendering of animated parts.** Static shells are baked models. Moving parts (fans, wheels) are drawn by a block-entity renderer from a synced `active` bool plus a client-side angle. The server sends only the state change; the client animates.

**Why it works.** The furnace is a simple fuel→time contract. Power is an *optional accelerator*, which bridges the pre-electric and electric eras. Freezing instead of resetting means players are never punished.

**Recommendations.**
- Make the Bessemer converter a *batch* process with a visible cycle: charge molten pig iron (tilted), blow (upright, about 20 s), then pour (tilted).
- Drive the tilt from a server-synced phase enum plus the start tick, and interpolate the angle on the client with partial ticks.
- Air supply is the analogue of the preheater. A blower or bellows multiplies blow speed. Fuel per batch stays constant, or better, the hot blow is self-heating.
- Only emit the spark fountain while the phase is BLOW.
- Pause, rather than ruin, a batch when air or power is lost.

## 2. Crude oil in the world (IE counterparts: mineral veins, excavator, core sample drill)

**What IE does.**
- **Vein generation:** veins are virtual. No blocks are placed; they are circles stored per dimension.
  - Each chunk takes its highest Perlin-noise column. If it passes a 0.9 threshold, it becomes a vein center.
  - Radius is 12–43 blocks. Veins must not overlap each other's centers.
  - The mineral type is a biome-filtered weighted pick.
  - New veins start with random depletion of up to 20% of their yield.
- **Fail chance:** with d = dist²/r², fail chance is d²(3−2d) (a smoothstep). The centre always succeeds and the edge always fails.
- **Overlapping veins:** at any column they share the pick by saturation (1−d).
- **Prospecting has two tiers:**
  - A cheap survey tool narrows the vein center, and repeated samples sharpen the estimate.
  - The core sample drill gives exact composition, saturation and yield. It takes 200 ticks at 40 Flux/t.
  - A sample placed in an item frame or on a map marks the location.
- **Excavator:**
  - Draws 4096 Flux/t. The bucket wheel turns 1°/tick, so 8 buckets means one dig every 45 ticks.
  - Each dig depletes the vein by 1. Yield is 38,400 digs, roughly 24 real hours of continuous running.
  - A failed roll yields spoil (stone or dirt).
  - Comparator output shows the remaining yield.
- **Fluids:** IE does not have fluid deposits. The manual says samples "don't reveal aquifers or fluids". Oil comes from the Immersive Petroleum addon.

**Why it works.**
- Siting is a skill: drilling at the centre beats the edge.
- Scarcity is long but finite, and depletion is visible.
- Prospecting is a small, satisfying minigame.

**Recommendations.**
- Store oil fields as virtual ellipses in world save data, with center, radius, total mB and remaining mB.
- Use the smoothstep for *pressure/flow multiplier* rather than a fail chance.
- Ship a cheap seismic probe (an imprecise direction or distance hint) and a powered core drill (exact mB, pressure and saturation).
- Add surface hints such as tar seeps or oily puddle blocks near the center.

## 3. Blasting charges (IE counterpart: gunpowder barrel)

**What IE does.** IE *does* have a mining explosive. The railgun and chemical thrower are not explosives: the railgun is kinetic, and the thrower sprays fluids that a pilot light can ignite.

The gunpowder barrel primes as an entity with an 80-tick fuse and smoke each tick. It then runs a custom `DirectionalMiningExplosion`:
- **Scan:** a radius-7 sphere. It counts solid blocks and total blast resistance, and sums "weakness" vectors toward open space.
- **Mode by enclosure:**
  - *Blasting* (buried, ≥ about 1/3 sphere volume solid, low openness): crater radius 3.2 that breaks blocks up to resistance 25. It adds two extra radius-4 spheres stepped toward the free face, forming a cone, so a tunnel forms.
  - *Subsurface:* crater 3, shockwave 11, resistance cap 6.
  - *Surface:* crater 2, shockwave 16. It only breaks resistance ≤ 1.75, plus grass and leaves out to the shockwave radius.
- **Crater edge:** blocks within 0.1 of the edge survive 10% of the time.
- **Entity damage:** (shockwave/8)³ / dist² × 192, with knockback clamped at ±5.

**Why it works.** Placement skill is rewarded: drill a hole, insert the charge, get a clean tunnel. A surface charge is loud and mostly harmless, which stops griefing and terrain-scarring.

**Recommendations.**
- Make Ironworks blasting charges explicitly directional: stemmed charges in drilled holes break toward the nearest free face.
- Compute openness with an IE-style weighted scan.
- Use a fuse block or wire and a blasting machine (plunger) for delayed, chained detonation.
- Drop most broken ore as items with a yield bonus to make it a mining tool.
- Keep the surface-mode nerf.

## 4. Handcar / rail vehicle (IE counterpart: storage minecarts)

**What IE does.** IE adds four carts: wooden crate, reinforced crate, wooden barrel and metal barrel.
- Each cart is a vanilla minecart carrying one *embedded block entity*. The cart reuses the block's inventory and GUI, its comparator override and its synced data.
- Breaking a cart drops an item that keeps its contents (shulker-style).
- The overlay system also works on carts, so looking at a barrel cart shows its fluid.
- There is no self-propelled vehicle, no new rail type and no rail interaction beyond vanilla. The "skyhook" zipline rides on wires, which is the closest thing to a vehicle.

**Why it works.** It reuses existing block logic for free, and a barrel or crate on wheels is intuitive.

**Recommendations.**
- Build the handcar as a rail entity with *player-pumped* propulsion: alternating clicks or a hold-and-release rhythm build speed, with a visible see-saw lever animated from velocity.
- Give it a small cargo slot.
- Design an "embedded block entity" cart for tank and crate cars, so Ironworks tanks can ride rails and feed the oil logistics loop.
- Make the overlay (§8) work on vehicles.

## 5. Glass liquid tanks (IE counterparts: sheetmetal tank, silo)

**What IE does.** The sheetmetal tank is a 3×3, 5-high multiblock holding 512 buckets (512,000 mB).
- **Ports:** two, both on the centre column.
  - A top input (fill only).
  - A bottom IO port. It outputs to all side and top neighbours of the bottom-centre block, but not down, at up to 1000 mB/tick per neighbour.
- **Redstone:** output is *disabled by default* and enabled by a redstone signal. Pipes can still pull.
- **Comparator:** output updates every tick, independent of redstone, using a "layered" mapping split across the 4 layers. Each layer reports its own fill, so stacked comparators read a level gauge.
- **Fluid rendering:** IE does *not* fill the volume. A block-entity renderer draws a flat gauge panel on all 4 sides: a dark 24×24 px backing square with a 16 px fluid column whose height is amount/capacity. It sits 0.004 offset against z-fighting.
- **Overlay:** looking at the tank while holding a fluid item shows its contents.

**Why it works.** The gauge is cheap to draw and readable from any side. Default-closed output prevents accidental floods.

**Recommendations.**
- Since our tanks are glass, render the real volume:
  - One fluid cuboid sized to fill height, with the top face at level and an animated fluid texture.
  - Fluid emissive or tint from the fluid definition.
  - Inset the fluid slightly from the glass to avoid z-fighting.
- Lerp the displayed level client-side so it stays smooth.
- Use a dynamic multiblock: any rectangular glass and iron frame from 3×3×3 to N, with capacity proportional to volume. Use dedicated valve blocks as ports, and make the valve emit the comparator signal.
- Keep output default-closed with a redstone gate.

## 6. Pumpjack-style oil pump (IE pump + Immersive Petroleum pumpjack)

**What IE does.** IE itself has only the fluid pump.
- It flood-fills up to 2048 flowing blocks, removing them and optionally replacing them with cobble.
- It treats a source block with 2 or more adjacent sources as infinite (1000 mB per 20 ticks).
- It costs 250 Flux per block, and +5 Flux to pressurize the output.
- It has a 4-bucket tank and redstone control, which a screwdriver inverts.

**Immersive Petroleum** (addon) adds the pumpjack. Its 1.16 source was read:
- **Reservoirs:** generated per chunk at a 0.5 chance per chunk. Each has a fluid type, a min–max size in mB, and a replenish rate.
- **Pumping:** 1024 Flux/t and 15 mB/t, split between two side ports.
- **Residual flow:** when the reservoir is empty, it keeps pumping a small residual amount, so a depleted well trickles forever. A 2025 release refills reservoirs below a configured threshold.
- **Pipe requirement:** optional. It needs a pipe column down to bedrock.
- **Detection:** reservoirs can be found with the core sample drill.
- **Walking beam animation:** a single clock, `t = 1.5 × activeTicks (+partialTicks while active)`.
  - Beam angle is 15°·sin(t/25), and the horsehead is parented to the beam.
  - The crank and counterweights rotate continuously at t/25.
  - The pitman arm and polished rod are re-aimed every frame with `atan2` between the crank pin and beam points. That is exact kinematics from one variable.

**Recommendations.**
- Use one phase clock and derive every part from it:
  - Beam = A·sin(φ).
  - Crank = φ.
  - Arms solved by `atan2`.
- Keep that clock on the client and sync only active/inactive.
- Have flow scale with remaining reservoir pressure, rather than flat 15 mB/t to empty, plus a small residual trickle.
- Add a stroke sound timed to the bottom of the cycle.

## 7. Diesel generator (+ refinery, fermenter, squeezer chain)

**What IE does.** A 3-wide, 5-long, 3-high engine multiblock.
- **Fuel:**
  - Tank holds 24 buckets, filled from two bottom-corner ports.
  - Fuel is a data recipe of the form fluid tag → `burnTime` (ticks per bucket).
  - It drains 10 ticks' worth at a time so fractional mB per tick work.
- **Output:**
  - Fixed 4096 Flux/t (high-voltage tier).
  - It runs only if at least one of 3 top plugs can accept energy, so fuel is never wasted. Energy is split among the plugs.
- **Redstone:** a control terminal disables it when powered. A screwdriver inverts this.
- **Animation:** the fan spins up from 0 to 18°/tick over 80 ticks and coasts down over 80 ticks.
- **Sound and smoke:** a looping sound plays at volume 0.5, and smoke rises from the exhaust every 2 ticks. IE also sells ear defenders for noisy machines.

**Key numbers.**
- **Fuels:**
  - Biodiesel: 250 t/bucket, so 4 mB/t and about 1.02 M Flux per bucket.
  - High-power biodiesel: 275 t/bucket.
  - Creosote: 20 t/bucket, which deliberately makes it a poor fuel.
- **Fuel chain:**
  - Squeezer: 1 seed → 120 mB plant oil for 6400 Flux.
  - Fermenter: 1 potato → 80 mB ethanol for 6400 Flux.
  - Refinery: 8 oil + 8 ethanol → 16 biodiesel, 80 Flux per operation, with a non-consumed saltpeter catalyst.
- **Return:** about 72 k Flux of input per bucket against 1.02 M out, roughly 14×. That is a farm-scale loop with a clear payoff.

**Recommendations.**
- Fuel table as data: ticks per bucket for diesel, kerosene and crude (crude is poor).
- Use output-gated burning and two-sided redstone.
- Animate a flywheel or rocker with spin-up and spin-down. Pitch the loop sound by the ramp and puff exhaust per cycle.
- Our chain: crude → refinery tower → diesel, with an optional bio route.

## 8. Machine status overlay

**What IE does.**
- **HUD overlay (`BlockOverlayUtils`):** while you look at a block, a tooltip-styled box (dark fill, orange border) is drawn just below the crosshair.
  - Blocks opt in with `getOverlayText(state, player, hit, holdingHammer)`. Each machine decides when to show text, for example tanks only when the player holds a fluid item, and some details only with the hammer.
  - It works on multiblocks (per position) and on carts.
  - Maps in item frames show the ore-vein markers.
  - Conveyors use translucent placement arrows.
- **Voltmeter:**
  - Right-click shows stored and max energy in chat.
  - Shift-clicking two connectors measures the % loss on the wire path.
  - Otherwise it reads the redstone level, per colour channel.
- **Manual:**
  - It renders multiblocks in 3D with layer slicing and a parts list.
  - It pulls *live config values* into its text (for example the diesel output), so the docs match the server.
- **Machine interface:** a block on the control panel turns conditions such as "75% filled" or "empty" into coloured redstone channels.

**Recommendations.**
- Build one `StatusOverlay` trait for machines that returns lines and gauges, filtered by held-tool context:
  - Wrench: I/O sides.
  - Gauge or meter tool: energy and pressure.
  - Bucket or flask: fluid.
- Draw it below the crosshair, and add a small bar for tanks and buffers.
- Use the same trait for vehicles.
- Generate the in-game guide numbers from live config.

---

## General IE design rules

- **Formation:** players build the structure from ordinary blocks, then hit the trigger block with a hammer.
  - The structure is checked against an `.nbt` template in any horizontal rotation, plus mirroring where allowed.
  - On success, the blocks become one formed machine.
  - Breaking any part disassembles the machine back into the template blocks, so players never lose materials.
- **Fixed I/O:** each port is a specific template position and face (fuel bottom-corners, power top, item out front, slag back). Ports are visually distinct, and output auto-ejects into the neighbour.
- **Redstone:** one control-panel block per machine. Its polarity is set per machine (enabled-by-default or disabled-by-default) and a screwdriver inverts it. The comparator and machine interface expose state.
- **Energy:**
  - Copper (low voltage): 2048 Flux/t per wire, 256 per connector, 16 blocks, loss 1.25%.
  - Electrum (medium voltage): 8192 / 1024 / 16 / 0.3%.
  - Steel (high voltage): 32768 / 4096 / 32 / 0.08%.
  - Connectors accept only their own voltage tier, and transformers bridge tiers.
  - A wire burns out if the connectors feeding it exceed its rate.
  - Capacitors: 100 k / 1 M / 4 M storage.
- **Feel:**
  - Machines pause rather than reset, and never waste fuel when output is blocked.
  - Every running machine has three tells: animation spin-up and spin-down, a loop sound, and smoke.
  - Long-term goals are visible (vein depletion, tank gauges).
  - All balance lives in data or config.
