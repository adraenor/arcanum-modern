"""The menu's moving parts: the wheels mesh, the watch is right, and off means still.

Compiles the production code against a recorder. The teeth are the ones that
tools/menu-scene/scene.js draws, so an overlap here is one on the screen.
"""
from pathlib import Path
import os
import re
import shlex
import struct
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
source = (root / 'source/src/ui/modern_ui.c').read_text(encoding='utf-8')
motion = (root / 'source/src/ui/modern_menu_motion.inc').read_text(encoding='utf-8')
toggle = re.findall(r'^    case LIVING_MENU_ACTION:\n(.*?)^        break;\n', source, re.S | re.M)
assert len(toggle) == 1

for name, width, height in (('menu-clockwork', 384, 368), ('menu-lamp', 3346, 941), ('menu-orb', 3346, 941)):
    size = struct.unpack('>II', (root / f'game/modern-ui/{name}.png').read_bytes()[16:24])
    assert abs(size[0] * height / width - size[1]) < 1, (name, size)

code = r"""
#include <assert.h>
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#define SDL_clamp(x, a, b) (((x) < (a)) ? (a) : (((x) > (b)) ? (b) : (x)))
#define SDL_max(a, b) (((a) > (b)) ? (a) : (b))
typedef unsigned char Uint8;
typedef uint64_t Uint64;
typedef int64_t SDL_Time;
typedef struct { int year, month, day, hour, minute, second, nanosecond, day_of_week, utc_offset; } SDL_DateTime;
typedef struct { float x, y; } SDL_FPoint;
typedef struct { float x, y, w, h; } SDL_FRect;
typedef struct { int x, y, w, h; } SDL_Rect;
typedef struct { float r, g, b, a; } SDL_FColor;
typedef struct { SDL_FPoint position; SDL_FColor color; SDL_FPoint tex_coord; } SDL_Vertex;
typedef enum { SDL_BLENDMODE_NONE, SDL_BLENDMODE_BLEND, SDL_BLENDMODE_ADD, SDL_BLENDMODE_MOD } SDL_BlendMode;
typedef enum { SDL_FLIP_NONE } SDL_FlipMode;
typedef struct { int kind; SDL_BlendMode blend; float alpha; Uint8 r, g, b; } SDL_Texture;
typedef struct { int unused; } SDL_Renderer;
static SDL_Renderer* renderer;
static int living_menu = -1;

enum { CLOCKWORK = 1, LAMP, ORB, MM_WINDOW_OPTIONS = 7 };
static SDL_Texture textures[4];
static int missing, alive, calls, geometry, saved;
static Uint64 ticks;
static bool no_clock, clipped;
static SDL_DateTime now;
static SDL_Rect clip;
static SDL_BlendMode draw_blend = SDL_BLENDMODE_BLEND;
static const SDL_FRect scene = { -873, 0, 3346 * 900 / 941.f, 900 };
static SDL_FRect bounds, parts[16];
static SDL_BlendMode blends[16];
static double turned[16];

static SDL_Texture* menu_picture_load(const char* path)
{
    int kind = strstr(path, "lamp") ? LAMP : strstr(path, "orb") ? ORB : CLOCKWORK;
    if (kind == missing) return NULL;
    alive++;
    textures[kind] = (SDL_Texture) { kind, SDL_BLENDMODE_BLEND, 1, 255, 255, 255 };
    return &textures[kind];
}
static void SDL_DestroyTexture(SDL_Texture* t) { if (t) alive--; }
static bool SDL_GetTextureSize(SDL_Texture* t, float* w, float* h) { assert(t->kind == CLOCKWORK && !h); *w = 768; return true; }
static bool SDL_SetTextureBlendMode(SDL_Texture* t, SDL_BlendMode b) { t->blend = b; return true; }
static bool SDL_SetTextureAlphaModFloat(SDL_Texture* t, float a) { assert(a >= 0 && a <= 1); t->alpha = a; return true; }
static bool SDL_SetTextureColorMod(SDL_Texture* t, Uint8 r, Uint8 g, Uint8 b) { t->r = r; t->g = g; t->b = b; return true; }
static bool SDL_RenderClipEnabled(SDL_Renderer* r) { (void)r; return clipped; }
static bool SDL_GetRenderClipRect(SDL_Renderer* r, SDL_Rect* c) { (void)r; *c = clip; return true; }
static bool SDL_SetRenderClipRect(SDL_Renderer* r, const SDL_Rect* c) { (void)r; clipped = c != NULL; if (c) clip = *c; return true; }
static bool SDL_GetRenderDrawBlendMode(SDL_Renderer* r, SDL_BlendMode* b) { (void)r; *b = draw_blend; return true; }
static bool SDL_SetRenderDrawBlendMode(SDL_Renderer* r, SDL_BlendMode b) { (void)r; draw_blend = b; return true; }
static Uint64 SDL_GetTicks(void) { return ticks; }
static bool SDL_GetCurrentTime(SDL_Time* t) { *t = 0; return !no_clock; }
static bool SDL_TimeToDateTime(SDL_Time t, SDL_DateTime* d, bool local) { (void)t; assert(local); *d = now; return true; }
static bool SDL_RenderTextureRotated(SDL_Renderer* r, SDL_Texture* t, const SDL_FRect* from, const SDL_FRect* to,
    double angle, const SDL_FPoint* center, SDL_FlipMode flip)
{
    (void)r; assert(t && to->w > 0 && to->h > 0 && !center && flip == SDL_FLIP_NONE && fabs(angle) <= 360);
    if (calls < 16) { parts[calls] = from ? *from : (SDL_FRect) { 0 }; blends[calls] = t->blend; turned[calls] = angle; }
    if (from) assert(from->x >= 0 && from->y >= 0 && from->x + from->w <= 768 && from->y + from->h <= 736);
    calls++; return true;
}
static bool SDL_RenderTexture(SDL_Renderer* r, SDL_Texture* t, const SDL_FRect* from, const SDL_FRect* to)
{ return SDL_RenderTextureRotated(r, t, from, to, 0, NULL, SDL_FLIP_NONE); }
static bool SDL_RenderGeometry(SDL_Renderer* r, SDL_Texture* t, const SDL_Vertex* v, int count, const int* order, int used)
{
    (void)r; assert(!t && count > 0 && used > 0 && used % 3 == 0);
    for (int i = 0; i < used; i++) assert(order[i] >= 0 && order[i] < count);
    for (int i = 0; i < count; i++) {
        SDL_FPoint p = v[i].position;
        assert(p.x >= bounds.x && p.x <= bounds.x + bounds.w && p.y >= bounds.y && p.y <= bounds.y + bounds.h);
        assert(v[i].color.a >= 0 && v[i].color.a <= 1 && v[i].color.r >= 0 && v[i].color.g >= 0 && v[i].color.b >= 0);
    }
    geometry++; return true;
}
static int modern_deadline;
static struct { int deadline; } modern_graphics;
static void save_settings(void) { saved++; }
""" + motion + r"""
static void toggle(int type, int options_tab)
{
    modern_graphics.deadline = modern_deadline;
""" + toggle[0] + r"""}

static double module(int wheel) { return wheel == MENU_SIDE || wheel == MENU_RING ? 53.9 * 2 / 51 : 68.05 * 2 / 52; }
static bool in_tooth(int wheel, double angle, double x, double y)
{
    const MenuWheel* w = &menu_wheels[wheel];
    double m = module(wheel), pitch = m * w->teeth / 2, r = hypot(x - w->x, y - w->y);
    if (r > pitch + .92 * m) return false;
    if (r < pitch - 1.1 * m) return true;
    double tooth = (atan2(y - w->y, x - w->x) - angle) * w->teeth / MENU_TURN;
    return fabs(tooth - round(tooth)) < .226 + (pitch - r) / m * .095;
}
static void check_teeth(int a, int b)
{
    const MenuWheel *one = &menu_wheels[a], *two = &menu_wheels[b];
    double m = module(a), pitch = m * one->teeth / 2, apart = hypot(one->x - two->x, one->y - two->y), angles[MENU_WHEELS];
    int points = 0;
    /* On the pitch circles the wheels touch. */
    assert(module(b) == m && fabs(apart - m * (one->teeth + two->teeth) / 2) < .001);
    for (int step = 0; step < 100; step++) {
        menu_wheel_angles(step * .97, angles);
        for (int i = 0; i < one->teeth * 16; i++) for (double r = pitch - 1.1 * m; r < pitch + .92 * m; r += .3) {
            double at = i * MENU_TURN / (one->teeth * 16), x = one->x + cos(at) * r, y = one->y + sin(at) * r;
            if (hypot(x - two->x, y - two->y) > m * (two->teeth / 2.0 + 1) || !in_tooth(a, angles[a], x, y)) continue;
            points++; assert(!in_tooth(b, angles[b], x, y));
        }
    }
    assert(points > 5000);
}
static double hand(int hour, int minute, int second, int nanosecond, int index)
{
    double angles[3];
    SDL_DateTime time = { .hour = hour, .minute = minute, .second = second, .nanosecond = nanosecond };
    menu_watch_angles(&time, angles);
    assert(angles[index] >= 0 && angles[index] < MENU_TURN);
    return angles[index] * 360 / MENU_TURN;
}
static bool near(double a, double b) { return fabs(a - b) < 1e-6; }

int main(void)
{
    /* Neighbours turn against each other, and the train keeps its ratios. */
    static const double period[MENU_WHEELS] = { -443.0769, 420.9231, -144, 90 };
    double start[MENU_WHEELS], later[MENU_WHEELS];
    menu_wheel_angles(1000, start); menu_wheel_angles(1001, later);
    for (int i = 0; i < MENU_WHEELS; i++) assert(fabs(MENU_TURN / (later[i] - start[i]) - period[i]) < .001);
    check_teeth(MENU_RING, MENU_SIDE); check_teeth(MENU_SIDE, MENU_RING);
    check_teeth(MENU_BIG, MENU_SMALL); check_teeth(MENU_SMALL, MENU_BIG);

    /* Noon and midnight look the same, and the hands arrive there without a jump. */
    for (int i = 0; i < 3; i++) assert(hand(0, 0, 0, 0, i) == 0 && hand(12, 0, 0, 0, i) == 0);
    for (int half = 0; half < 24; half += 12) {
        double beat = 360 / 300.0;
        assert(near(hand(half + 11, 59, 59, 999999999, 0), 360 - beat / 720));
        assert(near(hand(half + 11, 59, 59, 999999999, 1), 360 - beat / 60));
        assert(near(hand(half + 11, 59, 59, 999999999, 2), 360 - beat));
        assert(near(hand(half, 30, 0, 0, 0), 15) && near(hand(half, 30, 0, 0, 1), 180) && near(hand(half + 3, 0, 0, 0, 0), 90));
    }
    assert(near(hand(9, 0, 7, 199999999, 2), 42) && near(hand(9, 0, 7, 200000000, 2), 43.2) && near(hand(9, 0, 7, 800000000, 2), 46.8));
    SDL_FPoint twelve = menu_dial_point(0, 0, 1, 0), three = menu_dial_point(MENU_TURN / 4, 0, 1, 0), six = menu_dial_point(MENU_TURN / 2, 0, 1, 0);
    assert(twelve.y < menu_watch.y && six.y > menu_watch.y && three.x > menu_watch.x && twelve.x > six.x);

    menu_motion_load();
    assert(alive == 3 && menu_lamp->blend == SDL_BLENDMODE_ADD && menu_orb->blend == SDL_BLENDMODE_ADD);
    /* The hands never leave the dial. */
    bounds = menu_scene_rect(scene, 1135, 807, menu_dial.w, menu_dial.h);
    for (int minute = 0; minute < 24 * 60; minute++) {
        now = (SDL_DateTime) { .hour = minute / 60, .minute = minute % 60, .second = minute * 7 % 60 };
        calls = geometry = 0; draw_menu_watch(scene);
        assert(calls == 2 && geometry == 5);
    }
    /* Without the time the painted hands stay. */
    no_clock = true; calls = geometry = 0; draw_menu_watch(scene); assert(!calls && !geometry); no_clock = false;

    /* The light swells slowly and stays in its range. */
    for (int i = 0; i < 100000; i++) {
        double t = i / 30.0, a = menu_swell(t, 7), b = menu_swell(t, 11);
        assert(a >= 0 && a <= 1 && b >= 0 && b <= 1 && fabs(menu_swell(t + 1 / 30.0, 7) - a) < .04);
    }

    /* Off is the still picture; never chosen is on, however long the game runs. */
    bounds = (SDL_FRect) { 0, 0, 1600, 900 };
    living_menu = 0; calls = geometry = 0; draw_menu_motion(scene); assert(!calls && !geometry);
    for (int day = 0; day < 40; day++) for (int inside = 0; inside < 2; inside++) {
        const SDL_Rect old = { 3, 4, 500, 600 };
        living_menu = day % 2 ? 1 : -1; ticks = day * 86400000ULL + 12345; calls = geometry = 0;
        clipped = inside; clip = old;
        draw_menu_motion(scene);
        assert(calls == 18 && geometry == 6);
        assert(clipped == inside && (!inside || !memcmp(&clip, &old, sizeof(old))));
        assert(draw_blend == SDL_BLENDMODE_BLEND);
        assert(menu_clockwork->alpha == 1 && menu_clockwork->r == 255 && menu_clockwork->g == 255 && menu_clockwork->b == 255);
        /* The light lies over its wheels and does not turn with them. */
        static const int left[] = { 0, 96, 192, 128, 0, 284, 256, 0 };
        for (int i = 0; i < 8; i++) {
            bool light = i == 3 || i == 6, wheel = i == 1 || i == 2 || i == 4 || i == 5;
            assert(parts[i].x == left[i] * 2 && blends[i] == (light ? SDL_BLENDMODE_MOD : SDL_BLENDMODE_BLEND));
            assert(wheel || turned[i] == 0);
        }
    }
    menu_motion_release(); assert(!alive && !menu_clockwork && !menu_lamp && !menu_orb);

    /* One picture missing: the menu stays still and nothing leaks. */
    for (missing = CLOCKWORK; missing <= ORB; missing++) {
        menu_motion_load(); calls = geometry = 0; draw_menu_motion(scene);
        assert(!alive && !menu_clockwork && !calls && !geometry);
    }

    /* The first press turns it off, the next one on; each is saved. */
    living_menu = -1; toggle(MM_WINDOW_OPTIONS, -1); assert(living_menu == 0 && saved == 1);
    toggle(MM_WINDOW_OPTIONS, -1); assert(living_menu == 1 && saved == 2);
    toggle(MM_WINDOW_OPTIONS, 0); toggle(0, -1); modern_deadline = 1; toggle(MM_WINDOW_OPTIONS, -1);
    assert(living_menu == 1 && saved == 2);
    puts("PASS: the wheels mesh, the watch is right, and the menu can stand still");
}
"""

with tempfile.TemporaryDirectory(prefix='arcanum-menu-motion-') as temp:
    c = Path(temp) / 'test.c'
    exe = Path(temp) / 'test'
    c.write_text(code, encoding='utf-8')
    subprocess.run([*shlex.split(os.environ.get('CC', 'cc')), '-std=gnu11', '-Wall', '-Wextra', '-Werror', str(c), '-lm', '-o', str(exe)], check=True)
    subprocess.run([str(exe)], check=True)
