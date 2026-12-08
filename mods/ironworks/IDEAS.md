# Ironworks: 100 Ideas (1850-1960)

Ideas for the steam, early electricity, rail, oil, diesel and early plastics ages, built on what
Ironworks already has.

**Tags**
- `[now]`: doable with today's SDK. That means blocks, items, menus, recipes and recipe kinds,
  components on block entities, the energy network (`insert_energy` / `extract_energy`), world
  liquids (`r.liquid`, `liquid_reaction`), moving structures (`lift`, `body_go`, `put_down`,
  `set_structure_block`, the on-moving-body cell hook used for drills), signals and comparator
  reads, particles, sounds, gizmos, HUD elements, sky layers, scatter and decorate worldgen, and
  entities with models.
- `[engine]`: needs a new engine feature. Typical gaps are rotating moving structures, curved or
  path-following movement, dynamic light from moving things, rope or cable rendering between
  points, per-region fog or tint, and camera shake.
- `[big]`: a multi-week system, even if most of it is mod-side.

---

## 1. Metallurgy and materials

1. **Bessemer Pear** `[now]`: A tilting converter vessel that blasts air through molten pig iron and throws a roaring fountain of orange sparks for 30 seconds, then tips to pour steel. *Ties in:* it takes liquid iron from the blast furnace drain through metal channels and pours into the existing pouring spout, so it is a faster and riskier path to steel than the blast furnace alone.
2. **Puddling Hearth** `[now]`: An early wrought-iron furnace where you stir a glowing pool with a long rake item. The pool visibly thickens as it works, and it rewards timing with better yield. *Ties in:* it uses coke oven coke as fuel and produces wrought iron bars that the steam press shapes into rivets and chain links.
3. **Crucible Rack** `[now]`: Clay crucibles that you fill with metal bits, bake inside the foundry pool, and then pour by hand for small, precise batches. *Ties in:* it gives the foundry an early-game use before channels, and the crucible fill level shows on its model.
4. **Tool Steel Alloys** `[now]`: New foundry alloys: tungsten steel, manganese steel and chrome-nickel ("stainless"), each with its own melting temperature and molten color. *Ties in:* the foundry alloy table and melting temperatures already exist, so only the arc furnace's heat can reach the tungsten tier.
5. **Slag Wool and Slag Cement** `[now]`: Spin blast-furnace slag into insulating wool, or grind it into cement for reinforced concrete. *Ties in:* slag is currently a waste product. Insulation lowers the boiler's and foundry's fuel burn when you wrap their walls.
6. **Reinforced Concrete Pour** `[now]`: Wet concrete is a world liquid you pour into rebar-framed forms. It sets over a few minutes, darkening from wet grey to pale stone, into blast-proof blocks. *Ties in:* it uses steam-press rods as rebar and slag cement from #5, and it gives the factory a building material with real tiers.
7. **Quench Tank** `[now]`: A water trough beside the casting table. Dunking a hot cast in it raises a hiss and a column of steam, hardens the part (a quality bonus), and slowly heats the water. *Ties in:* it sits after the casting table. The hot water can feed a boiler to pre-heat it.
8. **Rolling Mill Stand** `[now]`: Paired steam-driven rollers pass a glowing billet back and forth, and it visibly lengthens on the run-out table until it becomes rail, I-beam or sheet. *Ties in:* it is driven by steam pipes, takes billets from the casting table, and makes the beams and rails used by #51 and #44.
9. **Aluminium by Electrolysis** `[now]`: A row of carbon-lined pots fed bauxite and a huge current, glowing faintly and fuming. It is the first metal that needs electricity rather than fire. *Ties in:* it drains heavily from the wire network, so it is a reason to upgrade to silver wire and the power plant. Aluminium is used in light vehicle frames.
10. **Metallurgist's Assay Kit** `[now]`: A handheld kit that reads an ingot's purity and carbon content as a tooltip and a short gizmo bar chart. Purer metal grants small bonuses down the chain. *Ties in:* it gives a quality value to blast furnace and Bessemer output, which the casting table and press carry through.

