#!/usr/bin/env python3
"""An item used from too far away is carried to its target instead of being spent."""
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1] / "source/src"
text = (root / "ui/item_ui.c").read_text(encoding="utf-8")
start = text.index("\nvoid item_ui_apply(TargetDescriptor* td)\n{")
apply = text[start:text.index("\n}", start) + 2]

code = r"""
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#define OBJ_HANDLE_NULL 0
enum { HERO=1, FRIEND, SALVE=10, SCROLL, WAND, BANDAGE };
enum { OBJ_F_TYPE, OBJ_F_GENERIC_FLAGS, OBJ_F_ITEM_SPELL_MANA_STORE, OBJ_F_ITEM_FLAGS, OBJ_F_ITEM_SPELL_1 };
enum { OBJ_TYPE_GENERIC=1, OGF_IS_LOCKPICK=1, SKILL_PICK_LOCKS=1, OIF_IS_MAGICAL=1, OIF_NO_RANGED_USE=2 };
enum { SDL_KMOD_LCTRL=1, SDL_KMOD_LSHIFT=2, SDL_KMOD_NUM=4 };
typedef struct { int64_t obj, loc; bool is_loc; } TargetDescriptor;
typedef struct { struct { int64_t obj; } source, target, item; int skill; } SkillInvocation;
static int64_t qword_6810D8;
static int distance, used, walked, closed, flags;
static int64_t combat_input_actor(void){return HERO;}
static bool combat_turn_based_is_active(void){return true;}
static bool combat_input_ready(int64_t o){return o==HERO;}
static bool critter_is_dead(int64_t o){(void)o;return false;}
static bool critter_is_unconscious(int64_t o){(void)o;return false;}
static int obj_field_int32_get(int64_t o,int f)
{
    return f==OBJ_F_TYPE?o==BANDAGE:f==OBJ_F_ITEM_SPELL_MANA_STORE?o==SALVE || o==WAND
        :f==OBJ_F_ITEM_FLAGS?(o==SCROLL || o==WAND?OIF_IS_MAGICAL:0)|flags:0;
}
static bool tig_kb_get_modifier(int m){return m==SDL_KMOD_NUM;}
static void skill_invocation_init(SkillInvocation* s){memset(s,0,sizeof(*s));}
#define sub_4440E0(o,i) ((i)->obj=(o))
static int64_t item_find_first_generic(int64_t o,int f){(void)o;(void)f;return 0;}
static void skill_pick_best_follower(SkillInvocation* s){(void)s;}
static void dialog_copy_npc_let_me_handle_msg(int64_t a,int64_t b,char* s){(void)a;(void)b;*s=0;}
static void dialog_ui_float_line(int64_t a,int64_t b,const char* s,int n){(void)a;(void)b;(void)s;(void)n;}
static bool anim_goal_use_item_on_obj_with_skill(int64_t a,int64_t b,int64_t c,int d,int e){(void)a;(void)b;(void)c;(void)d;(void)e;assert(0);return false;}
static void item_use_on_loc(int64_t a,int64_t b,int64_t c){(void)a;(void)b;(void)c;assert(0);}
static bool trap_is_trap_device(int64_t o){(void)o;return false;}
static bool anim_goal_use_item_on_loc(int64_t a,int64_t b,int64_t c,int d){(void)a;(void)b;(void)c;(void)d;return false;}
static bool anim_goal_throw_item(int64_t a,int64_t b,int64_t c){(void)a;(void)b;(void)c;return false;}
static int magictech_get_range(int s){(void)s;return 2;}
static int object_dist(int64_t a,int64_t b){assert(a==HERO && b);return b==HERO?0:distance;}
static void item_use_on_obj(int64_t a,int64_t i,int64_t t){assert(a==HERO && i && t);used++;}
static bool anim_goal_use_item_on_obj(int64_t a,int64_t t,int64_t i,unsigned f){assert(a==HERO && i && t && !f);walked++;return true;}
static void sub_436C80(void){}
static void sub_436C20(void){}
static bool get_always_run(int64_t o){(void)o;return false;}
static void item_ui_deactivate(void){closed++;}
""" + apply + r"""
static void on(int64_t item,int64_t target,int away,bool at_once)
{
    TargetDescriptor td={.obj=target};
    qword_6810D8=item;distance=away;used=walked=closed=0;
    item_ui_apply(&td);
    assert(used==at_once && walked==!at_once && closed==1);
}
int main(void)
{
    const int64_t spells[]={SALVE,SCROLL,WAND};
    for(int i=0;i<3;i++) {
        on(spells[i],HERO,0,true);
        on(spells[i],FRIEND,1,true);on(spells[i],FRIEND,2,true);
        /* Beyond its range the item would be gone without reaching anybody. */
        on(spells[i],FRIEND,3,false);on(spells[i],FRIEND,20,false);
    }
    /* An item without a spell has no range, and finds its own way. */
    on(BANDAGE,FRIEND,20,true);
    flags=OIF_NO_RANGED_USE;
    for(int i=0;i<3;i++)on(spells[i],FRIEND,1,false);
    on(BANDAGE,FRIEND,1,false);
    return 0;
}
"""
with tempfile.TemporaryDirectory(prefix="arcanum-item-reach-") as directory:
    path = Path(directory)
    (path / "test.c").write_text(code, encoding="utf-8")
    subprocess.run([*shlex.split(os.environ.get("CC", "cc")), "-std=c17", "-Wall", "-Wextra", "-Werror",
                    "test.c", "-o", "test"], cwd=path, check=True)
    subprocess.run([path / "test"], check=True)
print("PASS: items within reach are used at once, others are carried to their target")
