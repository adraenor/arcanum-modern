#!/usr/bin/env python3
"""Every number of a save that becomes an index, a count or a type is checked.

The engine's own readers get valid data, which must load, and data with one
wrong number, which must be refused without touching memory they do not own.
"""
from pathlib import Path
import os
import re
import shlex
import struct
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1] / "source/src"
os.environ.update(ASAN_OPTIONS="exitcode=99", UBSAN_OPTIONS="exitcode=99")
NEW = {"obj_type_is_valid", "obj_inst_field_count", "obj_inst_fields_valid", "anim_run_info_is_valid", "magictech_post_load_internal",
       "map_discard_objects"}


def source(name):
    return (root / name).read_text()


def functions(name, names):
    text, found = source(name), []
    for item in names.split():
        match = re.search(rf"^(?:static )?\w+\*? {item}\([^;\n]*\)\n\{{.*?^\}}\n", text, re.M | re.S)
        assert match or item in NEW, item
        if match:
            # Prototypes first, the order of the files does not matter then.
            found.insert(0, match.group().split("\n{")[0].replace("static ", "") + ";")
            found.append(re.sub(r"^static ", "", match.group()))
    return "\n".join(found) + "\n"


def types(name, *names):
    text, found = source(name), []
    for item in names:
        found.append(re.search(rf"^typedef (?:struct|enum|union) {item} \{{.*?^\}} {item};", text, re.M | re.S).group())
    return "\n".join(found) + "\n"


def body(name):
    """A whole file without its includes."""
    return re.sub(r"^#include .*\n", "", source(name), flags=re.M)


PRELUDE = r"""
#include <assert.h>
#include <inttypes.h>
#include <limits.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#define TIG_MAX_PATH 260
#define MALLOC malloc
#define CALLOC calloc
#define REALLOC realloc
#define FREE free
#define STRDUP strdup
#define SDL_arraysize(array) (sizeof(array) / sizeof(array[0]))
#define SDL_itoa(value, text, base) sprintf(text, "%d", value)
#define tig_debug_printf(...) ((void)0)
#define tig_debug_println(text) ((void)0)
#define ASSERT(condition) ((void)0)
typedef unsigned int tig_art_id_t;
typedef struct { uint8_t data[16]; } TigGuid;
typedef struct { int x, y, width, height; } TigRect;
typedef struct TigVideoBuffer TigVideoBuffer;
typedef FILE TigFile;
typedef struct { int version; TigFile* stream; } GameLoadInfo;
static const char* input;
static int open_files;
static TigFile* tig_file_fopen(const char* path, const char* mode) { (void)path; open_files++; return fopen(input, mode); }
static int tig_file_fclose(TigFile* stream) { open_files--; return fclose(stream); }
#define tig_file_exists(path, info) ((void)(path), true)
#define tig_file_remove(path) ((void)(path))
#define tig_file_fread fread
#define tig_file_fwrite fwrite
#define tig_file_ftell ftell
#define tig_file_fseek fseek
#define tig_file_feof feof
#define tig_file_ferror ferror
#define tig_file_fgetc fgetc
#define tig_file_ungetc ungetc
#define teleport_log_stage(...) ((void)0)
#define gamelib_save_log(event, detail) ((void)(event), (void)(detail))
static int tig_file_filelength(TigFile* stream)
{
    long pos = ftell(stream), size;
    fseek(stream, 0, SEEK_END);
    size = ftell(stream);
    fseek(stream, pos, SEEK_SET);
    return (int)size;
}
#define OBJ_HANDLE_NULL ((int64_t)0)
#define OID_TYPE_HANDLE ((int16_t)(-2))
#define OID_TYPE_BLOCKED ((int16_t)(-1))
#define OID_TYPE_NULL ((int16_t)0)
#define OID_TYPE_A ((int16_t)1)
""" + types("game/obj_id.h", "ObjectID_P", "ObjectID") + types("game/object.h", "Ryan", "FollowerInfo") + types(
    "game/timeevent.h", "DateTime")

OBJECT = types("game/script.h", "ScriptHeader", "Script") + types("game/quest.h", "PcQuestState") + types("game/sa.h", "SizeableArray") + (
    "typedef bool (*SizeableArrayEnumerateCallback)(void* entry, int index);\n") + types("game/obj.h", "ObjectType") + types(
    "game/obj_private.h", "ObjDataType", "WriteBuffer", "ObjDataDescriptor") + "\n".join(
    re.findall(r"^\w[\w ]*[ *]\w+\(.*\);$", source("game/sa.h") + "\n" + source("game/obj_private.h"), re.M)) + r"""
bool objf_read(void* buffer, size_t size, TigFile* stream) { return fread(buffer, size, 1, stream) == 1; }
bool objf_write(const void* buffer, size_t size, TigFile* stream) { return fwrite(buffer, size, 1, stream) == 1; }
""" + body("game/sa.c") + body("game/obj_private.c")

# One harness per reader. `load` returns whether the file was accepted.
PROGRAMS = {}
PROGRAMS["field"] = PRELUDE + OBJECT + r"""
static bool load(TigFile* stream, int type)
{
    intptr_t value = 0;
    ObjDataDescriptor descr = { .type = type, .ptr = &value };
    bitset_pool_init();
    bool ok = obj_data_read_file_fast(&descr, stream);
    if (ok && type == OD_TYPE_STRING) printf("%s", (char*)value);
    if (ok && type != OD_TYPE_STRING) {
        // Two keys that exist and two that do not.
        int keys[] = { 0, 40, 7, 5000 };
        for (int index = 0; index < 4; index++) {
            descr.idx = keys[index];
            memset(&descr.storage, 0, sizeof(descr.storage));
            obj_data_fetch(&descr);
            printf("%d ", descr.storage.value);
        }
        descr.idx = 41;
        obj_data_store(&descr);
    }
    // Also what closing the map does after a failure.
    obj_data_reset(&descr);
    rewind(stream);
    if (obj_data_read_file_slow(&descr, stream) != ok) abort();
    obj_data_reset(&descr);
    return ok;
}
"""

