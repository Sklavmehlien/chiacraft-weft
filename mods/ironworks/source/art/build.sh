#!/bin/zsh
# Ironworks art: cut every batch, derive the rest, and copy it all into the worktree's mod.
set -e
H="$(cd "$(dirname "$0")" && pwd)"
MOD=/Users/ronald/Coding/chiacraft-weft/.claude/worktrees/ironworks-art-f64eb0/mods/ironworks/assets/textures
cd $H/notes/blocks
for b in batches/iw_*.tsv; do python3 blocks.py cut $b >/dev/null; python3 blocks.py preview $b >/dev/null; done
cd $H
rm -rf out && mkdir -p out/block out/item out/gui out/entity
# generated tiles that go into the game (an entry `name@-` stays out)
python3 - <<'PY'
import glob, os, shutil, sys
sys.path.insert(0, "notes/blocks")
import blocks
for b in sorted(glob.glob("notes/blocks/batches/iw_*.tsv")):
    for _, es in blocks.batch(os.path.abspath(b)):
        for e in es:
            if e and e["mod"] != "-":
                shutil.copy(f"notes/blocks/tiles/{e['name']}.png", f"out/block/{e['name']}.png")
PY
python3 iw_derive.py metals >/dev/null
python3 iw_derive.py fluids >/dev/null
python3 iw_derive.py fronts >/dev/null
python3 iw_derive.py masks >/dev/null
python3 iw_derive.py pipes >/dev/null
python3 iw_derive.py anims >/dev/null
python3 iw_derive.py flicker >/dev/null
python3 iw_derive.py states >/dev/null
# item sprites: art.py's cleaned cut (NAME_px.png), not the raw one
mkdir -p items/cut && for f in items/run/*_px.png(N); do n=$(basename $f _px.png); case $n in *_raw) ;; *) cp $f items/cut/$n.png;; esac; done
[ -e items/cut/stencil_blank.png ] && python3 iw_derive.py stencils items/cut >/dev/null
[ -d items/cut ] && for f in items/cut/*.png; do n=$(basename $f); case $n in *_blank.png|iron_*) ;; *) cp $f out/item/$n;; esac; done
python3 iw_gui.py >/dev/null
# the mod list's icon: the lit blast furnace, 2x
python3 -c "from PIL import Image; Image.open('out/block/blast_furnace_front_lit.png').crop((0,0,32,32)).resize((64,64),Image.NEAREST).save('out/gui/icon.png')"
python3 iw_entities.py >/dev/null
for k in block item gui entity; do cp out/$k/* $MOD/$k/; done
echo "built: $(ls out/block | wc -l) block, $(ls out/item | wc -l) item, $(ls out/gui | wc -l) gui, $(ls out/entity | wc -l) entity files"
