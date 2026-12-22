#!/usr/bin/env python3
"""Check that the Classic character sheet keeps long UTF-8 names intact and inside its window."""
import os
from pathlib import Path
import re
import shlex
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
source = (root / 'source/src/ui/charedit_ui.c').read_text(encoding='utf-8')


def function(name):
    match = re.search(r'^\w+ ' + name + r'\([^;{]*\)\n\{', source, re.M)
    return source[match.start():source.index('\n}', match.start()) + 2] if match else ''


# The technology panel also draws art and buttons. Take only its text buffers
# and the loop that builds the component lines.
tech = function('charedit_refresh_tech_win')
buffers = '\n'.join(re.findall(r'^    char (?:str|components)\[.*;$', tech, re.M))
assert buffers.count('\n') == 1
end = tech.index('    if (next_degree > degree) {')
start = tech.rindex('    }\n', 0, tech.index('stru_5C8850[index - 1].str')) + 6
lines = tech[start:end]

code = r"""
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define MAX_STRING 2000
#define GRAVITY_CENTER_HORIZONTAL 1
#define GRAVITY_CENTER_VERTICAL 2
#define HRP_SHIFT 240
enum { OBJ_F_TYPE, OBJ_TYPE_PC, OBJ_TYPE_NPC };
enum { STAT_RACE, STAT_GENDER, STAT_AGE };
enum { CHAREDIT_STAT_UNSPENT_POINTS, CHAREDIT_STAT_LEVEL, CHAREDIT_STAT_XP_TO_NEXT_LEVEL };
typedef int tig_font_handle_t;
typedef int tig_window_handle_t;
typedef struct { int x, y, width, height; } TigRect;
typedef struct { TigRect rect; } TigWindowData;
typedef struct { const char* str; int width, height, flags; } TigFont;
typedef struct { const char* str; int x, y, value; } S5C8150;

static int64_t charedit_obj;
static int charedit_window_handle, charedit_tech_win = 1, charedit_selected_tech;
static int charedit_morph15_white_font, charedit_morph15_yellow_font, charedit_flare12_white_font;
static int charedit_garmond9_white_font;
static S5C8150 stru_5C8150[9], stru_5C81E0[13], stru_5C8850[7], stru_5C88C0[7];
static const char *object_name, *item_names[2];
static int obj_type, fonts;
static char drawn[MAX_STRING];

/* Ten pixels a letter. An incomplete letter at the end takes no space, as in the UTF-8 backend. */
static int letters(const char* s)
{
    int count = 0;
    while (*s) {
        int size = (*s & 0x80) == 0 ? 1 : (*s & 0xE0) == 0xC0 ? 2 : 3;
        assert((*s & 0xC0) != 0x80);
        for (int i = 1; i < size; i++) {
            if (s[i] == 0) return count;
            assert((s[i] & 0xC0) == 0x80);
        }
        s += size;
        count++;
    }
    return count;
}
static void tig_font_push(int font) { (void)font; fonts++; }
static void tig_font_pop(void) { fonts--; }
static void tig_font_measure(TigFont* font) { assert(fonts == 1); font->width = 10 * letters(font->str); }
static int tig_window_data(int window, TigWindowData* data)
{
    assert(window == charedit_tech_win);
    data->rect = (TigRect){503 + HRP_SHIFT, 104, 250, 330};
    return 0;
}
static void hrp_apply(TigRect* rect, int gravity) { (void)gravity; rect->x += HRP_SHIFT; }
static int obj_field_int32_get(int64_t obj, int field) { (void)obj; (void)field; return obj_type; }
static bool critter_is_monstrous(int64_t obj) { (void)obj; return false; }
static int charedit_stat_value_get(int64_t obj, int stat) { (void)obj; return stat; }
static int stat_level_get(int64_t obj, int stat) { (void)obj; return stat; }
static const char* race_name(int race) { (void)race; return "RACE"; }
static const char* gender_name(int gender) { (void)gender; return "GENDER"; }
static void object_examine(int64_t obj, int64_t pc, char* buffer) { (void)obj; (void)pc; strcpy(buffer, object_name); }
static const char* schematic_ui_learned_schematic_product_name(int tech, int degree)
{
    (void)tech; (void)degree;
    return "PRODUCT";
}
static void schematic_ui_learned_schematic_component_names(int tech, int degree, char* a, char* b)
{
    (void)tech; (void)degree;
    strcpy(a, item_names[0]);
    strcpy(b, item_names[1]);
}
static void sub_55B880(int window, int font, S5C8150* items, const char** list, int a5, int count)
{
    (void)window; (void)font; (void)a5; (void)count;
    if (list && items == &stru_5C8150[3]) snprintf(drawn, sizeof(drawn), "%s", list[0]);
}
""" + function('charedit_trim_text').replace('void ', 'static void ', 1) + '\n' \
    + function('charedit_refresh_basic_info').replace('void ', 'static void ', 1) + r"""
static void component_lines(void)
{
""" + ('    TigWindowData window_data;\n    TigRect text_rect;\n' if 'text_rect' in lines else '') + buffers + r"""
    int index;
""" + lines + r"""
    for (index = 0; index < 7; index++) {
        assert(strcmp(stru_5C8850[index].str, "PRODUCT") == 0);
        snprintf(drawn, sizeof(drawn), "%s", stru_5C88C0[index].str);
    }
}

#define ZH "\xd0\xb6"
#define ZH5 ZH ZH ZH ZH ZH
#define ZH20 ZH5 ZH5 ZH5 ZH5

static void name(const char* text, const char* expected)
{
    object_name = text;
    for (obj_type = OBJ_TYPE_PC; obj_type <= OBJ_TYPE_NPC; obj_type++) {
        charedit_refresh_basic_info();
        assert(fonts == 0);
        assert(letters(drawn) == letters(expected) && strncmp(drawn, expected, strlen(expected)) == 0);
    }
}

static void components(const char* a, const char* b, const char* expected)
{
    item_names[0] = a;
    item_names[1] = b;
    component_lines();
    assert(fonts == 0);
    assert(letters(drawn) == letters(expected) && strncmp(drawn, expected, strlen(expected)) == 0);
    /* The text starts 46 pixels into a 250 pixel window. */
    assert(46 + 10 * letters(drawn) <= 250);
}

int main(int argc, char** argv)
{
    for (int i = 0; i < 7; i++) stru_5C88C0[i].x = 549;

    if (argc > 1 && strcmp(argv[1], "components") == 0) {
        components("Wire", "Gear", "[Wire]+[Gear]");
        components(ZH5, ZH5, "[" ZH5 "]+[" ZH5 "]");
        /* Too wide for the window: cut to the 20 letters that fit. */
        components(ZH5 ZH5, ZH20, "[" ZH5 ZH5 "]+[" ZH5 ZH);
        components(ZH20 ZH20 ZH20, ZH20 ZH20 ZH20, "[" ZH5 ZH5 ZH5 ZH ZH ZH ZH);
        return 0;
    }

    name("", "");
    name("Virgil", "Virgil");
    name("abcdefghijklmnopqrstuvwxyz", "abcdefghijklmnopqrstuvwx");
    /* 22 letters fit the line but need 44 bytes. */
    name(ZH20 ZH ZH, ZH20 ZH ZH);
    /* Too wide for the line: cut to the 24 letters that fit. */
    name(ZH20 ZH20 ZH20 ZH20 ZH20, ZH20 ZH ZH ZH ZH);
    return 0;
}
"""

with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp)
    (path / 'test.c').write_text(code, encoding='utf-8')
    cc = shlex.split(os.environ.get('CC', 'cc -fsanitize=address,undefined -fno-sanitize-recover=all'))
    subprocess.run(cc + ['-std=c11', '-Wall', '-Werror', '-Wno-unused-function', '-Wno-unused-variable', '-g',
                         str(path / 'test.c'), '-o', str(path / 'test')], check=True)
    failed = [case for case in ('names', 'components')
              if subprocess.run([str(path / 'test'), case]).returncode]
    assert not failed, 'Classic character sheet: ' + ', '.join(failed)
print('Classic character sheet keeps long names')