PROGRAMS["object"] = PRELUDE + OBJECT + r"""
typedef struct { int change_array_idx; unsigned int mask; int type; } ObjectFieldInfo;
""" + types("game/obj.c", "Object") + r"""
typedef bool (*ObjectInstEnumerateFieldsCallback)(Object* object, int idx, ObjectFieldInfo* field_info);
#define OBJ_F_INTERNAL_FLAGS 0
static Object object_storage;
static TigFile* dword_5D110C;
static bool objid_is_valid(ObjectID a) { return a.type >= 0 && a.type < 4; }
static Object* obj_allocate(int64_t* obj_ptr) { *obj_ptr = 1; return &object_storage; }
#define obj_unlock(obj) ((void)(obj))
#define obj_pool_deallocate(obj) ((void)(obj))
#define obj_pool_perm_oid_set(oid, obj) ((void)(obj))
#define obj_field_int32_set(obj, field, value) ((void)(obj))
#define obj_find_add(obj) ((void)(obj))
// Two words of field bits. The object type has the first 40 fields.
static int sub_40C030(int type) { if (type < 0 || type > OBJ_TYPE_TRAP) abort(); return 2; }
static bool object_inst_enumerate_overridden_fields(Object* object, ObjectInstEnumerateFieldsCallback callback)
{
    int idx = 0;
    for (int field = 0; field < 40; field++) {
        ObjectFieldInfo info = { field / 32, 1u << field % 32, OD_TYPE_INT32 };
        if ((object->field_48[field / 32] & info.mask) != 0 && !callback(object, idx++, &info)) return false;
    }
    return true;
}
int obj_inst_counted_fields;
#define object_field_read read_field
static bool read_field(Object* object, int idx, ObjectFieldInfo* info)
{
    ObjDataDescriptor descr = { .type = info->type, .ptr = &object->data[idx] };
    return obj_data_read_file_fast(&descr, dword_5D110C);
}
""" + functions("game/obj.c", "sub_40C580 sub_40C5B0 obj_type_is_valid obj_inst_field_count obj_inst_fields_valid obj_inst_read_file") + r"""
static bool load(TigFile* stream, int kind)
{
    ObjectID prototype;
    int64_t obj;
    (void)kind;
    bitset_pool_init();
    return objf_read(&prototype, sizeof(prototype), stream) && obj_inst_read_file(stream, &obj, prototype);
}
"""

PROGRAMS["tiles"] = PRELUDE + types("game/sector_tile_list.h", "SectorTileList") + functions(
    "game/sector_tile_list.c", "sector_tile_list_load_with_dif_internal") + r"""
static bool load(TigFile* stream, int kind)
{
    SectorTileList* list = calloc(1, sizeof(*list));
    (void)kind;
    bool ok = sector_tile_list_load_with_dif_internal(list, stream);
    if (ok) printf("%u %u %u", list->art_ids[0], list->art_ids[4094], list->difmask[127]);
    return ok;
}
"""

HANDLE = r"""
bool object_load_obj_handle_safe(int64_t* obj_ptr, Ryan* safe, TigFile* stream)
{
    Ryan saved;
    (void)safe;
    *obj_ptr = OBJ_HANDLE_NULL;
    return fread(&saved, sizeof(saved) - 4, 1, stream) == 1;
}
"""

PROGRAMS["animation"] = PRELUDE + HANDLE + types("game/anim_private.h", "AnimGoal", "AgDataType") + "struct AnimRunInfo;\n" + types(
    "game/anim_private.h", "AnimGoalSubNode", "AnimGoalNode", "AnimID", "AnimRunInfoParam", "AgData", "AnimGoalData", "AnimPath", "AnimRunInfo") + re.search(
    r"^int dword_5A597C\[AGDATA_COUNT\] = \{.*?^\};", source("game/anim_private.c"), re.M | re.S).group() + "\n" + "\n".join(
    f"int {name};" for name in sorted(set(re.findall(r"fread\(&(\w+), 4, 1, load_info", source("game/anim.c"))) - {"cnt"})) + r"""
AnimRunInfo anim_run_info[216];
static bool act(AnimRunInfo* run_info) { (void)run_info; return true; }
static AnimGoalNode node = { .num_subnodes = 2, .subnodes = { [0] = { .func = act }, [1] = { .func = act }, [14] = { .func = act } } };
AnimGoalNode* anim_goal_nodes[ANIM_GOAL_MAX];
static bool anim_goal_restart(AnimID* anim_id) { return anim_run_info[anim_id->slot_num].cur_stack_data->type >= 0; }
static bool anim_allocate_new_run_index(AnimID* anim_id) { anim_id->slot_num = 100; return true; }
""" + functions("game/anim.c", "anim_load_internal anim_run_info_load anim_run_info_is_valid anim_goal_data_load "
                "anim_run_info_param_load anim_load_nodes_from_map") + r"""
static bool load(TigFile* stream, int kind)
{
    for (int type = 0; type < ANIM_GOAL_MAX; type++) anim_goal_nodes[type] = type == 1 ? NULL : &node;
    if (kind == 1) {
        // The other maps of the save. A bad record ends the list.
        anim_run_info[3].flags = 0x1;
        anim_load_nodes_from_map("map");
        if (open_files != 0) abort();
        printf("%d %d", anim_run_info[100].flags & 1, anim_run_info[5].flags & 1);
        return true;
    }
    GameLoadInfo info = { 0, stream };
    bool ok = anim_load_internal(&info);
    int active = 0;
    for (int index = 0; index < 216; index++) active += anim_run_info[index].flags & 1;
    if (ok) printf("%d %d %d", active, anim_run_info[2].current_goal, anim_run_info[2].path.field_CC);
    return ok;
}
"""