## 2. Power generation

11. **Beam Engine House** `[now]`: A tall multiblock whose giant rocking beam rises and falls above the roof, pumping water out of mines or driving a flywheel generator. *Ties in:* it runs on the existing boiler's steam, and its animated beam is a landmark for the early steam era.
12. **Compound Steam Engine** `[now]`: A larger multiblock upgrade of the steam engine with high- and low-pressure cylinders. Pistons visibly pump in sequence and exhaust puffs leave the stack in rhythm. *Ties in:* it reuses boiler steam at twice the efficiency, so it is a direct upgrade path from the current steam engine.
13. **Steam Turbine Hall** `[now]`: A long casing with an emissive spinning-rotor window. It spins up slowly with a rising whine, and only reaches full output after a minute of steady steam. *Ties in:* it eats steam from a tall boiler with 6 to 8 layers, which makes the boiler's layer system matter at the late game.
14. **Diesel Generator Set** `[now]`: A compact engine block with a shaking hood, a soot-puffing exhaust and a cylinder-beat sound that changes with load. *Ties in:* it burns diesel from the refinery (#33), and it is the first generator you can place anywhere without water or a boiler.
15. **Gas Engine on Town Gas** `[now]`: Burns the coal gas collected from the coke oven and makes a soft hissing glow at its intake. *Ties in:* it gives the coke oven a third output (gas) alongside coke and creosote, and pipes the gas to the engine.
16. **Hydro Dam Penstock** `[big]`: A multiblock gate set into a dam wall. Opening it drains the reservoir through a turbine pit with a visible rush of water and spray. *Ties in:* it is the late-game form of the water turbine, and output scales with the height of real water source blocks behind it.
17. **Thermopile Stack** `[now]`: Stacked metal junction plates placed between a hot block (lava, molten foundry wall) and a cold one (water, ice) make a trickle of power. *Ties in:* it gives a use for foundry wall heat and mixes copper with rose gold from the existing alloys.
18. **Windpump Tower** `[now]`: A lattice steel tower with a many-bladed wheel that pumps water up into a tank or turns a small dynamo. Its output varies with height and weather. *Ties in:* it fills boilers in dry places where there are no water source blocks, and is built from steam-press rods.
19. **Steam Accumulator Drum** `[now]`: A big insulated drum that stores surplus steam and releases it when demand spikes. Its pressure gauge needle swings on the model. *Ties in:* it sits on the steam pipe network between the boiler and its consumers, so the boiler can idle while the drum covers bursts.
20. **Mercury Arc Rectifier** `[now]`: A glass bulb with an eerie blue-violet glow and crawling arcs that converts rough generator power into "clean" power with a small efficiency bonus. *Ties in:* it sits between generators and the arc furnace, and the glow is an emissive animated texture.

## 3. Power transport and storage

21. **Pylon Line** `[engine]`: Steel lattice pylons carry heavy cables between towers over long spans, with visible sagging catenary wires. *Ties in:* it is the long-range upgrade of the copper, gold and silver wire tiers, and it needs rope or cable rendering between points.
22. **Ceramic Insulator Strings** `[now]`: Glazed insulators fired in the coke oven raise a wire's tier ceiling by one step and stop a wire from shocking anyone who touches it in rain. *Ties in:* it adds to the "weakest wire" rule, and the insulator is a new cheap upgrade path.
23. **Substation Yard** `[now]`: A fenced multiblock of transformer tanks and buzzing busbars that lets two wire networks of different tiers trade power with a loss. *Ties in:* it solves the weakest-wire limit without rewiring everything, and its hum and occasional blue sparks give it a visible presence.
24. **Lead-Acid Battery Room** `[now]`: Racks of glass jars whose acid level and bubbles show the charge, with a slight fume when charging fast. *Ties in:* it stores energy-network power and needs sulfuric acid from #36, so it ties chemistry to power.
25. **Flywheel Bank** `[now]`: A massive spinning iron wheel in a pit that stores power as rotation. You can see and hear it spin down when it discharges. *Ties in:* it pairs with the steam press, which draws a spike of power on every stroke.
26. **Knife Switch Panel** `[now]`: A wall-mounted marble board with big levers that cut or join cable runs. Throwing one makes a satisfying spark. *Ties in:* it is a signal-controllable gate on the existing cable network, so you can isolate the arc furnace safely.
27. **Fuse Box and Overload** `[now]`: When a network draws more than its weakest wire allows, the cheapest fuse blows with a pop and a puff of smoke instead of the wire silently capping. *Ties in:* it turns the existing weakest-wire rule into a visible and fixable event.
28. **Ammeter and Volt Dial** `[now]`: Gauge blocks with animated needles that show flow and network load. A comparator can read them. *Ties in:* the needles read the energy network, and the comparator output allows automation such as starting the diesel set when the load is high.
29. **Underground Cable Duct** `[now]`: Tarred, creosote-treated conduit that carries silver-tier power through dirt and water with no loss to weather. *Ties in:* it uses creosote like treated planks do, and gives a tidy way to run power under rails.
30. **Overhead Trolley Wire** `[engine]`: An electrified wire hung above a track or road that powers trams and electric locomotives beneath it, with spark flashes at the contact pole. *Ties in:* it feeds the rail system (#51-60) from the cable network, and needs wire rendering between posts.

## 4. Oil and chemistry

31. **Crude Seep and Oil Pools** `[now]`: Black, glossy crude oil as a world liquid in shallow surface seeps and deep underground pockets that bubble and give off haze. *Ties in:* the engine's liquid builder already supports this. It is the raw input for the whole oil branch.
32. **Nodding Rig** `[now]`: A walking-beam oil pump whose horse-head bobs endlessly over a well and fills a tank. It slows down as the pocket empties. *Ties in:* it is driven by steam pipes or electricity, and pairs visually with the beam engine (#11).
33. **Fractioning Column** `[big]`: A tall riveted tower multiblock with visible tiered take-off pipes for gas, naphtha, kerosene, diesel and tar. The heat shimmers and a flare burns at the top. *Ties in:* the boiler supplies the heat, and its outputs feed the diesel set, the plastics chain and road tar.
34. **Gas Flare Stack** `[now]`: Burns off surplus gas in a tall roaring flame that lights the night. You can upgrade it to capture the gas instead. *Ties in:* it is a release valve for the fractioning column and coke oven gas, and a strong emissive and particle landmark.
35. **Tar Distillery** `[now]`: Boils creosote and coal tar into pitch, naphthalene and phenol, with a dripping copper condenser coil. *Ties in:* it finally gives the coke oven's creosote a chemistry branch beyond power and treated wood.
36. **Lead Chamber Works** `[now]`: A sulfur burner and a lead-lined chamber that drip sulfuric acid into a collection pan, with yellow-green fumes. *Ties in:* the acid feeds batteries (#24), ore leaching (#66) and the Bakelite press (#38).
37. **Ammonia Synthesis Loop** `[big]`: A high-pressure reactor loop that ticks and groans as it combines nitrogen and coke gas into ammonia, then fertilizer and explosives. *Ties in:* it needs steel from the arc furnace for its pressure vessels and makes blasting powder for mining (#62).
38. **Bakelite Press** `[now]`: A heated mold press that cures phenol resin into brown plastic parts: insulated handles, casings and switch housings. *Ties in:* it reuses the steam press's mold system with new resin molds, and it is the first plastic and a gate for the late-era circuits.
39. **Vulcanizing Kettle** `[now]`: Cooks rubber sap with sulfur into vulcanized rubber for belts, tires and cable sheathing, and steams while it works. *Ties in:* the rubber upgrades conveyor belts to a faster tier and insulates wires (#22).
40. **Celluloid and Nylon Spinner** `[now]`: A late-era chemical bath and spinneret that pulls glossy synthetic fiber from a vat into spools. *Ties in:* it takes naphtha from the fractioning column, and makes parachute cloth, rope and the hard-hat liner (#78).

## 5. Logistics and automation

41. **Bucket Chain Elevator** `[now]`: A vertical chain of iron buckets that lifts items or loose ore up a shaft, with the buckets visibly looping. *Ties in:* it is a vertical partner to the existing conveyor belts and extractors.
42. **Pneumatic Tube Post** `[now]`: Brass tubes that whoosh capsules of items across the factory. You see the capsule flash past glass sections. *Ties in:* it is driven by steam pressure from the steam pipe network, and offers fast and precise routing compared with belts.
43. **Belt Sorting Gate** `[now]`: A flap gate over a conveyor that kicks matching items onto a side belt with a clack, and is set by a sample item in a slot. *Ties in:* it upgrades the existing conveyor and extractor pair into real sorting lines.
44. **Gantry Crane** `[now]`: A rail-mounted overhead crane that moves along I-beams and lowers a hook to lift a block structure and set it down elsewhere. *Ties in:* it uses moving structures directly with `lift` and `body_go`, which is the same machinery as the construction animation.
45. **Electric Hoist and Lift Cage** `[now]`: A cage elevator in a shaft with a winding drum at the top, with call buttons per floor and the cable visibly paying out. *Ties in:* it is a straight vertical moving structure, it draws from the cable network, and it serves the deep mine (#61).
46. **Cam Timer Drum** `[now]`: A rotating drum with pins that you set in a grid menu and that sends signals in a repeating pattern. It is early automation without any circuits. *Ties in:* it sequences the steam press, Bessemer tilt and sorting gates through the signal system.
47. **Relay Logic Cabinet** `[now]`: A cabinet of clicking electromechanical relays that does AND, OR, NOT and latch on signal inputs, and the clicking is audible. *Ties in:* it is a step up from the cam timer, powered by the cable network.
48. **Punch Card Reader** `[now]`: A machine that reads stacks of punched cards (made on a card punch) to set recipes or routing for a line, with cards feeding through visibly. *Ties in:* it automates the steam press mold choice and the casting table stencil, which is an early taste of programmable automation.
49. **Robotic Pouring Arm** `[now]`: A jointed arm that swings a ladle from the foundry pool to a row of casting tables in a fixed loop. *Ties in:* it automates the existing pouring spout and casting table. The arm animates as a block model.
50. **Silo and Hopper Car Loader** `[now]`: A tall silo of bulk ore or coal with a chute that fills hopper wagons parked beneath it with a dusty cascade. *Ties in:* it bridges conveyor belts to the rail system and stockpiles coke oven input.

## 6. Rail and vehicles

51. **Iron Strap Track and Steel Rail** `[now]`: Two rail tiers. Cheap strap-iron track is slow and rattly, while rolled steel rail (#8) is fast and smooth. Both come in straight segments with ballast and sleepers. *Ties in:* the rails come from the rolling mill and steam press, and they are the foundation for every train idea.
52. **Block-Train Locomotive** `[big]`: A steam locomotive built from blocks on a chassis that runs as a moving structure along rails, with a chuffing stack and rod animation. Wagons follow behind. *Ties in:* it is the core payoff of `lift` and `body_go` plus boiler parts. Straight runs work today, while curves need path-following movement from the engine.
53. **Curve and Switch Points** `[engine]`: Curved rail pieces and lever-thrown points that send a train down a branch. *Ties in:* it needs moving structures to follow a curved path and rotate, which the engine does not do today.
54. **Turntable Pit** `[engine]`: A circular pit that rotates the locomotive standing on it to face a new track, with a grinding sound. *Ties in:* it needs rotation of moving structures. It is a showpiece for a rail yard.
55. **Semaphore Signal Arm** `[now]`: A signal post whose arm visibly drops to clear and raises to stop, controlled by track sensors or levers. *Ties in:* it uses the signal system, and trains read it to stop before an occupied block.
56. **Diesel Switcher** `[big]`: A small diesel locomotive that starts instantly, needs no water and is ideal for yard work. Its exhaust puffs harder under load. *Ties in:* it burns refinery diesel (#33) and replaces the steam locomotive's water stops.
57. **Handcar** `[now]`: A two-person pump trolley that you see bobbing as you ride along the rail. It is the first rail vehicle and needs no fuel. *Ties in:* it is a single small moving structure on straight rail, which is perfect for testing the rail system cheaply.
58. **Steam Traction Engine** `[now]`: A slow, heavy road steamer that tows wagons off-rail, belches smoke and can drive a belt to power machines in the field. *Ties in:* it uses the helm control from the treated boat on land, and fills from steam canisters like the steam boat engine.
59. **Paddle Steamer Upgrade** `[now]`: A sidewheel engine for the treated boat with visibly turning paddle wheels and spray. *Ties in:* it is a direct upgrade to the existing boat engines, and is faster than the coal and steam boat engines.
60. **Dirigible Gondola** `[big]`: A gas-filled envelope over a deck of blocks that drifts slowly through the air, with propellers driven by a small engine. *Ties in:* it extends the boat's moving deck idea into the air, and needs hydrogen from water electrolysis, run on the same high-current line as the aluminium pots (#9).

## 7. Mining and world

61. **Headframe and Shaft** `[now]`: A tall steel headframe with a winding wheel over a mine shaft. The cage drops to set depths and returns with ore carts. *Ties in:* it uses the lift cage (#45) and the beam engine for drainage, and it is a big visual centerpiece.
62. **Blasting Charges** `[now]`: Placeable charges wired to a plunger detonator that clear a sphere of rock with a booming flash and a lot of dust. *Ties in:* the engine's `fill_sphere` supports this, and the powder comes from the ammonia loop (#37).
63. **Tunnel Boring Head** `[now]`: A rotating cutter on a moving structure that grinds forward block by block, spitting rubble onto a trailing conveyor. *Ties in:* it uses the engine's on-moving-body cell hook (the same one a drill uses) and is powered through steam or cable.
64. **Steam Shovel** `[engine]`: A tracked excavator whose bucket arm swings and digs a trench with dirt spilling. *Ties in:* it needs rotating moving parts for the swinging arm, and runs on boiler steam.
65. **Ore Stamp Mill** `[now]`: A row of heavy iron stamps hammering in sequence, crushing ore into gravel that doubles the yield. The thudding rhythm shakes the dust. *Ties in:* its gravel feeds the blast furnace and foundry, and it is a strong early ore-doubling step.
66. **Leach Vat** `[now]`: An open vat of acid that slowly turns crushed copper and silver gravel into blue and grey solution, which is then plated back out as pure metal. *Ties in:* it takes sulfuric acid (#36) and the existing copper and silver ores, and gives a bonus yield over smelting.
67. **Froth Flotation Cell** `[now]`: A bubbling tank where ore floats up in a grey froth that is skimmed off by rotating paddles. *Ties in:* it is a third ore-processing step after the stamp mill. Its output has a rare chance of silver from copper.
68. **Coal Seam Worldgen** `[now]`: Thick horizontal coal and lignite seams that run for many chunks at fixed depths, so they reward planned tunnel mines. *Ties in:* they feed the coke oven at scale, and the shape is a scatter or decorate worldgen rule.
69. **Mine Damp Gas** `[now]`: Pockets of firedamp in deep coal seams that ignite near open flames, so you need a safety lamp (#77) and ventilation fans. *Ties in:* it raises the stakes of deep mining and makes the fans (powered by cable) worth building.
70. **Bauxite, Tungsten and Sulfur Deposits** `[now]`: New ores placed by worldgen: bauxite in warm red soils, wolframite in mountain veins, and sulfur crusts around hot springs. *Ties in:* they feed aluminium (#9), tungsten steel (#4) and acid (#36) through the existing ore registration path.

## 8. Tools, weapons and armor

71. **Rivet Gun** `[now]`: A pneumatic gun that fires hot rivets to fasten steel plates as a building block, with a loud rattle and spark puffs. *Ties in:* it fills from steam canisters like the steam fist, and uses the press's rivets.
72. **Pneumatic Jackhammer** `[now]`: A hand tool that chews through stone fast but shakes the view and runs off compressed air. *Ties in:* it charges at the boiler like the steam fist. The view shake needs engine camera shake to land fully.
73. **Oxy-Acetylene Torch** `[now]`: Cuts through metal blocks with a bright blue flame and a spray of molten sparks, and can also weld two pieces together. *Ties in:* it uses calcium carbide made in the arc furnace as fuel.
74. **Lever Rifle and Shell Press** `[now]`: A lever-action rifle with brass cartridges made on a shell press. Shells come in lead, steel and incendiary types. *Ties in:* it reuses the steam press molds for cases, and the lead comes from the foundry.
75. **Steam Fist Mk II** `[now]`: An upgraded steam fist with a charged slam that knocks back everything in a cone and leaves a steam cloud. *Ties in:* it is a direct upgrade to the existing steam fist, charged at the boiler slot.
76. **Diving Helmet Rig** `[now]`: A brass helmet with an air hose fed from a hand pump or compressor on the boat deck, which lets you work underwater for long periods. *Ties in:* it pairs with the treated boat and the dam projects, and the hose length limits range.
77. **Safety Lamp** `[now]`: A caged flame lamp whose flame turns blue and tall near firedamp (#69), so it acts as a gas detector you hold. *Ties in:* it is the counter to mine damp, and is cheap to craft from iron and glass.
78. **Hard Hat and Work Coat** `[now]`: Protective gear that reduces falling-block damage, molten splash burns and fumes. *Ties in:* it matters around the foundry pool and the leach vat, and uses nylon (#40) and Bakelite (#38).
79. **Arc-Lamp Searchlight** `[engine]`: A tripod lamp with a carbon arc that throws a long beam you can aim at the night sky or into a mine. *Ties in:* it runs on cable power, and needs dynamic directional light from the engine for the beam.
80. **Flame Projector** `[now]`: A backpack tank of naphtha that throws a short gout of fire, sets blocks alight and clears vines. *Ties in:* the fuel comes from the fractioning column, and the tank refills from a tank block.

## 9. Quality of life and visuals

81. **Engineer's Manual** `[now]`: An in-game illustrated book that shows each multiblock layer by layer and opens a phantom preview straight into the blueprint book. *Ties in:* it extends the existing blueprint book and phantom previews.
82. **Pressure Gauges Everywhere** `[now]`: Small dial blocks that clip onto pipes, tanks and boilers to show fill and pressure with a needle. *Ties in:* they read steam and liquid tanks through the existing components and give comparator output.
83. **Smoke Stacks** `[now]`: Placeable brick chimneys that collect smoke from nearby fireboxes and send it high into the sky as thick plumes. *Ties in:* they decorate the coke oven, boiler and blast furnace, which can route their smoke through a stack for a small efficiency bonus.
84. **Factory Whistle** `[now]`: A steam whistle that sounds on a signal or at dawn and dusk and is heard across a wide area. *Ties in:* it runs on boiler steam, and pairs with the cam timer (#46) as a shift clock.
85. **Heat Haze and Glow Pass** `[engine]`: A screen-space shimmer above hot blocks (the foundry pool, the furnace mouth, flare stacks) and a soft bloom on emissive glow. *Ties in:* it raises the look of every hot machine already in the mod, and needs a new post-process shader hook.
86. **Industrial Smog Sky** `[engine]`: Heavy industry slowly tints the local sky brown-yellow and dims the sun until scrubbers or tall stacks clean it. *Ties in:* sky layers exist today but are global, so a per-region tint or fog needs engine support. It adds consequence to coal burning.
87. **Machine Status Overlay** `[now]`: Looking at a machine while holding the forge hammer shows a clean gizmo card with its status, input and output rates and why it is idle. *Ties in:* it builds on `status_line` in `multiblock.rs` and the client gizmo drawing.
88. **Pipe and Cable Painter** `[now]`: A brush that tints pipes and cables a color so that parallel runs do not join and you can read the plant at a glance. *Ties in:* it extends the steam pipe and cable lane logic in `cable.rs` with a color property.
89. **Glass Liquid Tanks** `[now]`: Multiblock tanks with glass walls that show the liquid level rising and falling as an animated fill model. *Ties in:* they store creosote, crude, diesel and acid (everything except molten metal), which is a must-have for the oil branch.
90. **Rust and Weathering** `[now]`: Iron blocks exposed to rain slowly gain rust stages unless painted or oiled, and you can scrape them back. *Ties in:* it is a creosote or oil sink and a decorative choice for builders.

## 10. Progression and worldgen

91. **Abandoned Ironworks Ruins** `[now]`: Worldgen ruins of an old furnace yard with broken bricks, a rusted chest with blueprint pages and a half-built coke oven. *Ties in:* they seed early progression through blueprint book pages and starter bricks, using structure placement.
92. **Railway Survey Stakes** `[now]`: A tool that marks a planned route with flagged stakes and a ghost line, then tallies the rail, ballast and sleepers needed. *Ties in:* it reuses the blueprint book's phantom preview for a linear build.
93. **Patent Office** `[now]`: A research desk where you submit samples of new materials (first steel, first Bakelite) to unlock blueprint pages for the next era. *Ties in:* it gates the era progression through items you have already made, without a separate research currency.
94. **Era Milestones** `[now]`: Five eras (Steam, Iron and Rail, Electric, Oil, Plastics) shown as a progress poster in the manual, each unlocked by building its signature machine. *Ties in:* it gives structure to the existing content, which already spans steam and early electric.
95. **Boomtown Worldgen** `[big]`: Rare worldgen settlements built around an oil seep or coal seam, with a derelict rig, a water tower and a rail stub. *Ties in:* they point players at oil (#31) and coal (#68), and give a starting rail line.
96. **Company Store Trader** `[now]`: A village trader who buys coke, steel and refined fuel and sells rare blueprints and spare parts. *Ties in:* it gives surplus industrial output an outlet, through entities with trade menus.
97. **Ore Core Sampler** `[now]`: A drill rig you place that bores a column and reports the ores and liquids below in a stratigraphy chart. *Ties in:* it tells you where to sink a headframe (#61) or rig (#32), and reads the worldgen of #68 and #70.
98. **Contract Board** `[now]`: A notice board that posts delivery contracts ("200 steel rail to the station") and pays out in rare parts. *Ties in:* it pushes players to scale up lines they already built, using a menu and a timer.
99. **Machine Wear and Overhaul** `[now]`: Machines slowly lose efficiency and shed sparks and squeals until serviced with grease and spare parts from the press. *Ties in:* it adds a gentle maintenance loop and a steady demand for pressed gears and rods.
100. **Grand Exhibition Hall** `[big]`: An endgame multiblock where you display one of each era's machines and parts. Completing it triggers a fireworks and whistle celebration and unlocks a golden forge hammer. *Ties in:* it is a capstone that ties every branch together, and builds on the construction animation for its formation.

---

## Top 10 to build next

Ordered by fun for the effort.

1. **#1 Bessemer Pear**: a spark fountain and a tilting pour made from parts that already exist (drain, channel, spout). It has a huge spectacle for little new code.
2. **#31 Crude Seep and Oil Pools**: the liquid builder already does this. It opens the whole oil era for an afternoon of work.
3. **#62 Blasting Charges**: `fill_sphere` plus a boom and dust. It is instantly fun and cheap.
4. **#44 Gantry Crane**: moving structures and `body_go` already power the construction animation, so this is a reuse with a big wow.
5. **#57 Handcar**: the smallest possible rail vehicle. It proves out rails on straight moving structures before trains.
6. **#89 Glass Liquid Tanks**: visible rising fluid. Every oil and chemistry idea needs them anyway.
7. **#32 Nodding Rig**: an endlessly bobbing animated landmark that turns oil seeps into a resource.
8. **#14 Diesel Generator Set**: a placeable-anywhere generator with a shaking hood. It gives the refinery a payoff.
9. **#65 Ore Stamp Mill**: rhythmic thudding stamps plus ore doubling, which is satisfying and economically meaningful.
10. **#87 Machine Status Overlay**: small effort, built on `status_line` and gizmos. It makes every existing machine easier to understand.
