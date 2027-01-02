#!/usr/bin/env python3
"""An empty weapon is refused, with the reason, before any action point is spent."""
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1] / "source/src"
combat = (root / "game/combat.c").read_text(encoding="utf-8")
ui = (root / "ui/intgame.c").read_text(encoding="utf-8")


def function(text, signature):
    start = text.index("\n" + signature + "\n{")
    return text[start:text.index("\n}", start) + 2] + "\n"


code = r"""
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#define OBJ_HANDLE_NULL 0
enum { HERO=1, ALLY, STRANGER, BOW=10, SWORD, RIFLE };
enum { OBJ_F_TYPE, OBJ_F_WEAPON_AMMO_CONSUMPTION, OBJ_TYPE_PC=20, OBJ_TYPE_NPC, WEAPON_SOUND_OUT_OF_AMMO=4 };
static int arrows, need=1, taken, sounds, hero_switches, npc_switches;
static bool skilled=true;
static int obj_field_int32_get(int64_t o,int f){return f==OBJ_F_WEAPON_AMMO_CONSUMPTION?need:o==HERO?OBJ_TYPE_PC:OBJ_TYPE_NPC;}
static int64_t critter_pc_leader_get(int64_t o){return o==ALLY?HERO:0;}
static int item_weapon_ammo_type(int64_t w){return w==SWORD || !w?10000:0;}
static int item_ammo_quantity_get(int64_t o,int t){assert(o && !t);return arrows;}
static bool item_ammo_transfer(int64_t o,int64_t to,int n,int t,int64_t a){(void)o;(void)to;(void)t;(void)a;arrows-=n;taken+=n;return true;}
static const char* ammunition_type_get_name(int t){assert(!t);return "Arrow";}
static bool modern_weapon_usable(int64_t a,int64_t w){(void)a;return w!=RIFLE || skilled;}
static bool intgame_firearms_requirement(int64_t a,int64_t w,char* t,size_t n){(void)a;if(w!=RIFLE)return false;snprintf(t,n,"Firearms 1/5 < 2/5");return true;}
static int sfx_item_sound(int64_t w,int64_t a,int64_t t,int s){assert(w==BOW && a && t==9 && s==WEAPON_SOUND_OUT_OF_AMMO);return 77;}
static void gsound_play_sfx_on_obj(int id,int n,int64_t o){assert(id==77 && n==1 && o);sounds++;}
static void ai_switch_weapon(int64_t o){assert(o==ALLY);npc_switches++;}
static void pc_switch_weapon(int64_t o,int64_t t){assert(o==HERO && t==9);hero_switches++;}
""" + function(combat, "bool combat_consume_ammo(int64_t weapon_obj, int64_t critter_obj, int cnt, bool destroy)") \
    + function(combat, "bool combat_has_ammo(int64_t weapon_obj, int64_t critter_obj, int* ammo_type, int* quantity, int* needed)") \
    + function(combat, "void combat_out_of_ammo(int64_t attacker_obj, int64_t weapon_obj, int64_t target_obj)") \
    + function(ui, "bool intgame_weapon_refused(int64_t actor, int64_t weapon, char* text, size_t capacity)") + r"""
static void check(int64_t actor,int64_t weapon,const char* expected)
{
    char text[256]="";
    bool refused=intgame_weapon_refused(actor,weapon,text,sizeof(text));
    assert(refused==(*expected!=0) && !strcmp(text,expected));
}
int main(void)
{
    /* The question takes nothing and always gives the answer of the real shot. */
    for(need=0;need<4;need++)for(int have=0;have<6;have++)for(int actor=HERO;actor<=STRANGER;actor++) {
        int type,quantity,needed;
        arrows=have;taken=0;
        bool ready=combat_has_ammo(BOW,actor,&type,&quantity,&needed);
        assert(!taken && arrows==have && ready==combat_consume_ammo(BOW,actor,1,false));
    }
    need=1;arrows=0;
    check(HERO,BOW,"Arrow: 0 < 1");check(ALLY,BOW,"Arrow: 0 < 1");
    check(STRANGER,BOW,""); /* Others never run out. */
    check(HERO,SWORD,"");check(HERO,0,"");
    arrows=1;check(HERO,BOW,"");need=2;check(HERO,BOW,"Arrow: 1 < 2");
    /* The missing skill comes first. */
    arrows=0;skilled=false;check(HERO,RIFLE,"Firearms 1/5 < 2/5");skilled=true;check(HERO,RIFLE,"Arrow: 0 < 2");
    /* The sound and the change of weapon are those of the original. */
    combat_out_of_ammo(HERO,BOW,9);assert(sounds==1 && hero_switches==1 && !npc_switches);
    combat_out_of_ammo(ALLY,BOW,9);assert(sounds==2 && hero_switches==1 && npc_switches==1);
    return 0;
}
"""
with tempfile.TemporaryDirectory(prefix="arcanum-empty-weapon-") as directory:
    path = Path(directory)
    (path / "test.c").write_text(code, encoding="utf-8")
    subprocess.run([*shlex.split(os.environ.get("CC", "cc")), "-std=c17", "-Wall", "-Wextra", "-Werror",
                    "test.c", "-o", "test"], cwd=path, check=True)
    subprocess.run([path / "test"], check=True)

# The order is refused before the attack begins, and the preview quotes no price for it.
order = ui[ui.index("if (anim == AG_ATTACK || anim == AG_ATTEMPT_ATTACK) {\n        goal_data"):]
refusal = order[order.index("if (intgame_weapon_refused("):]
assert refusal.index("combat_out_of_ammo(pc_obj, weapon_obj, td->obj);") < refusal.index("return;") < refusal.index("anim_goal_throw_dagger(")
preview = function(ui, "bool modern_combat_preview_at(ModernCombatPreview* p,int x,int y,int64_t target)")
blocked = preview[preview.index("if (intgame_weapon_refused("):]
assert blocked.index("p->skill_blocked = true;") < blocked.index("return true;") < blocked.index("p->reachable = ")
# Nor does the panel mark points that will not be spent.
panel = function((root / "ui/modern_combat.inc").read_text(encoding="utf-8"), "static void draw_tactical_bottom_content(int64_t actor,bool ready,SDL_FRect content)")
assert "bool preview=tactical_has_preview && tactical_preview.actor==actor && !tactical_preview.skill_blocked &&" in panel
print("PASS: empty weapons are refused with their reason and without a cost")