PROGRAMS["spell"] = PRELUDE + HANDLE + types("game/mt_obj_node.h", "MagicTechObjectNode") + types(
    "game/magictech.h", "MagicTechAction") + r"""
typedef unsigned int MagicTechRunFlags;
#define MAGICTECH_RUN_ACTIVE 0x1
#define MT_SPELL_COUNT 223
#define OBJ_F_TYPE 0
#define obj_field_int32_get(obj, field) ((void)(obj), 0)
#define mt_obj_node_destroy free
static MagicTechObjectNode* mt_obj_node_create(void) { return calloc(1, sizeof(MagicTechObjectNode)); }
""" + types("game/magictech.h", "MagicTechRunInfo") + r"""
MagicTechRunInfo* magictech_run_info;
int dword_6876DC;
static bool sub_455820(MagicTechRunInfo* run_info) { return run_info->spell >= 0; }
static bool sub_459500(int index) { return magictech_run_info[index].id == index; }
static void magictech_id_new_lock(MagicTechRunInfo** run_info) { *run_info = &magictech_run_info[100]; (*run_info)->id = 100; }
""" + functions("game/mt_obj_node.c", "mt_obj_node_load_list_node mt_obj_node_load_list mt_obj_node_load_detached") + functions(
    "game/magictech.c", "sub_455960 sub_4559E0 magictech_run_info_load magictech_post_load_internal magictech_post_load "
    "magictech_id_to_run_info magictech_load_nodes_from_map") + r"""
static bool load(TigFile* stream, int kind)
{
    GameLoadInfo info = { 0, stream };
    MagicTechRunInfo* found;
    // Exact size, so that the neighbours are not ours.
    magictech_run_info = calloc(512, sizeof(*magictech_run_info));
    for (int index = 0; index < 512; index++) magictech_run_info[index].id = -1;
    if (kind == 1) {
        magictech_load_nodes_from_map("map");
        if (open_files != 0) abort();
        printf("%d", magictech_run_info[7].flags);
        return true;
    }
    bool ok = magictech_post_load(&info);
    int active = 0;
    for (int index = 0; index < 512; index++) active += magictech_run_info[index].flags & 1;
    if (ok) printf("%d %d", active, magictech_run_info[2].spell);
    // Nothing of a refused save stays.
    else if (active != 0 || dword_6876DC != 0) return true;
    // Ids that timers and the list of maintained spells keep.
    if (magictech_id_to_run_info(-2, &found) || magictech_id_to_run_info(512, &found) || magictech_id_to_run_info(INT_MAX, &found)) abort();
    return ok;
}
"""

PROGRAMS["timer"] = PRELUDE + HANDLE + r"""
enum { TIMEEVENT_PARAM_COUNT = 4, TIMEEVENT_TYPE_COUNT = 3 };
""" + types("game/timeevent.h", "TimeEventParamType", "TimeEventParam", "TimeEvent") + r"""
static bool act(TimeEvent* timeevent) { (void)timeevent; return true; }
static struct { int flags; bool (*process_func)(TimeEvent*); } stru_5B2188[TIMEEVENT_TYPE_COUNT] = { { 1, act }, { 2, act }, { 0, NULL } };
static int dword_5B2794[TIMEEVENT_PARAM_COUNT][4] = { { 1, 2, 4, 8 } };
""" + functions("game/timeevent.c", "timeevent_load_node") + r"""
static bool load(TigFile* stream, int kind)
{
    TimeEvent timeevent;
    (void)kind;
    bool ok = timeevent_load_node(&timeevent, stream);
    if (ok) printf("%d", timeevent.type);
    return ok;
}
"""

PROGRAMS["small"] = PRELUDE + r"""
""" + re.search(r"^#define QUEUE_SIZE .*$", source("game/newspaper.c"), re.M).group() + "\n" + types("game/sector.c", "SectorHistoryEntry") + r"""
static int* newspaper_queue;
static int newspaper_queue_size;
static unsigned int sector_cache_capacity = 8, sector_history_size;
static SectorHistoryEntry* sector_history_entries;
static int sector_blocked_sectors_cnt;
static int64_t* sector_blocked_sectors;
""" + functions("game/newspaper.c", "newspaper_load") + functions(
    "game/sector.c", "sector_history_load sector_block_load_internal") + r"""
// Objects of 8 bytes, the first one tells whether it can be read.
static int objects;
static bool obj_read(TigFile* stream, int64_t* obj)
{
    if (fread(obj, 8, 1, stream) != 1 || *obj != 1) return false;
    objects++;
    return true;
}
""" + functions("game/map.c", "map_load_dynamic") + r"""
static bool load(TigFile* stream, int kind)
{
    GameLoadInfo info = { 0, stream };
    bool ok = false;
    newspaper_queue = calloc(QUEUE_SIZE, sizeof(*newspaper_queue));
    sector_history_entries = calloc(2 * sector_cache_capacity, sizeof(*sector_history_entries));
    switch (kind) {
    case 0:
        ok = newspaper_load(&info);
        break;
    case 1:
        ok = sector_history_load(&info);
        // Closing the map appends to this list.
        if (!ok && sector_history_size > 2 * sector_cache_capacity) return true;
        break;
    case 2:
        ok = sector_block_load_internal("base", "map");
        if (ok) printf("%d", sector_blocked_sectors_cnt);
        break;
    case 4:
        ok = map_load_dynamic("map");
        if (ok) printf("%d", objects);
        break;
    }
    if (open_files != 0) abort();
    return ok;
}
"""

