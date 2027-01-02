#!/usr/bin/env python3
"""Pack and unpack saves with the engine's own code and refuse damaged ones.

Optional arguments are SlotNNNN.tfai files. They are only read: each must unpack
to exactly the files described by its index and survive a pack/unpack round trip.
"""
from pathlib import Path
import os
import re
import shlex
import struct
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
tig = (root / "source/first_party/tig/src/file.c").read_text()
compat = (root / "source/first_party/tig/src/compat.c").read_text()
game_map = (root / "source/src/game/map.c").read_text()
gamelib = (root / "source/src/game/gamelib.c").read_text()
menu = (root / "source/src/ui/mainmenu_ui.c").read_text()


# Sanitizer reports must not look like a refused archive.
os.environ.update(ASAN_OPTIONS="exitcode=99", UBSAN_OPTIONS="exitcode=99")


def functions(source, *names):
    found = []
    for name in names:
        match = re.search(rf"^(?:static )?\w+\*? {name}\([^;\n]*\)\n\{{.*?^\}}\n", source, re.M | re.S)
        if match:
            found.append(match.group())
        else:
            assert name in ("tig_file_archive_name_valid", "tig_file_unarchive_name_read", "map_saved_paths_valid"), name
    return "\n".join(found)


ARCHIVE = r"""
#include <dirent.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#define TIG_MAX_PATH 260
#define PATH_SEPARATOR '/'
#define COPY_BUFFER_SIZE 0x8000
#define TIG_FILE_ATTRIBUTE_SUBDIR 1
#define SDL_snprintf snprintf
#define SDL_strncasecmp strncasecmp
#define SDL_arraysize(array) (sizeof(array) / sizeof(array[0]))
#define compat_join_path(path, size, ...) compat_join_path_ex(path, size, __VA_ARGS__, NULL)
typedef FILE TigFile;
typedef struct { unsigned attributes; unsigned size; char path[TIG_MAX_PATH]; } TigFileInfo;
typedef struct { unsigned count; TigFileInfo* entries; } TigFileList;

static int open_files;
static TigFile* tig_file_fopen(const char* path, const char* mode)
{
    /* A file named `full` is written to a full disk. */
    const char* name = strrchr(path, '/');
    if (mode[0] == 'w' && name != NULL && strcmp(name, "/full") == 0) path = "/dev/full";
    FILE* stream = fopen(path, mode);
    open_files += stream != NULL;
    return stream;
}
#define tig_file_fopen_native tig_file_fopen
static int tig_file_fclose(TigFile* stream) { open_files--; return fclose(stream); }
#define tig_file_fread fread
#define tig_file_fwrite fwrite
#define tig_file_fputs fputs
#define tig_file_remove_native remove
static int tig_file_filelength(TigFile* stream)
{
    struct stat status;
    return fstat(fileno(stream), &status) == 0 ? (int)status.st_size : -1;
}
static bool tig_file_is_directory(const char* path)
{
    struct stat status;
    return stat(path, &status) == 0 && S_ISDIR(status.st_mode);
}
static bool tig_file_mkdir(const char* path) { return mkdir(path, 0700) == 0 || tig_file_is_directory(path); }
#define tig_file_mkdir_native tig_file_mkdir
static void tig_file_list_create_native(TigFileList* list, const char* pattern)
{
    char folder[TIG_MAX_PATH], path[2 * TIG_MAX_PATH];
    struct dirent* entry;
    struct stat status;
    snprintf(folder, sizeof(folder), "%s", pattern);
    *strrchr(folder, '/') = '\0';
    *list = (TigFileList){ 0 };
    DIR* dir = opendir(folder);
    while (dir != NULL && (entry = readdir(dir)) != NULL) {
        list->entries = realloc(list->entries, (list->count + 1) * sizeof(*list->entries));
        TigFileInfo* info = &list->entries[list->count++];
        snprintf(info->path, sizeof(info->path), "%s", entry->d_name);
        snprintf(path, sizeof(path), "%s/%s", folder, entry->d_name);
        info->attributes = stat(path, &status) == 0 && S_ISDIR(status.st_mode) ? TIG_FILE_ATTRIBUTE_SUBDIR : 0;
        info->size = (unsigned)status.st_size;
    }
    if (dir != NULL) closedir(dir);
}
static void tig_file_list_destroy(TigFileList* list) { free(list->entries); }
static bool tig_file_archive_name_valid(const char* name, int size);
static bool tig_file_unarchive_name_read(char name[TIG_MAX_PATH], TigFile* index_stream);
static bool tig_file_archive_worker_native(const char* path, TigFile* index_stream, TigFile* data_stream);
static bool copy_file_stream_size(TigFile* dst_stream, TigFile* src_stream, size_t size);
""" + functions(compat, "compat_append_path", "compat_join_path_ex") + functions(
    tig, "tig_file_archive_native", "copy_file_stream_size", "tig_file_archive_worker_native",
    "tig_file_archive_name_valid", "tig_file_unarchive_name_read", "tig_file_unarchive_native") + r"""
int main(int argc, char** argv)
{
    if (argc != 4) return 2;
    bool success = argv[1][0] == 'a' ? tig_file_archive_native(argv[2], argv[3]) : tig_file_unarchive_native(argv[2], argv[3]);
    if (open_files != 0) return 3;
    return success ? 0 : 1;
}
"""

