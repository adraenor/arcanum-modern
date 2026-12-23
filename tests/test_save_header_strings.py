#!/usr/bin/env python3
"""Check that save header text never keeps bytes from a previously read save.

The menu reads every selected save into one static GameSaveInfo. The strings in
a .gsi file are stored with a length and no terminator. The test runs the real
reader on synthetic headers, and the copy that fills the hero name on saving."""
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
source = (root / 'source/src/game/gamelib.c').read_text(encoding='utf-8')
header = (root / 'source/src/game/gamelib.h').read_text(encoding='utf-8')


def function(signature):
    start = source.index(signature + '\n{')
    return source[start:source.index('\n}\n', start) + 3]


info_start = header.index('typedef struct GameSaveInfo {')
info = header[info_start:header.index('} GameSaveInfo;', info_start) + len('} GameSaveInfo;')]
helper = 'static bool gamelib_saveinfo_read_string(TigFile* stream, char* str, size_t capacity)'
reader = function('bool gamelib_saveinfo_load(const char* name, GameSaveInfo* save_info)')
reader = (function(helper) if helper + '\n{' in source else '') + reader
writer = 'static void gamelib_saveinfo_copy_string(char* dst, size_t capacity, const char* src)'
reader += function(writer)
assert 'gamelib_saveinfo_copy_string(save_info->pc_name, sizeof(save_info->pc_name), pc_name);' \
    in function(next(line for line in source.splitlines() if line.startswith('bool gamelib_saveinfo_init(')))