# Opening a map whose objects cannot be read: the objects read so far must go.
PROGRAMS["map"] = PRELUDE + types("game/map.c", "MapProperties") + r"""
typedef struct { const char *base_path, *save_path; int base_terrain_type; int64_t width, height; } MapNewInfo;
typedef unsigned int tig_timestamp_t;
typedef unsigned int tig_duration_t;
enum { MAP_TYPE_START_MAP, MAP_TYPE_COUNT };
static bool dword_5D11F0 = true, dword_5D11E8 = true, dword_5D11EC, map_valid, map_editor;
static int dword_5D1210, dword_5D1214[MAP_TYPE_COUNT], failing;
static int64_t map_starting_loc;
static char map_base_path[TIG_MAX_PATH], map_save_path[TIG_MAX_PATH];
static int objects;
#define tig_timer_now(time) (*(time) = 0)
#define tig_timer_elapsed(time) 0
#define tig_file_is_directory(path) true
#define tig_file_mkdir(path) ((void)(path))
#define tig_file_empty_directory(path) ((void)(path))
#define tig_file_fgets fgets
// Closing does nothing until a map was open.
static void map_close(void) { if (!dword_5D11E8) objects = 0; dword_5D11E8 = true; }
static bool map_load_mobile(const char* base, const char* save) { (void)base; (void)save; objects += 3; return failing != 1; }
static bool map_load_dynamic(const char* save) { (void)save; objects += 2; return failing != 2; }
static bool obj_inst_next(int64_t* obj, int* iter) { *obj = objects; (void)iter; return objects != 0; }
#define obj_inst_first obj_inst_next
#define obj_deallocate(obj) (objects--)
#define obj_pool_perm_clear() ((void)0)
#define map_load_postprocess() ((void)0)
#define terrain_open(base, save) true
#define jumppoint_open(base, save) true
#define sector_block_load(base, save) true
#define terrain_map_new(info) ((void)(info))
#define jumppoint_map_new(info) ((void)(info))
#define sector_block_init() ((void)0)
#define location_limits_set(width, height) ((void)0)
#define sector_limits_set(width, height) ((void)0)
#define sector_map_name_set(base, save) ((void)0)
#define location_origin_set(loc) ((void)0)
#define location_center_get() 0
#define location_make(x, y) ((int64_t)(x) | (int64_t)(y) << 32)
#define SDL_strtoll strtoll
#define map_list_info_find(name) 0
#define map_load_extension(base) ((void)0)
#define map_disable_objects() ((void)0)
#define map_gender_check() ((void)0)
""" + functions("game/map.c", "map_discard_objects map_open") + r"""
static bool load(TigFile* stream, int kind)
{
    (void)stream;
    failing = kind;
    bool ok = map_open("maps\\a", "Save\\Current\\maps\\a", true);
    printf("%d", objects);
    return ok;
}
"""

PROGRAMS["notes"] = PRELUDE + types("ui/wmap_ui.c", "WmapUiMode", "WmapNoteType") + "typedef struct WmapCoords { int x, y; } WmapCoords;\n" + types(
    "ui/wmap_ui.c", "WmapNote") + r"""
typedef struct { int trigger_cnt, message_num; } WmapRndSaveInfo;
typedef struct { int message_num, trigger_cnt; } WmapRndEncounterTableEntry;
typedef struct { int num_entries; WmapRndEncounterTableEntry* entries; } WmapRndEncounterTable;
static bool wmap_rnd_disabled = true, wmap_rnd_initialized;
static int wmap_rnd_num_encounter_tables;
static WmapRndEncounterTable* wmap_rnd_encounter_tables;
static WmapNote wmap_ui_world_notes[200];
static int wmap_ui_num_world_notes, wmap_ui_num_town_notes;
static struct { unsigned int flags; int* num_notes; WmapNote* notes; } wmap_ui_mode_info[WMAP_UI_MODE_COUNT] = {
    { 0x2, &wmap_ui_num_world_notes, wmap_ui_world_notes }, { 0, &wmap_ui_num_world_notes, wmap_ui_world_notes }, { 0, &wmap_ui_num_town_notes, NULL } };
#define OBJ_F_LOCATION 0
#define modern_map_route_cancel_tracking() ((void)0)
#define player_get_local_pc_obj() 1
#define obj_field_int64_get(obj, field) 1
#define sector_id_from_loc(loc) (loc)
#define wmap_ui_notify_sector_changed(obj, sector) ((void)(sector))
""" + functions("ui/wmap_ui.c", "wmap_ui_load wmap_ui_town_note_load wmap_ui_rect_read") + functions("ui/wmap_rnd.c", "wmap_rnd_load") + r"""
static bool load(TigFile* stream, int kind)
{
    GameLoadInfo info = { 0, stream };
    if (kind == 1) return wmap_rnd_load(&info);
    bool ok = wmap_ui_load(&info);
    if (ok) printf("%d", wmap_ui_num_world_notes);
    return ok;
}
"""

