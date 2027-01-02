#!/usr/bin/env python3
"""Potions, salves, scrolls and wands quote what using them on somebody takes."""
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1] / "source/src"
intgame = (root / "ui/intgame.c").read_text(encoding="utf-8")
combat = (root / "ui/modern_combat.inc").read_text(encoding="utf-8")
preview = intgame[intgame.index("bool modern_combat_preview_at(ModernCombatPreview* p"):]
start = preview.index("    } else if (intgame_mode_get() == INTGAME_MODE_ITEM) {")
item = preview[start:preview.index("    } else if (p->target && ((obj_type_is_critter", start)]

code = r"""
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
enum { INTGAME_MODE_MAIN, INTGAME_MODE_ITEM, INTGAME_MODE_SKILL };
enum { FRIEND=1, SALVE=10, SCROLL, BANDAGE, TRAP };
enum { OBJ_F_ITEM_FLAGS, OBJ_F_ITEM_SPELL_MANA_STORE, OBJ_F_ITEM_SPELL_1, OIF_IS_MAGICAL=1, OIF_NO_RANGED_USE=2 };
typedef struct { int64_t target, location; int kind, cost, range; bool reachable; } ModernCombatPreview;
static int mode, no_range;
static int64_t held;
static int intgame_mode_get(void){return mode;}
static int64_t item_ui_item(void){return held;}
static bool obj_type_is_critter(int t){return t==0;}
static bool trap_is_trap_device(int64_t i){return i==TRAP;}
static int obj_field_int32_get(int64_t i,int f)
{
    return f==OBJ_F_ITEM_FLAGS?(i==SCROLL?OIF_IS_MAGICAL:0)|no_range:f==OBJ_F_ITEM_SPELL_MANA_STORE?i==SALVE:7;
}
static int magictech_get_range(int s){assert(s==7);return 2;}
static int64_t location_dist(int64_t a,int64_t b){return b-a;}
static bool quote(ModernCombatPreview* p,int target_type,bool* walk)
{
    const int64_t from=100;
    bool needs_path=false;
    if (mode == INTGAME_MODE_MAIN) {
        return false;
""" + item + r"""    }
    *walk=needs_path;
    return true;
}
static void check(int64_t i,int away,bool walk)
{
    ModernCombatPreview p={.target=FRIEND,.location=100+away};bool path;
    held=i;assert(quote(&p,0,&path) && p.kind==3 && p.cost==4 && p.reachable && path==walk);
}
static void none(int64_t i,int64_t target,int type)
{
    ModernCombatPreview p={.target=target,.location=101};bool path;
    held=i;assert(!quote(&p,type,&path) && !p.kind && !p.cost);
}
int main(void)
{
    mode=INTGAME_MODE_ITEM;
    for(int64_t i=SALVE;i<=SCROLL;i++){check(i,0,false);check(i,2,false);check(i,3,true);}
    no_range=OIF_NO_RANGED_USE;check(SALVE,1,false);check(SALVE,2,true);no_range=0;
    /* No price is invented for what has its own rules. */
    none(BANDAGE,FRIEND,0);none(TRAP,FRIEND,0);none(0,FRIEND,0);none(SALVE,0,-1);none(SALVE,FRIEND,1);
    mode=INTGAME_MODE_SKILL;none(SALVE,FRIEND,0);
    return 0;
}
"""
with tempfile.TemporaryDirectory(prefix="arcanum-item-cost-") as directory:
    path = Path(directory)
    (path / "test.c").write_text(code, encoding="utf-8")
    subprocess.run([*shlex.split(os.environ.get("CC", "cc")), "-std=c17", "-Wall", "-Wextra", "-Werror",
                    "test.c", "-o", "test"], cwd=path, check=True)
    subprocess.run([path / "test"], check=True)

# The price relies on items out of reach being carried to their target.
assert "&& !too_far" in (root / "ui/item_ui.c").read_text(encoding="utf-8")
assert ":game_text(p->kind==3?item_name:spell_name(modern_spell_selected()));" in combat
print("PASS: items with a spell quote their points and the walk, others stay without a price")