code = r'''
#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <limits.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#define SDL_strcasecmp strcasecmp
#define SDL_getenv getenv
#include "game/text_limit.h"
typedef FILE TigFile;
typedef struct { uint32_t days, milliseconds; } DateTime;
typedef struct TigVideoBuffer TigVideoBuffer;
#define TIG_OK 0
static char byte_5D0A50[260];
static FILE* current;
static TigFile* tig_file_fopen(const char* path, const char* mode) { (void)path; (void)mode; rewind(current); return current; }
/* Like the engine, a zero-sized read reports no items. */
static size_t tig_file_fread(void* p, size_t size, size_t count, TigFile* f) { return size && count ? fread(p, size, count, f) : 0; }
static int tig_file_fclose(TigFile* f) { (void)f; return 0; }
static int tig_video_buffer_load_from_bmp(const char* path, TigVideoBuffer** out, unsigned flags) { (void)path; (void)out; (void)flags; return TIG_OK; }
''' + info + '\n' + reader + r'''
typedef struct { int size; const char* bytes; } Text;
static void put(const void* p, size_t size) { if (size) assert(fwrite(p, size, 1, current) == 1); }
static void put_text(Text text) { put(&text.size, sizeof(text.size)); if (text.size > 0 && text.size != INT_MAX) put(text.bytes, (size_t)text.size); }
static Text text(const char* s) { return (Text){(int)strlen(s), s}; }
static bool read_header(GameSaveInfo* out, Text module, Text pc, Text description)
{
    GameSaveInfo v = {.version = 25, .map = 7, .pc_portrait = 3, .pc_level = 12, .pc_location = 99, .story_state = 4,
        .datetime = {5, 6}};
    if (current) fclose(current);
    current = tmpfile();
    assert(current);
    put(&v.version, sizeof(v.version));
    put_text(module);
    put_text(pc);
    put(&v.map, sizeof(v.map));
    put(&v.datetime, sizeof(v.datetime));
    put(&v.pc_portrait, sizeof(v.pc_portrait));
    put(&v.pc_level, sizeof(v.pc_level));
    put(&v.pc_location, sizeof(v.pc_location));
    put(&v.story_state, sizeof(v.story_state));
    put_text(description);
    return gamelib_saveinfo_load("Slot0001", out);
}
static void expect_numbers(const GameSaveInfo* s)
{
    assert(s->version == 25 && s->map == 7 && s->pc_portrait == 3 && s->pc_level == 12);
    assert(s->pc_location == 99 && s->story_state == 4 && s->datetime.days == 5 && s->datetime.milliseconds == 6);
}
static void expect(GameSaveInfo* s, const char* module, const char* pc, const char* description)
{
    assert(read_header(s, text(module), text(pc), text(description)));
    if (strcmp(s->module_name, module) || strcmp(s->pc_name, pc) || strcmp(s->description, description)) {
        fprintf(stderr, "FAIL: expected [%s] [%s] [%s], read [%s] [%s] [%s]\n",
            module, pc, description, s->module_name, s->pc_name, s->description);
        assert(!"save header text kept bytes from the previous save");
    }
    expect_numbers(s);
}
/* `count` ASCII letters, one character and an ASCII tail, checked through the
 * reader and through the copy made on saving. */
static void check_cut(GameSaveInfo* s, size_t count, const char* character, const char* tail, size_t kept)
{
    char name[64], copy[24];
    memset(name, 'n', count);
    snprintf(name + count, sizeof(name) - count, "%s%s", character, tail);
    assert(read_header(s, text("Arcanum"), text(name), text("Inn")));
    expect_numbers(s);
    assert(!strcmp(s->module_name, "Arcanum") && !strcmp(s->description, "Inn"));
    gamelib_saveinfo_copy_string(copy, sizeof(copy), name);
    if (strlen(s->pc_name) != kept || strncmp(s->pc_name, name, kept) || strcmp(copy, s->pc_name)) {
        fprintf(stderr, "FAIL: %zu letters + %zu-byte character: read %zu bytes, copied %zu, expected %zu\n",
            count, strlen(character), strlen(s->pc_name), strlen(copy), kept);
        assert(!"a character was split at the field limit");
    }
}
int main(void)
{
    static const char* characters[] = {"\xD0\xB0", "\xE2\x82\xAC", "\xF0\x9F\x98\x80"};
    static GameSaveInfo s;
    char longest[24], module[256], oversized[512];
    memset(longest, 'n', 23); longest[23] = 0;
    memset(module, 'm', 255); module[255] = 0;

    expect(&s, "Long module name", "Maximilian", "Tarant evening");
    expect(&s, "Arcanum", "Bob", "Inn");
    /* Bytes are returned as stored, in whatever encoding the save used. */
    expect(&s, "Arcanum", "\xCD\xF1igo", "Jos\xE9");
    expect(&s, "Arcanum", "Ivo", "");
    /* The longest values that fit with their terminator. */
    expect(&s, module, longest, module);
    expect(&s, "Arcanum", "Bob", "Inn");

    /* A pregenerated hero can have a longer name. The game writes such headers,
     * so the name is cut to its field and everything after it stays correct. */
    memset(oversized, 'x', sizeof(oversized));
    for (int size = 24; size <= 37; size++) {
        assert(read_header(&s, text("Arcanum"), (Text){size, oversized}, text("Inn")));
        assert(strlen(s.pc_name) == 23 && !strncmp(s.pc_name, oversized, 23));
        expect_numbers(&s);
        assert(!strcmp(s.module_name, "Arcanum") && !strcmp(s.description, "Inn"));
    }
    assert(read_header(&s, (Text){300, oversized}, text("Bob"), (Text){256, oversized}));
    assert(strlen(s.module_name) == 255 && !strcmp(s.pc_name, "Bob") && strlen(s.description) == 255);
    expect_numbers(&s);

    /* UTF-8: a character that fits is kept, one that crosses the limit goes. */
    setenv(GAME_TEXT_ENCODING_ENV, "utf-8", 1);
    for (size_t i = 0; i < 3; i++) {
        size_t width = strlen(characters[i]);
        check_cut(&s, 23 - width, characters[i], "", 23);
        check_cut(&s, 23 - width, characters[i], "tail", 23);
        for (size_t inside = 1; inside < width; inside++) {
            check_cut(&s, 23 - inside, characters[i], "", 23 - inside);
            check_cut(&s, 23 - inside, characters[i], "tail", 23 - inside);
        }
        check_cut(&s, 23, characters[i], "", 23);
    }
    /* Twelve two-byte letters are 24 bytes; eleven fit. */
    assert(read_header(&s, text("Arcanum"), text("\xD0\x90\xD0\xBB\xD0\xB5\xD0\xBA\xD1\x81\xD0\xB0\xD0\xBD\xD0\xB4\xD1\x80\xD0\xBE\xD0\xB2\xD0\xB0"), text("Inn")));
    assert(strlen(s.pc_name) == 22);
    expect_numbers(&s);
    /* The same rule for the longer fields. */
    memset(oversized, 'x', sizeof(oversized));
    memcpy(oversized + 254, "\xD0\xB0", 2);
    assert(read_header(&s, (Text){300, oversized}, text("Bob"), (Text){256, oversized}));
    assert(strlen(s.module_name) == 254 && strlen(s.description) == 254);
    expect_numbers(&s);
    /* A single-byte letter from an old save is not half of a character. */
    check_cut(&s, 22, "\xE9", "", 23);
    check_cut(&s, 22, "\xE9", "tail", 23);

    /* Legacy text is cut at the exact byte, whatever the bytes look like. */
    setenv(GAME_TEXT_ENCODING_ENV, "windows-1251", 1);
    check_cut(&s, 22, "\xE9", "", 23);
    check_cut(&s, 22, "\xE9", "tail", 23);
    check_cut(&s, 22, "\xD0\xB0", "tail", 23);
    check_cut(&s, 20, "\xF0\x9F\x98\x80", "", 23);

    /* Damaged lengths fail without writing past the field. */
    assert(!read_header(&s, text("Arcanum"), (Text){-1, oversized}, text("Inn")));
    assert(!read_header(&s, text("Arcanum"), text("Bob"), (Text){INT_MAX, ""}));
    expect(&s, "Arcanum", "Bob", "Inn");
    fclose(current);
    puts("PASS: save header text is exact after longer saves, long names are cut between characters, damaged lengths fail");
}
'''

with tempfile.TemporaryDirectory(prefix='arcanum-save-header-') as folder:
    work = Path(folder)
    (work / 'test.c').write_text(code, encoding='utf-8')
    subprocess.run([*shlex.split(os.environ.get('CC', 'cc')), '-std=c17', '-Wall', '-Wextra', '-Werror',
                    '-I', str(root / 'source/src'),
                    '-fsanitize=address,undefined', '-fno-sanitize-recover=all',
                    str(work / 'test.c'), '-o', str(work / 'test')], check=True)
    subprocess.run([str(work / 'test')], cwd=work, check=True,
                   env={key: value for key, value in os.environ.items() if key != 'ARCANUM_GAME_ENCODING'})
