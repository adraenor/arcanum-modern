#!/usr/bin/env python3
"""Select an opponent in the initiative bar, then act on exactly that opponent."""
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
ui = root / "source/src/ui"
module = (ui / "modern_portrait_target.inc").read_text(encoding="utf-8")
combat = (ui / "modern_combat.inc").read_text(encoding="utf-8")
main = (ui / "modern_ui.c").read_text(encoding="utf-8")


def function(source, signature):
    start = source.index(signature + "\n{")
    return source[start:source.index("\n}", start) + 2] + "\n"


# Run the real portrait click, HUD test and world-click lines around the module.
click = combat[combat.index("    if(action>=1200 && action<1328){"):]
click = click[:click.index("\n    }\n") + 7]
over = main[main.index("        bool over=menu || journal ||"):]
over = over[:over.index("        if(event->button.down && over)")]
tick = function(combat, "static void tactical_tick(void)")
assert "portrait_target_clear();" in tick[:tick.index("enabled=true;")]
assert tick.index("tactical_actor=actor;") < tick.index("tactical_camera_tick();") < tick.index("portrait_target_sync();")
preview = tick[tick.index("(gamepad.active?"):]
preview = preview[:preview.index(";")]
draw = function(combat, "static void draw_tactical_preview(void)")
intgame = (ui / "intgame.c").read_text(encoding="utf-8")
for name in ("void sub_551910(TigMessage* msg)", "void sub_553A70(TigMessage* msg)"):
    hover = function(intgame, name)
    assert hover.index("td.obj = chosen;") < hover.index("sub_57CCF0(") < hover.index("object_hover_obj_set(td.obj);")
assert draw.index("draw_portrait_target();") < draw.index("if(!tactical_has_preview")