PROGRAMS["interface"] = PRELUDE + r"""
typedef struct { int x, y, art_num, button_handle; } UiButtonInfo;
typedef struct { int width, height; } TigArtFrameData;
typedef struct { int flags; tig_art_id_t art_id; TigRect *src_rect, *dst_rect; } TigArtBlitInfo;
typedef uint32_t HotkeyFlags;
enum { TIG_OK, HOTKEY_DRAGGED = 1, MT_SPELL_COUNT = 223, COLLEGE_COUNT = 16, ROTWIN_TYPE_SPELLS = 9, TIG_BUTTON_STATE_PRESSED = 1,
    INTGAME_COUNTER_FATE = 1, STAT_FATE_POINTS = 1, OBJ_F_ITEM_INV_AID = 1, OBJ_F_TYPE, OBJ_TYPE_CONTAINER = 2, OBJ_F_CONTAINER_INVENTORY_NUM,
    OBJ_F_CONTAINER_INVENTORY_LIST_IDX, OBJ_F_CRITTER_INVENTORY_NUM, OBJ_F_CRITTER_INVENTORY_LIST_IDX };
#define TIG_ART_ID_INVALID 0xFFFFFFFFu
#define IS_WEAR_INV_LOC(x) ((x) >= 1000 && (x) <= 1008)
#define IS_HOTKEY_INV_LOC(x) ((x) >= 2000 && (x) <= 2009)
""" + types("ui/types.h", "HotkeyType", "Hotkey") + types("game/ui.h", "UiPrimaryButton") + r"""
static Hotkey stru_6835E0[10];
static int dword_5CB494[10], hotkey_slot_width = 32, hotkey_slot_height = 32, hotkey_primary_window_handle, intgame_morph15_white_font;
static int64_t obj_pool_perm_lookup(ObjectID oid) { return oid.d.a; }
static void sub_4440E0(int64_t obj, FollowerInfo* info) { info->obj = obj; }
static tig_art_id_t sub_554BE0(int64_t obj) { return (tig_art_id_t)obj; }
static int sub_579F70(int index) { return index >= 0 && index < 4 ? index : 0; }
static int spell_icon(int spell) { assert(spell >= 0 && spell < MT_SPELL_COUNT); return spell; }
static int tig_art_interface_id_create(int num, int a, int b, int c, tig_art_id_t* art_id) { (void)a; (void)b; (void)c; *art_id = num; return TIG_OK; }
static int tig_art_frame_data(tig_art_id_t art_id, TigArtFrameData* data) { (void)art_id; data->width = data->height = 60; return TIG_OK; }
static bool intgame_is_compact_interface(void) { return false; }
#define tig_color_make(r, g, b) 0
#define tig_window_fill(window, rect, color) ((void)0)
#define tig_window_blit_art(window, info) ((void)(info))
#define tig_window_text_write(window, text, rect) (printf("%s", text), TIG_OK)
#define tig_font_push(font) ((void)(font))
#define tig_font_pop() ((void)0)
static struct { int button_handle; } intgame_college_buttons[COLLEGE_COUNT];
static int intgame_iso_window_type = ROTWIN_TYPE_SPELLS, dword_64C530, intgame_ui_primary_button_icons[UI_PRIMARY_BUTTON_COUNT];
static UiPrimaryButton intgame_map_button;
static int pressed;
#define tig_button_state_change(handle, state) (pressed = (handle))
static bool hotkey_ui_load(GameLoadInfo* load_info) { (void)load_info; return true; }
#define intgame_refresh_primary_button(btn) ((void)0)
#define intgame_counters_refresh() ((void)0)
#define intgame_refresh_cursor() ((void)0)
#define intgame_mt_button_enable() ((void)0)
#define player_get_local_pc_obj() OBJ_HANDLE_NULL
#define intgame_refresh_experience_gauges(obj) ((void)0)
#define intgame_draw_counter(counter, value, digits) ((void)0)
#define stat_level_get(obj, stat) 0
static int follower_ui_visible, follower_ui_top_index;
#define follower_ui_refresh() ((void)0)
#define party_control_load() true
static int item_location, item_count = 1;
static int item_type;
static int obj_field_int32_get(int64_t obj, int field) { (void)obj; return field == OBJ_F_TYPE ? item_type : item_count; }
static int64_t obj_arrayfield_handle_get(int64_t obj, int field, int index) { (void)obj; (void)field; return index + 2; }
static int item_inventory_location_get(int64_t obj) { (void)obj; return item_location; }
#define mp_ui_update_inven(obj) ((void)0)
static int find_free_inv_loc_vertical(int64_t item, int64_t parent, int* slots) { (void)item; (void)parent; (void)slots; return -1; }
#define find_free_inv_loc_horizontal find_free_inv_loc_vertical
#define obj_field_int32_set(obj, field, value) ((void)(obj))
#define OBJ_F_ITEM_INV_LOCATION 0
""" + functions("game/item.c", "item_inv_icon_size item_inventory_slots_get item_inventory_slots_set item_arrange_inventory") + functions(
    "ui/hotkey_ui.c", "intgame_load_hotkey intgame_hotkey_refresh") + functions("ui/intgame.c", "intgame_load") + functions(
    "ui/follower_ui.c", "follower_ui_load") + r"""
static bool load(TigFile* stream, int kind)
{
    GameLoadInfo info = { 0, stream };
    if (kind == 1) {
        bool ok = intgame_load(&info);
        printf("%d %d", dword_64C530, intgame_map_button);
        return ok;
    }
    if (kind == 2) {
        bool ok = follower_ui_load(&info);
        if (ok) printf("%d", follower_ui_top_index);
        return ok;
    }
    if (kind == 3 || kind == 4) {
        // An item of 2 by 2 cells at the saved position of a bag or a chest.
        int size = kind == 3 ? 120 : 960, used = 0;
        int* slots = malloc(size * sizeof(int));
        item_type = kind == 3 ? 0 : OBJ_TYPE_CONTAINER;
        if (fread(&item_location, 4, 1, stream) != 1) return false;
        item_inventory_slots_get(1, slots);
        for (int index = 0; index < size; index++) used += slots[index];
        printf("%d", used);
        return true;
    }
    if (kind == 5) {
        if (fread(&item_count, 4, 1, stream) != 1) return false;
        item_arrange_inventory(1, true);
        return true;
    }
    stru_6835E0[4].slot = 4;
    bool ok = intgame_load_hotkey(&stru_6835E0[4], stream);
    if (ok && stru_6835E0[4].type == HOTKEY_NONE) printf("empty");
    // What stays can be saved and loaded again.
    if (!ok && (stru_6835E0[4].slot != 4 || stru_6835E0[4].type != HOTKEY_NONE)) return true;
    return ok;
}
"""

