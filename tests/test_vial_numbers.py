#!/usr/bin/env python3
"""The numbers below the health and fatigue vials stay large enough to read."""
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
ui = root / "source/src/ui"
bar = (ui / "modern_bottom_bar.inc").read_text(encoding="utf-8")
modern = (ui / "modern_ui.c").read_text(encoding="utf-8")
text = (ui / "modern_button_text.inc").read_text(encoding="utf-8")


def function(source, signature):
    start = source.index(signature)
    return source[start:source.index("\n}", start) + 2] + "\n"


code = r"""
#include <assert.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define STB_TRUETYPE_IMPLEMENTATION
#include "stb_truetype.h"
#include "modern_glyphs.h"
typedef uint32_t Uint32;
typedef struct {float x,y,w,h;} SDL_FRect;
typedef struct {int r,g,b,a;} SDL_Color;
typedef struct {int unused;} SDL_Texture;
static const SDL_Color GOLD={0};
""" + modern[modern.index("typedef struct NativeFont"):modern.index("typedef struct ArtTexture")] + r"""
static NativeFont fonts[1];
static unsigned char* book_font_data;
static float density=1,canvas_w=1600,canvas_h=900,mouse_x,mouse_y,scale_now=1,drawn;
static char shown[2][64],hint[256];static int plaques;
static SDL_Texture atlas,*bottom_bar_liquid[2]={&atlas,&atlas};
static void* renderer;
static SDL_Texture* rgba_texture(int w,int h,Uint32* p){assert(w>0 && h>0 && p);return &atlas;}
static void SDL_DestroyTexture(SDL_Texture* t){(void)t;}
static void SDL_GetRenderScale(void* r,float* x,float* y){(void)r;*x=*y=scale_now;}
static void SDL_SetRenderScale(void* r,float x,float y){(void)r;(void)y;scale_now=x;}
static void SDL_RenderTexture(void* r,SDL_Texture* t,void* a,SDL_FRect* b){(void)r;(void)t;(void)a;assert(b->h>0);}
static void fill(SDL_FRect r,SDL_Color c){(void)r;(void)c;}
static void ellipse(float x,float y,float w,float h,SDL_Color c){(void)x;(void)y;(void)w;(void)h;(void)c;}
static bool inside(SDL_FRect r,float x,float y){return x>=r.x && x<r.x+r.w && y>=r.y && y<r.y+r.h;}
static void text_draw(int f,const char* s,float x,float y,SDL_Color c){(void)f;(void)x;(void)y;(void)c;assert(plaques<2);snprintf(shown[plaques++],64,"%s",s);drawn=scale_now;}
static const char* character_text(int id){return id==106?"Health":"Fatigue";}
static void hud_control_hint(const char* s,SDL_FRect a,float x,float w){(void)a;(void)x;(void)w;snprintf(hint,sizeof(hint),"%s",s);}
""" + "\n".join(line for line in bar.splitlines() if line.startswith("#define BOTTOM_BAR_")) + "\n" \
    + function(modern, "static bool credit_spacing_codepoint(") + function(modern, "static void native_font_credit_coverage(") \
    + function(modern, "static bool make_font(") + function(text, "static SDL_FRect button_text_bounds(") \
    + function(bar, "static SDL_FRect bottom_bar_rect(") + bar[bar.index("static void hud_number(" if "static void hud_number(" in bar
        else "static void bottom_bar_number("):bar.index("static void bottom_bar_resource(")] \
    + function(bar, "static void bottom_bar_resource(") + r"""
static int health[2],fatigue[2];
static bool obj_handle_is_valid(int64_t o){return o==1;}
static int object_hp_current(int64_t o){(void)o;return health[0];}
static int object_hp_max(int64_t o){(void)o;return health[1];}
static int critter_fatigue_current(int64_t o){(void)o;return fatigue[0];}
static int critter_fatigue_max(int64_t o){(void)o;return fatigue[1];}
"""+function(bar, "static void bottom_bar_vitals(") + r"""
/* The two plaques, left to right. Pointing at a vial always gives both of its numbers. */
static void check(int hp,int hp_max,int ft,int ft_max,const char* left,const char* right)
{
    health[0]=hp;health[1]=hp_max;fatigue[0]=ft;fatigue[1]=ft_max;
    mouse_x=mouse_y=0;*hint=0;plaques=0;
    bottom_bar_vitals(1);assert(plaques==2 && !strcmp(shown[0],left) && !strcmp(shown[1],right) && !*hint);
    for(int side=0;side<2;side++) {
        SDL_FRect glass=bottom_bar_rect(side?1957:47,90,72,238);char both[256];
        mouse_x=glass.x+5;mouse_y=glass.y+50;plaques=0;bottom_bar_vitals(1);
        if(side)snprintf(both,sizeof(both),"Fatigue : %d / %d",ft,ft_max);else snprintf(both,sizeof(both),"Health : %d / %d",hp,hp_max);
        assert(!strcmp(hint,both));
    }
}
int main(int argc,char** argv)
{
    assert(argc==2);
    FILE* file=fopen(argv[1],"rb");assert(file);
    assert(!fseek(file,0,SEEK_END));long bytes=ftell(file);assert(bytes>0);rewind(file);
    unsigned char* font=malloc((size_t)bytes);assert(font && fread(font,1,(size_t)bytes,file)==(size_t)bytes);fclose(file);
    book_font_data=font;assert(make_font(&fonts[0],font,20));
    /* Short numbers as always. */
    check(46,46,30,30,"46 / 46","30 / 30");check(-5,46,0,30,"-5 / 46","0 / 30");check(99,99,99,99,"99 / 99","99 / 99");
    float shortest=drawn;
    /* One long number is enough: the two sides always look alike. */
    check(128,164,46,46,"128","46");check(46,46,97,112,"46","97");check(140,164,97,112,"140","97");check(100,100,99,99,"100","99");
    /* The maximum decides, so that nothing changes its form during a fight. */
    check(99,164,7,46,"99","7");check(-12,164,-3,46,"-12","-3");
    for(int maximum=100;maximum<=9999;maximum=maximum*3+1) {
        char alone[16];snprintf(alone,sizeof(alone),"%d",maximum);
        check(maximum,maximum,maximum,maximum,alone,alone);assert(drawn>=shortest);
    }
    free(font);
    puts("PASS: health and fatigue stay readable with three digits, and the vial still tells both numbers");
}
"""
with tempfile.TemporaryDirectory(prefix="arcanum-vial-") as directory:
    path = Path(directory)
    (path / "test.c").write_text(code, encoding="utf-8")
    subprocess.run([*shlex.split(os.environ.get("CC", "cc")), "-std=c17", "-Wall", "-Wextra", "-Werror",
                    "-I", str(root / "source/third_party/stb"), "-I", str(ui), str(path / "test.c"), "-lm", "-o", str(path / "test")], check=True)
    subprocess.run([str(path / "test"), str(root / "game/modern-ui/Book.ttf")], check=True)
