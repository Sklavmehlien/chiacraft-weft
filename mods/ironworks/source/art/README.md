# Ironworks art

How the mod's textures were made; the full inventory, statuses and code notes are in
`NOTES.md` beside this file.

- `batches/iw_*.tsv`: the generated block images (the `block-textures` skill, `blocks.py gen`), four
  32 px textures each.
- `item_jobs.json`: the item icons (`game-art`'s `art.py batch`).
- `iw_derive.py`: everything made in code from the base game's approved art or the generated tiles: metal
  blocks, ores, ingots, buckets, molten metals and oils, controller fronts (idle/formed/lit, toned to
  their walls), glow masks, every animated strip and `.anim`, stencils and molds, pipes, wires,
  axle, rail, chests, the state pictures.
- `iw_gui.py`: the gauges in the kit's bronze frame. `iw_entities.py`: the code models' skins
  (box unwraps at 2 texels a model pixel). `iw_render.py`, `anim_sheet.py`: review sheets.
- `build.sh`: cuts, derives and copies all of it into `assets/textures`. Paths in it point at a local art
  work folder; adjust them to run it elsewhere.
- `look.txt`: the in-game look script: a fresh world with every machine cold, lit and running, and the entities.