MAIN = r"""
int main(int argc, char** argv)
{
    if (argc != 3) return 2;
    input = argv[2];
    bool ok = load(fopen(input, "rb"), atoi(argv[1]));
    fflush(stdout);
    _exit(ok ? 0 : 1);
}
"""

ints = lambda *values: struct.pack(f"<{len(values)}i", *values)
oid = lambda kind, number=0: struct.pack("<hhiiiii", kind, 0, 0, number, 0, 0, 0)
HANDLE_SIZE = 36


def array(size, count, words, data=None):
    data = bytes(range(1, 5)) * (max(size, 0) * max(count, 0) // 4) if data is None else data
    return b"\1" + ints(size, count, -7) + data + ints(len(words)) + struct.pack(f"<{len(words)}I", *words)


def animation(slot=2, state=0, goal=0, types=None, curr=0, top=0, capacity=200):
    types = [0] * (goal + 1) if types is None else types
    record = ints(slot, 9, 0, 1, state, -1) + bytes(HANDLE_SIZE) + bytes(8) + ints(goal)
    for kind in types:
        record += ints(kind) + bytes(5 * HANDLE_SIZE + 2 * 8 + 13 * 4 + 8)
    path = ints(0) + bytes(200) + ints(capacity, 0, curr, top, 0, 0, 0) + bytes(16)
    return record + path + bytes(16)


ANIMATIONS = len(set(re.findall(r"fread\(&(\w+), 4, 1, load_info", source("game/anim.c"))) - {"cnt"})
animations = lambda *parts, count=216: bytes(4 * ANIMATIONS) + ints(count) + b"".join(ints(p) if isinstance(p, int) else p for p in parts)


def spell(number=2, kind=5, action=1, targets=1):
    record = ints(number, kind, action) + bytes(4 * (HANDLE_SIZE + 16))
    record += ints(targets) + bytes(max(targets, 0) * (HANDLE_SIZE + 8)) + ints(0)
    return record + ints(0, 1, 0, 0) + bytes(8) + ints(0)


spells = lambda *parts, count=512: ints(3, count) + b"".join(ints(p) if isinstance(p, int) else p for p in parts)
note = lambda kind=0, size=3: ints(1, 0, 5, 6, 0, 0, 0, 0, kind, size) + b"abcdefg"[:max(size, 0)]
instance = lambda kind=3, fields=2, words=(3, 0), prototype=1, own=2: oid(prototype, 5) + oid(own, 7) + ints(kind) + struct.pack(
    "<h", fields) + struct.pack("<2I", *words) + ints(10, 20)
interface = lambda college=0, button=2: ints(9, college) + ints(1, 2, 3, 4, 5) + ints(button)
script = lambda used, room: bytes(40) + ints(0, used, room, 0) + bytes(132 * max(used, 0))

INT32_ARRAY, STRING = 5, 11
KEYS = (1, 1 << 8)  # keys 0 and 40
OK, REFUSED = True, False
# program, kind, name, data, accepted, printed text
CASES = [
    ("field", INT32_ARRAY, "array", array(4, 2, KEYS), OK, "67305985 67305985 0 0 "),
    ("field", INT32_ARRAY, "array absent", b"\0", OK, "0 0 0 0 "),
    ("field", INT32_ARRAY, "array element size", array(600, 1, (1, 0)), REFUSED, ""),
    ("field", INT32_ARRAY, "array element size negative", array(-4, 1, (1, 0)), REFUSED, ""),
    ("field", INT32_ARRAY, "array count negative", array(4, -3, (1, 0)), REFUSED, ""),
    ("field", INT32_ARRAY, "array count", array(4, 0x7FFFFFF0, (1, 0), b"1234"), REFUSED, ""),
    ("field", INT32_ARRAY, "array fewer elements than keys", array(4, 1, (0xFFFFFFFF, 0xFFFFFFFF)), REFUSED, ""),
    ("field", INT32_ARRAY, "array more elements than keys", array(4, 5, (1, 0)), REFUSED, ""),
    ("field", INT32_ARRAY, "array keys count", b"\1" + ints(4, 0, 0) + ints(0x7FFFFF00) + bytes(100_000), REFUSED, ""),
    ("field", INT32_ARRAY, "array keys count negative", b"\1" + ints(4, 0, 0) + ints(-5) + bytes(100), REFUSED, ""),
    ("field", INT32_ARRAY, "array cut", array(4, 2, KEYS)[:-4], REFUSED, ""),
    ("field", STRING, "text", b"\1" + ints(5) + b"Hello\0", OK, "Hello"),
    ("field", STRING, "text without end", b"\1" + ints(5) + b"Hello!", OK, "Hello"),
    ("field", STRING, "text length negative", b"\1" + ints(-1000) + b"Hello\0", REFUSED, ""),
    ("field", STRING, "text length", b"\1" + ints(0x7FFFFFFF) + b"Hello\0", REFUSED, ""),
    ("object", 0, "object", instance(), OK, ""),
    ("object", 0, "object type", instance(kind=300), REFUSED, ""),
    ("object", 0, "object type negative", instance(kind=-1), REFUSED, ""),
    ("object", 0, "object without room for its fields", instance(fields=1), REFUSED, ""),
    ("object", 0, "object fields negative", instance(fields=-2), REFUSED, ""),
    ("object", 0, "object field of another type", instance(words=(1, 1 << 20)), REFUSED, ""),
    ("object", 0, "object that replaces a prototype", instance(own=1), REFUSED, ""),
    ("object", 0, "object id type", instance(own=-2), REFUSED, ""),
    ("object", 0, "object prototype id type", instance(prototype=3), REFUSED, ""),
    ("tiles", 0, "tiles", ints(2, 0, 11, 4094, 12), OK, "11 12 1073741824"),
    ("tiles", 0, "tile number", ints(1, 4096, 11), REFUSED, ""),
    ("tiles", 0, "tile number negative", ints(1, -1, 11), REFUSED, ""),
    ("tiles", 0, "tile far away", ints(1, 2000000, 11), REFUSED, ""),
    ("tiles", 0, "tile count", ints(4097) + ints(0, 1) * 4097, REFUSED, ""),
    ("animation", 0, "animations", animations(-2, 1, animation(goal=7, curr=201, top=200), -213), OK, "1 7 200"),
    ("animation", 0, "finished animation", animations(-2, 1, animation(goal=-1), -213), OK, "1 -1 200"),
    ("animation", 0, "animation path size", animations(-2, 1, animation(capacity=5000), -213), OK, "1 0 200"),
    ("animation", 0, "animation slots", animations(-216, count=217), REFUSED, ""),
    ("animation", 0, "animation block", animations(-215, 2, animation(), animation()), REFUSED, ""),
    ("animation", 0, "animation empty block", animations(0, -216), REFUSED, ""),
    ("animation", 0, "animation skipped block", animations(-0x80000000), REFUSED, ""),
    ("animation", 0, "animation goal depth", animations(1, animation(goal=8), -215), REFUSED, ""),
    ("animation", 0, "animation goal depth negative", animations(1, animation(goal=-9, types=[]), -215), REFUSED, ""),
    ("animation", 0, "animation goal type", animations(1, animation(types=[5000]), -215), REFUSED, ""),
    ("animation", 0, "animation unused goal type", animations(1, animation(types=[1]), -215), REFUSED, ""),
    ("animation", 0, "animation state", animations(1, animation(state=15), -215), REFUSED, ""),
    ("animation", 0, "animation unused state", animations(1, animation(state=3), -215), REFUSED, ""),
    ("animation", 0, "animation slot number", animations(1, animation(slot=216), -215), REFUSED, ""),
    ("animation", 0, "animation path position", animations(1, animation(curr=5000, top=200), -215), REFUSED, ""),
    ("animation", 0, "animation path length", animations(1, animation(top=5000), -215), REFUSED, ""),
    ("animation", 1, "map animations", ints(2) + animation(slot=3) + animation(slot=5), OK, "1 1"),
    ("animation", 1, "map animation slot number", ints(2) + animation(slot=5) + animation(slot=9000), OK, "0 1"),
    ("animation", 1, "map animation goal depth", ints(2) + animation(slot=5) + animation(slot=6, goal=20), OK, "0 1"),
    ("animation", 1, "map animation without goal", ints(2) + animation(slot=5) + animation(slot=6, goal=-1), OK, "0 1"),
    ("spell", 0, "spells", spells(-2, 1, spell(), -509), OK, "1 5"),
    ("spell", 0, "spell slots", spells(-512, count=513), REFUSED, ""),
    ("spell", 0, "spell block", spells(-511, 2, spell(), spell()), REFUSED, ""),
    ("spell", 0, "spell skipped block", spells(-0x80000000), REFUSED, ""),
    ("spell", 0, "spell empty block", spells(0, -512), REFUSED, ""),
    ("spell", 0, "spell slot number", spells(1, spell(number=512), -511), REFUSED, ""),
    ("spell", 0, "spell number", spells(1, spell(kind=223), -511), REFUSED, ""),
    ("spell", 0, "spell number negative", spells(1, spell(kind=-1), -511), REFUSED, ""),
    ("spell", 0, "spell action", spells(1, spell(action=5), -511), REFUSED, ""),
    ("spell", 0, "second spell damaged", spells(2, spell(), spell(kind=9999), -510), REFUSED, ""),
    ("spell", 1, "map spells", ints(1) + spell(number=7), OK, "1"),
    ("spell", 1, "map spell slot number", ints(1) + spell(number=70000), OK, "0"),
    ("timer", 0, "timer", bytes(8) + ints(0, 5), OK, "0"),
    ("timer", 0, "timer type", bytes(8) + ints(3, 5), REFUSED, ""),
    ("timer", 0, "timer type negative", bytes(8) + ints(-100, 5), REFUSED, ""),
    ("timer", 0, "timer type without action", bytes(8) + ints(2, 5), REFUSED, ""),
    ("small", 0, "newspapers", bytes(100) + ints(25), OK, ""),
    ("small", 0, "newspaper count", bytes(100) + ints(26), REFUSED, ""),
    ("small", 0, "newspaper count negative", bytes(100) + ints(-3), REFUSED, ""),
    ("small", 1, "visited sectors", ints(16) + bytes(256), OK, ""),
    ("small", 1, "visited sector count", ints(17) + bytes(272), REFUSED, ""),
    ("small", 1, "visited sector count negative", ints(-1) + bytes(272), REFUSED, ""),
    ("small", 2, "blocked sectors", ints(2) + bytes(16), OK, "2"),
    ("small", 2, "blocked sector count negative", ints(-1) + bytes(16), REFUSED, ""),
    ("small", 2, "blocked sector count", ints(0x7FFFFFFF) + bytes(16), REFUSED, ""),
    ("small", 4, "objects", struct.pack("<2q", 1, 1), OK, "2"),
    ("small", 4, "no objects", b"", OK, "0"),
    ("small", 4, "damaged object", struct.pack("<3q", 1, 2, 1), REFUSED, ""),
    ("small", 4, "cut object", struct.pack("<2q", 1, 1)[:-3], REFUSED, ""),
    # The same file serves as properties and as start position.
    ("map", 0, "map", b"1\n2\n" + bytes(20), OK, "5"),
    ("map", 1, "map with damaged objects", b"1\n2\n" + bytes(20), REFUSED, "0"),
    ("map", 2, "map with damaged new objects", b"1\n2\n" + bytes(20), REFUSED, "0"),
    ("notes", 0, "map notes", ints(200) + note() * 200, OK, "200"),
    ("notes", 0, "map note count", ints(201) + note() * 201, REFUSED, ""),
    ("notes", 0, "map note count negative", ints(-1), REFUSED, ""),
    ("notes", 0, "map note type", ints(1) + note(kind=8), REFUSED, ""),
    ("notes", 0, "map note type negative", ints(1) + note(kind=-1), REFUSED, ""),
    ("notes", 1, "encounters", ints(2, 1, 2, 3, 4), OK, ""),
    ("notes", 1, "encounter count negative", ints(-1, 1, 2, 3, 4), REFUSED, ""),
    ("notes", 1, "encounter count", ints(0x7FFFFFFF, 1, 2, 3, 4), REFUSED, ""),
    ("interface", 0, "quick slot", ints(1, 4) + oid(1, 5) + ints(9999), OK, "9999"),
    ("interface", 0, "quick slot without count", ints(1, 4) + oid(1, 5) + ints(-1), OK, ""),
    ("interface", 0, "quick slot count negative", ints(1, 4) + oid(1, 5) + ints(-0x7FFFFFFF), OK, ""),
    ("interface", 0, "quick slot spell", ints(3, 4, 222), OK, ""),
    ("interface", 0, "forgotten spell saved as skill", ints(2, 4, 37), OK, ""),
    ("interface", 0, "quick slot spell number", ints(3, 4, 223), OK, "empty"),
    ("interface", 0, "quick slot spell number negative", ints(3, 4, -1), OK, "empty"),
    ("interface", 0, "quick slot item spell number", ints(4, 4) + oid(1, 5) + ints(100000), OK, "empty"),
    ("interface", 0, "quick slot number", ints(0, 10), REFUSED, ""),
    ("interface", 0, "quick slot number negative", ints(0, -2), REFUSED, ""),
    ("interface", 0, "quick slot type", ints(77, 4), REFUSED, ""),
    ("interface", 1, "interface", interface(15, 3), OK, "15 3"),
    ("interface", 1, "college", interface(16), OK, "0 2"),
    ("interface", 1, "college negative", interface(-1), OK, "0 2"),
    ("interface", 1, "map button", interface(0, 5), OK, "0 2"),
    ("interface", 2, "follower list", ints(1, 3), OK, "3"),
    ("interface", 2, "follower list negative", ints(1, -4), OK, "0"),
    ("interface", 3, "item in the bag", ints(108), OK, "4"),
    ("interface", 3, "item over the end of the bag", ints(118), OK, "2"),
    ("interface", 3, "item without position", ints(-1), OK, "3"),
    ("interface", 3, "item far outside the bag", ints(0x7FFFFFFF), OK, "0"),
    ("interface", 4, "item in the last row of a chest", ints(948), OK, "4"),
    ("interface", 4, "item outside the chest", ints(975), OK, "0"),
    ("interface", 5, "item count", ints(2000), OK, ""),
    ("interface", 5, "item count negative", ints(-2000), OK, ""),
]

failures = []
with tempfile.TemporaryDirectory(prefix="arcanum-save-numbers-") as temporary:
    temp = Path(temporary)
    for name, code in PROGRAMS.items():
        (temp / f"{name}.c").write_text(code + MAIN)
        subprocess.run([*shlex.split(os.environ.get("CC", "cc")), "-std=gnu17", "-w", str(temp / f"{name}.c"), "-o", str(temp / name)], check=True)
    for program, kind, name, data, accepted, text in CASES:
        (temp / "file").write_bytes(data)
        try:
            result = subprocess.run([temp / program, str(kind), temp / "file"], capture_output=True, encoding="latin-1", timeout=20)
            outcome = (result.returncode, result.stdout)
        except subprocess.TimeoutExpired:
            outcome = ("timeout", "")
        if outcome != (0 if accepted else 1, text):
            failures.append(f"{name} {outcome}")
        if "-v" in sys.argv and result.returncode not in (0, 1):
            print(name, result.stderr[:600])

if failures:
    sys.exit(f"FAILED {len(failures)} of {len(CASES)}: " + "; ".join(failures))
print(f"Numbers read from saves: {len(CASES)} valid and damaged records passed")