code = r"""
#include <assert.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
typedef struct { int x,y,width,height; } TigRect;
typedef struct { float x,y; } SDL_FPoint;
typedef struct { unsigned char r,g,b,a; } SDL_Color;
typedef struct { int value; } ObjectID;
typedef struct { int64_t obj,loc; bool is_loc; } TargetDescriptor;
typedef struct { int64_t target; } ModernCombatPreview;
typedef struct { struct { bool down; int button; } button; } SDL_Event;
enum { OBJ_HANDLE_NULL, HERO, ALLY, WOLF, BANDIT, GUARD, COUNT };
enum { OBJ_F_TYPE, OBJ_F_LOCATION, OBJ_F_OFFSET_X, OBJ_F_OFFSET_Y, OBJ_TYPE_PC=15, OBJ_TYPE_NPC=16 };
enum { INTGAME_MODE_MAIN, INTGAME_MODE_SPELL, INTGAME_MODE_SKILL, INTGAME_MODE_ITEM, INTGAME_MODE_DIALOG };
enum { SDL_BUTTON_LEFT=1, SDL_BUTTON_MIDDLE, SDL_BUTTON_RIGHT };
typedef struct { bool invalid,dead,hidden,surrendered,attacks,grudge; int64_t leader; int id; } Actor;
static Actor a[COUNT];
static struct { bool active; } gamepad;
static struct { bool moving; } tactical_camera;
static bool turns=true,ready=true,menu_open,hud=true,hud_hidden,has_drawn;
static int panel_open,mode,orders,focused,shared,rings,outlines,logs;
static int64_t input=HERO,tactical_actor=HERO,tactical_pressed_actor=HERO,ordered,silhouette;
static bool tactical_has_preview; static unsigned tactical_preview_time;
static float mouse_x,mouse_y,canvas_w=800,canvas_h=600; static void* renderer;
static bool obj_handle_is_valid(int64_t o){return o>0 && o<COUNT && !a[o].invalid;}
static int obj_field_int32_get(int64_t o,int f){assert(obj_handle_is_valid(o));return f==OBJ_F_TYPE?(o==HERO?OBJ_TYPE_PC:OBJ_TYPE_NPC):0;}
static int64_t obj_field_int64_get(int64_t o,int f){assert(obj_handle_is_valid(o) && f==OBJ_F_LOCATION);return o;}
static ObjectID obj_get_id(int64_t o){return (ObjectID){a[o].id};}
static bool objid_is_equal(ObjectID x,ObjectID y){return x.value==y.value;}
static bool critter_is_dead(int64_t o){return a[o].dead;}
static int64_t critter_pc_leader_get(int64_t o){return a[o].leader;}
static bool player_is_local_pc_obj(int64_t o){return o==HERO;}
static int64_t player_get_local_pc_obj(void){return HERO;}
static bool ai_surrendered(int64_t o,int64_t* s){assert(!s);return a[o].surrendered;}
static bool combat_attacks_party(int64_t o,int64_t who){assert(who==input);return a[o].attacks;}
static bool ai_shitlist_has(int64_t o,int64_t pc){assert(pc==HERO);return a[o].grudge;}
static bool health_actor_visible(int64_t o,TigRect* r){*r=(TigRect){1,1,9,9};return !a[o].hidden;}
static bool tactical_active(void){return turns;}
static bool mainmenu_ui_is_active(void){return menu_open;}
static int native_panel(void){return panel_open;}
static int64_t combat_input_actor(void){return input;}
static bool combat_input_ready(int64_t o){return ready && !tactical_camera.moving && o==input;}
static int intgame_mode_get(void){return mode;}
static bool tactical_region(float x,float y){(void)x;return y<100;}
static bool hud_region(float x,float y){return tactical_region(x,y);}
static void combat_log_engagement(int64_t o,int64_t t,const char* s){assert(o==input && t && !strncmp(s,"portrait_",9));logs++;}
static void sub_54EA80(TargetDescriptor* t){assert(!t->is_loc);ordered=t->obj;orders++;}
static int64_t tactical_order_actor(int i){return i+1;}
static bool combat_shared_turn_select(int64_t o){if(o!=ALLY)return false;shared++;return true;}
static void tactical_camera_focus(int64_t o,bool n){assert(o && !n);focused++;tactical_camera.moving=true;}
static int hrp_iso_window_width_get(void){return 800;}
static int hrp_iso_window_height_get(void){return 600;}
static SDL_FPoint tactical_point(int64_t l){(void)l;return (SDL_FPoint){400,300};}
static void SDL_SetRenderDrawColor(void* r,int x,int y,int z,int w){(void)r;assert(x>200 && y<60 && z<60 && w==255);}
static void SDL_RenderLines(void* r,const SDL_FPoint* p,int n){(void)r;
 for(int i=0;i<n;i++)assert(fabsf(p[i].x-400)<=41 && fabsf(p[i].y-300)<=22);rings++;}
static void pad_draw_silhouette(int64_t o,TigRect r,float x,float y,SDL_Color c){(void)r;(void)x;(void)y;assert(c.r>200);silhouette=o;outlines++;}
static bool pad_combat_preview(ModernCombatPreview* p){p->target=-1;return true;}
static int64_t under=-1; /* -1: nothing a click would act on, 0: ground. */
static bool modern_combat_preview(ModernCombatPreview* p){p->target=under;return under>=0;}
static bool modern_combat_preview_at(ModernCombatPreview* p,int x,int y,int64_t t){(void)x;(void)y;p->target=t;return true;}
""" + module + r"""
static bool click(int action)
{
""" + click + r"""
    return false;
}
static void portrait(int64_t o){tactical_camera.moving=false;tactical_pressed_actor=input;assert(click(1200+(int)o-1));}
static void world(int button,float y)
{
    bool menu=false,journal=false;SDL_Event value={{true,button}},*event=&value;mouse_y=y;
""" + over + r"""
    (void)over;
}
static int64_t preview(void){ModernCombatPreview tactical_preview={-9};bool ok=""" + preview + r""";assert(ok);return tactical_preview.target;}
static void reset(void)
{
    memset(a,0,sizeof(a));for(int i=0;i<COUNT;i++)a[i].id=i;
    a[ALLY].leader=HERO;a[WOLF].attacks=a[BANDIT].grudge=true;
    turns=ready=hud=true;menu_open=hud_hidden=gamepad.active=false;panel_open=mode=0;mouse_y=0;
    input=tactical_actor=HERO;portrait_target_clear();orders=focused=shared=rings=outlines=0;ordered=0;
}
static void select(int64_t o){reset();portrait(o);tactical_camera.moving=false;assert(portrait_target==o && !orders && focused==1);}
static void dropped(void){portrait_target_sync();assert(!portrait_target);int n=outlines;draw_portrait_target();assert(outlines==n);}
int main(void)
{
    /* First click selects and centers, the second acts once on the same character. */
    select(WOLF);assert(preview()==WOLF);
    draw_portrait_target();assert(rings==3 && outlines==1 && silhouette==WOLF);
    portrait(WOLF);assert(orders==1 && ordered==WOLF && focused==1 && portrait_target==WOLF);
    portrait(WOLF);assert(orders==2);
    /* Another enemy's portrait changes the target without acting. */
    portrait(BANDIT);assert(portrait_target==BANDIT && orders==2 && focused==2);
    portrait(BANDIT);assert(orders==3 && ordered==BANDIT);
    /* A quick second click during the camera move, or mid-action, does nothing new. */
    reset();portrait(WOLF);click(1200+WOLF-1);assert(!orders && portrait_target==WOLF);
    tactical_camera.moving=false;ready=false;click(1200+WOLF-1);assert(!orders);
    /* The selected spell, skill or item uses the same route. */
    for(int m=INTGAME_MODE_SPELL;m<=INTGAME_MODE_ITEM;m++){select(WOLF);mode=m;portrait(WOLF);assert(orders==1 && ordered==WOLF);}
    select(WOLF);mode=INTGAME_MODE_DIALOG;portrait(WOLF);assert(!orders);
    select(WOLF);panel_open=2;portrait(WOLF);assert(!orders);
    /* Party members and bystanders keep selecting or centering only. */
    reset();portrait(HERO);portrait(HERO);assert(!portrait_target && !orders && focused==2);
    portrait(ALLY);portrait(ALLY);assert(!portrait_target && !orders && shared==2);
    portrait(GUARD);portrait(GUARD);assert(!portrait_target && !orders && focused==4);
    a[ALLY].grudge=true;portrait(ALLY);portrait(ALLY);assert(!portrait_target && !orders);
    /* A press that began on somebody else's turn is not an order. */
    select(WOLF);tactical_pressed_actor=ALLY;click(1200+WOLF-1);assert(!orders);
    /* A companion under the pointer replaces nothing; a click on the ground
     * still quotes its move, and another opponent there takes everything over. */
    select(WOLF);mouse_y=300;under=-1;assert(preview()==WOLF && modern_portrait_target()==WOLF);
    under=WOLF;assert(preview()==WOLF && modern_portrait_target()==WOLF);
    under=0;assert(preview()==0 && modern_portrait_target()==WOLF);
    under=BANDIT;assert(preview()==BANDIT && !modern_portrait_target());
    draw_portrait_target();assert(!outlines);
    mouse_y=50;assert(modern_portrait_target()==WOLF && preview()==WOLF);
    mouse_y=300;under=-1;mode=INTGAME_MODE_SKILL;
    ModernCombatPreview other;assert(!portrait_target_preview(&other) && !modern_portrait_target());
    mode=INTGAME_MODE_MAIN;assert(preview()==WOLF && modern_portrait_target()==WOLF && portrait_target==WOLF);
    /* A left click in the world drops the selection. */
    world(SDL_BUTTON_LEFT,50);assert(portrait_target==WOLF);
    world(SDL_BUTTON_RIGHT,300);assert(portrait_target==WOLF);
    world(SDL_BUTTON_LEFT,300);assert(!portrait_target && !orders);
    /* Everything that ends the selection. */
    select(WOLF);a[WOLF].dead=true;dropped();
    select(WOLF);a[WOLF].invalid=true;dropped();
    select(WOLF);a[WOLF].id=99;dropped();
    select(WOLF);a[WOLF].hidden=true;dropped();portrait(WOLF);assert(!orders);
    select(WOLF);a[WOLF].surrendered=true;dropped();
    select(WOLF);a[WOLF].leader=HERO;dropped();
    select(WOLF);input=tactical_actor=ALLY;dropped();
    select(WOLF);turns=false;dropped();
    select(WOLF);menu_open=true;dropped();
    select(WOLF);gamepad.active=true;dropped();assert(preview()==-1);
    /* The controller keeps its own target. */
    reset();gamepad.active=true;portrait(WOLF);assert(!portrait_target && !orders && focused==1);
    puts("PASS: initiative bar targeting");
}
"""

with tempfile.TemporaryDirectory(prefix="arcanum-portrait-target-") as directory:
    path = Path(directory)
    (path / "test.c").write_text(code, encoding="utf-8")
    cc = shlex.split(os.environ.get("CC", "cc"))
    subprocess.run([*cc, "-std=c17", "-Wall", "-Wextra", "-Werror", "-Wno-unused-variable", "-Wno-unused-function",
                    "-Wno-misleading-indentation", "test.c", "-lm", "-o", "test"], cwd=path, check=True)
    subprocess.run([path / "test"], cwd=path, check=True)