# The two folder names of `data.sav`, read by the real `map_load`.
MAP = r"""
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#define TIG_MAX_PATH 260
#define SENTINEL 0xBADDBEEF
#define SDL_strcasecmp strcasecmp
#define SDL_strncasecmp strncasecmp
#define tig_debug_printf(...) ((void)0)
#define tig_timer_now(time) (*(time) = 0)
#define tig_timer_elapsed(time) ((int)(time))
#define tig_file_fgets fgets
#define tig_file_fread fread
#define tig_file_fgetpos(stream, pos) (*(pos) = 0)
#define MAP_MODULE_COUNT 0
typedef FILE TigFile;
typedef unsigned tig_timestamp_t;
typedef struct { int version; TigFile* stream; } GameLoadInfo;
static struct { const char* name; bool (*load_func)(GameLoadInfo*); } map_modules[1];
static bool dword_5D11F0 = true;
static void map_close(void) {}
static bool map_open(const char* base, const char* save, bool keep)
{
    (void)keep;
    printf("%s|%s", base, save);
    return true;
}
static bool map_saved_paths_valid(const char* base_path, const char* save_path);
""" + functions(game_map, "map_saved_paths_valid", "map_load") + r"""
int main(void)
{
    GameLoadInfo info = { 0, stdin };
    return map_load(&info) ? 0 : 1;
}
"""

# File names in the save folder: the list and overwriting one of its saves.
NAMES = r"""
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#define TIG_MAX_PATH 260
#define COMPAT_MAX_FNAME 256
#define COMPAT_MAX_EXT 256
#define COMPAT_MAX_DRIVE 3
#define COMPAT_MAX_DIR 256
#define REALLOC realloc
#define STRDUP strdup
#define SDL_strcasecmp strcasecmp
#define SDL_strlcpy(dst, src, size) snprintf(dst, size, "%s", src)
typedef struct { char path[TIG_MAX_PATH]; } TigFileInfo;
typedef struct { unsigned count; TigFileInfo entries[3]; } TigFileList;
typedef struct { char* module; unsigned count; char** names; } GameSaveList;
typedef struct { int num; char* str; } MesFileEntry;
typedef struct { int type; char* str; } UiMessage;
enum { UI_MSG_TYPE_EXCLAMATION };
static void tig_file_list_create(TigFileList* list, const char* pattern)
{
    (void)pattern;
    *list = (TigFileList){ .count = 3, .entries = { { "slot.gsi" }, { "Slot0001.gsi" }, { "" } } };
    // The longest name that a folder can hold.
    snprintf(list->entries[2].path, TIG_MAX_PATH, "Slot0002%0200d.gsi", 7);
}
#define tig_file_list_destroy(list) ((void)(list))
static GameSaveList mainmenu_ui_gsl;
static struct { int selected_index; } window = { 2 }, *main_menu_window_info[1] = { &window };
static int mainmenu_ui_window_type, mainmenu_ui_mainmenu_mes_file;
static struct { char text[128]; char after[8]; } edit = { .after = "intact" };
#define mainmenu_ui_textedit_buffer edit.text
#define modern_tutorial_active() false
#define modern_autosave_is_slot(name) false
#define mainmenu_ui_confirm(message) 0
#define modern_mainmenu_fill_default_save_name() ((void)0)
#define modern_world_updates_error() ""
#define mes_get_msg(file, entry) ((entry)->str = "")
#define ui_display_msg(message) ((void)(message))
#define gamelib_last_save_copy() ((const char*)NULL)
#define sub_542200() ((void)0)
#define sub_5412D0() ((void)0)
static bool gamelib_save(const char* name, const char* description)
{
    printf("%s %zu", name, strlen(description));
    return true;
}
""" + functions(compat, "compat_splitpath") + functions(gamelib, "gamelib_savelist_create") + functions(
    menu, "mainmenu_ui_save_game_execute") + r"""
int main(void)
{
    gamelib_savelist_create(&mainmenu_ui_gsl);
    for (unsigned index = 0; index < mainmenu_ui_gsl.count; index++) {
        if (strlen(mainmenu_ui_gsl.names[index]) < 8) return 1;
    }
    return mainmenu_ui_save_game_execute(0) && strcmp(edit.after, "intact") == 0 ? 0 : 1;
}
"""


def number(value):
    return struct.pack("<i", value)


def file(name, data=b"data", size=None, length=None):
    return number(0) + number(len(name) if length is None else length) + name + number(len(data) if size is None else size), data


def folder(name):
    return number(1) + number(len(name)) + name, b""


UP, END = (number(2), b""), (number(3), b"")


def tree(path):
    return {str(p.relative_to(path)): p.read_bytes() if p.is_file() else None for p in path.rglob("*")}


def described(index_path):
    """Read a save's index without the engine."""
    index, data = index_path.read_bytes(), index_path.with_suffix(".tfaf").read_bytes()
    result, folders, at, offset = {}, [], 0, 0
    while True:
        kind, = struct.unpack_from("<i", index, at)
        at += 4
        if kind == 3:
            assert at == len(index) and offset == len(data) and not folders
            return result
        if kind == 2:
            folders.pop()
            continue
        length, = struct.unpack_from("<i", index, at)
        name = os.fsdecode(index[at + 4:at + 4 + length])
        at += 4 + length
        if kind == 1:
            folders.append(name)
            result["/".join(folders)] = None
        else:
            size, = struct.unpack_from("<i", index, at)
            at += 4
            result["/".join([*folders, name])] = data[offset:offset + size]
            offset += size


with tempfile.TemporaryDirectory(prefix="arcanum-save-archive-") as temporary:
    temp = Path(temporary)
    for name, code in (("archive", ARCHIVE), ("map", MAP), ("names", NAMES)):
        (temp / f"{name}.c").write_text(code)
        subprocess.run([*shlex.split(os.environ.get("CC", "cc")), "-std=gnu17", "-Wall", "-Wextra", "-Wno-format-truncation",
                        "-Wno-unused-function", "-Wno-unused-variable", "-Wno-unused-but-set-variable", "-Wno-type-limits",
                        "-Wno-sign-compare", "-Wno-array-bounds", str(temp / f"{name}.c"), "-o", str(temp / name)], check=True)
    failures = []

    def run(mode, archive, target):
        # The destination has one parent that must stay untouched.
        return subprocess.run([temp / "archive", mode, archive, target], capture_output=True).returncode

    def check(name, condition):
        if not condition:
            failures.append(name)

    # Everything the game can write comes back identical.
    source = temp / "source"
    (source / "maps/Arcanum1-024-fixed").mkdir(parents=True)
    (source / "maps/empty").mkdir()
    (source / "data.sav").write_bytes(os.urandom(100_000))
    (source / "data2.sav").write_bytes(os.urandom(0x8000))
    (source / "maps/Arcanum1-024-fixed/101871256734.dif").write_bytes(b"x")
    (source / "Tarant..Docks. v1.tmf").write_bytes(b"notes")
    (source / "console.tmn").write_bytes(b"not a device name")
    (source / os.fsdecode("Fort \u00e9t\u00e9.tmf".encode())).write_bytes(b"accent")
    check("round trip", run("a", temp / "Slot0001", source) == 0
          and run("u", temp / "Slot0001", temp / "restored") == 0 and tree(source) == tree(temp / "restored"))
    (source / "empty.dat").touch()
    check("empty file", run("a", temp / "Slot0002", source) == 0
          and run("u", temp / "Slot0002", temp / "restored2") == 0 and tree(source) == tree(temp / "restored2"))

    good = file(b"good")
    damaged = {
        "parent name": [file(b"../outside")],
        "parent name, other separator": [file(b"..\\outside")],
        "absolute name": [file(os.fsencode(temp / "case/outside"))],
        "drive letter": [file(b"C:outside")],
        "subfolder in a name": [folder(b"a"), UP, file(b"a/b")],
        "parent folder": [folder(b".."), file(b"outside")],
        "parent folder, trailing space": [folder(b".. "), UP],
        "current folder": [folder(b"."), UP],
        "too many folder ends": [UP, file(b"outside")],
        "device": [file(b"nul.txt")],
        "numbered device": [file(b"COM1")],
        "embedded end of text": [file(b"a\0b")],
        "empty name": [file(b"")],
        "long name": [file(b"A" * 600)],
        "name without end": [file(b"A" * 260)],
        "negative name length": [file(b"", length=-1)],
        "negative size": [file(b"a", size=-1)],
        "missing data": [file(b"a", size=100)],
        "unknown record": [(number(7), b"")],
        "path too long": [folder(b"d" * 120), folder(b"d" * 120), file(b"f" * 100)],
        "full disk": [file(b"full")],
        "full disk, large file": [file(b"full", bytes(200_000))],
    }
    for name, records in damaged.items():
        case = temp / "case"
        subprocess.run(["rm", "-rf", case], check=True)
        case.mkdir()
        records = [good, *records, END]
        (case / "Slot.tfai").write_bytes(b"".join(r[0] for r in records))
        (case / "Slot.tfaf").write_bytes(b"".join(r[1] for r in records))
        code = run("u", case / "Slot", case / "Current")
        check(name, code == 1 and {p.name for p in case.iterdir()} == {"Slot.tfai", "Slot.tfaf", "Current"}
              and not (case / "Current/a/b").exists())
    subprocess.run(["rm", "-rf", case], check=True)
    case.mkdir()
    (case / "Slot.tfai").write_bytes(END[0])
    check("missing data file", run("u", case / "Slot", case / "Current") == 1)
    (case / "Slot.tfai").write_bytes(good[0])
    (case / "Slot.tfaf").write_bytes(good[1])
    check("cut index", run("u", case / "Slot", case / "Current") == 1)

    for path in map(Path, sys.argv[1:]):
        target, again = temp / "real", temp / "again"
        subprocess.run(["rm", "-rf", target, again], check=True)
        check(str(path), run("u", path.with_suffix("").resolve(), target) == 0 and tree(target) == described(path)
              and run("a", temp / "real-slot", target) == 0 and run("u", temp / "real-slot", again) == 0
              and tree(again) == tree(target))
        print("existing save checked:", path.name, len(described(path)), "entries")

    result = subprocess.run([temp / "names"], capture_output=True)
    check("save file names", (result.returncode, result.stdout) == (0, b"Slot0002 127"))

    def map_folders(base, save):
        result = subprocess.run([temp / "map"], input=base + b"\n" + save + b"\n", capture_output=True)
        return result.returncode, result.stdout

    current = b"Save\\Current\\maps\\"
    for name in (b"Arcanum1-024-fixed", b"My map v1.2", b"..x"):
        check(f"map {name}", map_folders(b"maps\\" + name, current + name) == (0, b"maps\\" + name + b"|" + current + name))
    check("map, other case", map_folders(b"Maps\\a", b"save\\current\\maps\\A")[0] == 0)
    long = b"m" * 230
    for name, base, save in (
        ("map folder above", b"maps\\..", current + b".."),
        ("map folder elsewhere", b"maps\\a", b"..\\a"),
        ("map absolute folder", b"maps\\a", b"/tmp/a"),
        ("map drive", b"maps\\a", b"C:\\a"),
        ("map subfolder", b"maps\\a\\..\\..", current + b"a\\..\\.."),
        ("map other separator", b"maps\\a/..", current + b"a/.."),
        ("map mismatch", b"maps\\a", current + b"b"),
        ("map without name", b"maps\\", current),
        ("map without folders", b"", b""),
        ("map embedded end of text", b"\0", b"\0"),
        ("map long name", b"maps\\" + long, current + long),
    ):
        check(name, map_folders(base, save) == (1, b""))

if failures:
    sys.exit("FAILED: " + ", ".join(failures))
print("Save archives: round trip, empty files, damaged indexes, full disk, file names and map folders passed")
