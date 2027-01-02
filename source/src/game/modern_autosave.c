#include "game/modern_autosave.h"

#include <stdio.h>
#include <string.h>

#include <SDL3/SDL.h>
#include <tig/tig.h>

#include "game/combat.h"
#include "game/critter.h"
#include "game/gamelib.h"
#include "game/map.h"
#include "game/mes.h"
#include "game/obj.h"
#include "game/player.h"
#include "game/sector.h"
#include "game/teleport.h"
#include "game/ui.h"
#include "game/wallcheck.h"
#include "ui/dialog_ui.h"
#include "ui/intgame.h"
#include "ui/mainmenu_ui.h"
#include "ui/modern_ui.h"
#include "ui/wmap_ui.h"

#define AUTOSAVE_GENERATIONS (36 * 36 * 36)
#define AUTOSAVE_KEEP 3
#define PERIODIC_TICK_MAX 1000
#define PERIODIC_IDLE_MAX (2 * 60 * 1000)
#define PERIODIC_RETRY (60 * 1000)

/* Each kind rotates in its own slots, so frequent saves of one kind never
 * push out the history of another. */
typedef enum AutosaveKind {
    AUTOSAVE_EVENT,
    AUTOSAVE_QUICK,
    AUTOSAVE_PERIODIC,
    AUTOSAVE_KINDS,
} AutosaveKind;

static const char autosave_letters[] = "AQP";
static const int periodic_choices[] = { 0, 5, 10, 15, 20, 30, 45, 60 };

static unsigned int periodic_elapsed;
static unsigned int periodic_idle;
static tig_timestamp_t periodic_ticked_at;
static bool periodic_ticking;
static bool autosave_pending;
static bool autosave_running;
static tig_timestamp_t autosave_requested_at;
static const char autosave_digits[] = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
static const char autosave_stage[] = "MdrnAuto";
static const char* autosave_extensions[] = { ".tfaf", ".tfai", ".bmp" };

static int autosave_generation(const char* name, AutosaveKind kind)
{
    int generation = 0;
    if (strlen(name) < 8 || strncmp(name, "Slot", 4) != 0 || name[4] != autosave_letters[kind]) return -1;
    for (int index = 5; index < 8; index++) {
        const char* digit = strchr(autosave_digits, name[index]);
        if (digit == NULL) return -1;
        generation = generation * 36 + (int)(digit - autosave_digits);
    }
    return generation;
}

bool modern_autosave_is_slot(const char* name)
{
    if (name == NULL) return false;
    for (int kind = 0; kind < AUTOSAVE_KINDS; kind++) {
        if (autosave_generation(name, kind) >= 0) return true;
    }
    return false;
}

int modern_saves_kept(const char* key)
{
    int kept = settings_get_value(&settings, key);
    if (kept < MODERN_SAVES_KEPT_MIN) return MODERN_SAVES_KEPT_MIN;
    return kept > MODERN_SAVES_KEPT_MAX ? MODERN_SAVES_KEPT_MAX : kept;
}

int modern_periodic_minutes(void)
{
    int minutes = settings_get_value(&settings, MODERN_PERIODIC_MINUTES_KEY);
    int last = periodic_choices[sizeof(periodic_choices) / sizeof(periodic_choices[0]) - 1];
    if (minutes <= 0) return 0;
    return minutes > last ? last : minutes;
}

/* Returns the given value when there is no choice left in that direction. */
int modern_periodic_minutes_step(int minutes, int direction)
{
    int count = sizeof(periodic_choices) / sizeof(periodic_choices[0]);
    if (direction > 0) {
        for (int index = 0; index < count; index++) {
            if (periodic_choices[index] > minutes) return periodic_choices[index];
        }
    } else {
        for (int index = count - 1; index >= 0; index--) {
            if (periodic_choices[index] < minutes) return periodic_choices[index];
        }
    }
    return minutes;
}

void modern_save_usage(ModernSaveUsage* usage)
{
    TigFileList files;
    memset(usage, 0, sizeof(*usage));
    tig_file_list_create(&files, "save\\Slot*");
    for (unsigned int index = 0; index < files.count; index++) {
        const char* extension = strrchr(files.entries[index].path, '.');
        usage->bytes += files.entries[index].size;
        if (extension == NULL) continue;
        if (SDL_strcasecmp(extension, ".gsi") != 0) continue;
        /* A save is every file sharing its eight-character slot name. A slot
         * can hold several headers: count it at the first one. */
        uint64_t bytes = 0;
        bool counted = false;
        for (unsigned int other = 0; other < files.count; other++) {
            const char* suffix = strrchr(files.entries[other].path, '.');
            if (SDL_strncasecmp(files.entries[other].path, files.entries[index].path, 8) != 0) continue;
            bytes += files.entries[other].size;
            if (other < index && suffix != NULL && SDL_strcasecmp(suffix, ".gsi") == 0) counted = true;
        }
        if (counted) continue;
        usage->saves++;
        if (bytes > usage->largest) usage->largest = bytes;
    }
    tig_file_list_destroy(&files);
}

static bool autosave_newer(int a, int b)
{
    int distance = (a - b + AUTOSAVE_GENERATIONS) % AUTOSAVE_GENERATIONS;
    return distance > 0 && distance < AUTOSAVE_GENERATIONS / 2;
}

static void autosave_name(int generation, AutosaveKind kind, char name[9])
{
    memcpy(name, "SlotA000", 9);
    name[4] = autosave_letters[kind];
    for (int index = 7; index >= 5; index--) {
        name[index] = autosave_digits[generation % 36];
        generation /= 36;
    }
}

static bool autosave_safe(void)
{
    int64_t pc;
    if (modern_tutorial_active() || autosave_running || gamelib_in_reset() || gamelib_in_load() || gamelib_in_save()
        || mainmenu_ui_is_active() || intgame_mode_get() != INTGAME_MODE_MAIN
        || wmap_ui_is_created() || dialog_ui_is_local_pc_in_dialog()
        || teleport_is_teleporting() || combat_turn_based_is_active()) return false;
    pc = player_get_local_pc_obj();
    return pc != OBJ_HANDLE_NULL && map_current_map() >= 0
        && !critter_is_dead(pc) && !critter_is_unconscious(pc)
        && !combat_critter_is_combat_mode_active(pc);
}

/* Combat can start inside a sector iterator. Wait until it has unwound
 * instead of starting a partial map flush or releasing someone else's lock. */
static bool autosave_sectors_ready(void)
{
    wallcheck_flush();
    return sector_save_ready();
}

static void autosave_remove_stage(void)
{
    TigFileList files;
    tig_file_list_create(&files, "save\\MdrnAuto*");
    for (unsigned int index = 0; index < files.count; index++) {
        char path[TIG_MAX_PATH];
        if (snprintf(path, sizeof(path), "save\\%s", files.entries[index].path) >= (int)sizeof(path)) {
            continue;
        }
        tig_file_remove(path);
    }
    tig_file_list_destroy(&files);
}

static void autosave_prune(AutosaveKind kind, int newest)
{
    int keep = kind == AUTOSAVE_QUICK ? modern_saves_kept(MODERN_QUICK_SAVES_KEY)
        : kind == AUTOSAVE_PERIODIC ? modern_saves_kept(MODERN_PERIODIC_SAVES_KEY)
                                    : AUTOSAVE_KEEP;
    GameSaveList saves;
    gamelib_savelist_create(&saves);
    for (unsigned int index = 0; index < saves.count; index++) {
        int generation = autosave_generation(saves.names[index], kind);
        if (generation < 0) continue;
        int newer_count = 0;
        int age = (newest - generation + AUTOSAVE_GENERATIONS) % AUTOSAVE_GENERATIONS;
        for (unsigned int other = 0; other < saves.count; other++) {
            int other_generation = autosave_generation(saves.names[other], kind);
            if (other_generation >= 0
                && (newest - other_generation + AUTOSAVE_GENERATIONS) % AUTOSAVE_GENERATIONS < age) {
                newer_count++;
            }
        }
        if (newer_count >= keep && !gamelib_delete(saves.names[index])) {
            tig_debug_printf("modern_autosave: could not remove %s\n", saves.names[index]);
        }
    }
    gamelib_savelist_destroy(&saves);
}

/* Quick and periodic saves carry the real date and time, which is what tells
 * several of them apart in the load menu. */
static bool autosave_describe(AutosaveKind kind, const char* name, char* description, size_t capacity)
{
    char label[81];
    if (kind == AUTOSAVE_EVENT) {
        MesFileEntry entry = { 0 };
        entry.num = 5056;
        mes_get_msg(mainmenu_ui_mes_file(), &entry);
        if (entry.str == NULL || entry.str[0] == '\0') return false;
        snprintf(description, capacity, "%.80s %s", entry.str, name + 5);
    } else {
        SDL_Time now;
        SDL_DateTime date;
        modern_ui_save_label(kind == AUTOSAVE_QUICK, label, sizeof(label));
        if (SDL_GetCurrentTime(&now) && SDL_TimeToDateTime(now, &date, true)) {
            snprintf(description, capacity, "%s %02d%02d%02d-%02d%02d%02d", label,
                date.year % 100, date.month, date.day, date.hour, date.minute, date.second);
        } else {
            snprintf(description, capacity, "%s %s", label, name + 5);
        }
    }
    for (char* ch = description; *ch != '\0'; ch++) {
        if (strchr("\\/:*?\"<>|", *ch) != NULL || (unsigned char)*ch < 32) *ch = ' ';
    }
    return true;
}

static bool autosave_move(const char* source, const char* destination)
{
    if (tig_file_rename(source, destination) == 0) return true;
    gamelib_save_log("save_retry", "autosave_rename");
    SDL_Delay(25);
    return tig_file_rename(source, destination) == 0;
}

static bool autosave_write(AutosaveKind kind)
{
    GameSaveList saves;
    int newest = -1;
    int generation;
    char name[9];
    char description[96];
    char source[TIG_MAX_PATH];
    char destination[TIG_MAX_PATH];
    bool success = false;

    gamelib_savelist_create(&saves);
    for (unsigned int index = 0; index < saves.count; index++) {
        int candidate = autosave_generation(saves.names[index], kind);
        if (candidate >= 0 && (newest < 0 || autosave_newer(candidate, newest))) newest = candidate;
    }
    gamelib_savelist_destroy(&saves);
    generation = (newest + 1) % AUTOSAVE_GENERATIONS;
    for (int attempts = 0; attempts < AUTOSAVE_GENERATIONS; attempts++) {
        TigFileList files;
        autosave_name(generation, kind, name);
        snprintf(source, sizeof(source), "save\\%s*", name);
        tig_file_list_create(&files, source);
        bool available = files.count == 0;
        tig_file_list_destroy(&files);
        if (available) break;
        generation = (generation + 1) % AUTOSAVE_GENERATIONS;
        if (attempts == AUTOSAVE_GENERATIONS - 1) {
            mainmenu_ui_feedback_saving_failed();
            return false;
        }
    }

    if (!autosave_describe(kind, name, description, sizeof(description))) {
        mainmenu_ui_feedback_saving_failed();
        return false;
    }

    gamelib_save_log("autosave_begin", name);
    autosave_running = true;
    autosave_remove_stage();
    if (!gamelib_save(autosave_stage, description)) goto done;
    for (unsigned int index = 0; index < sizeof(autosave_extensions) / sizeof(autosave_extensions[0]); index++) {
        snprintf(source, sizeof(source), "save\\%s%s", autosave_stage, autosave_extensions[index]);
        snprintf(destination, sizeof(destination), "save\\%s%s", name, autosave_extensions[index]);
        if (!autosave_move(source, destination)) goto done;
    }
    // Publishing the metadata last keeps incomplete archives out of the load menu.
    snprintf(source, sizeof(source), "save\\%s%s.gsi", autosave_stage, description);
    snprintf(destination, sizeof(destination), "save\\%s%s.gsi", name, description);
    if (!autosave_move(source, destination)) goto done;
    success = true;
    autosave_prune(kind, generation);

done:
    if (!success) {
        for (unsigned int index = 0; index < sizeof(autosave_extensions) / sizeof(autosave_extensions[0]); index++) {
            snprintf(destination, sizeof(destination), "save\\%s%s", name, autosave_extensions[index]);
            tig_file_remove(destination);
        }
        tig_debug_printf("modern_autosave: save failed; existing saves preserved\n");
        mainmenu_ui_feedback_saving_failed();
    }
    autosave_remove_stage();
    gamelib_save_log(success ? "autosave_success" : "autosave_failure", name);
    autosave_running = false;
    return success;
}

void modern_autosave_reset(void)
{
    autosave_pending = false;
    periodic_elapsed = 0;
    periodic_idle = 0;
    periodic_ticking = false;
}

/* The caller decides when a quick save is allowed; unlike the automatic
 * kinds it may be made during the player's own combat turn. */
bool modern_quick_save(void)
{
    return !autosave_running && autosave_write(AUTOSAVE_QUICK);
}

/* Finds the player's newest quick save, never an automatic one. Earlier
 * versions kept their only quick save in SlotAuto. */
bool modern_quick_save_latest(char* name, size_t capacity)
{
    GameSaveList saves;
    int newest = -1;
    bool found = false;
    gamelib_savelist_create(&saves);
    for (unsigned int index = 0; index < saves.count; index++) {
        int generation = autosave_generation(saves.names[index], AUTOSAVE_QUICK);
        bool better = generation >= 0 ? newest < 0 || autosave_newer(generation, newest)
                                      : !found && strncmp(saves.names[index], "SlotAuto", 8) == 0;
        if (!better) continue;
        newest = generation;
        snprintf(name, capacity, "%s", saves.names[index]);
        found = true;
    }
    gamelib_savelist_destroy(&saves);
    return found;
}

/* An unattended game would otherwise replace every periodic save with copies
 * of the same moment. */
static bool periodic_player_active(void)
{
    static TigMouseState last_mouse;
    static int64_t last_location;
    TigMouseState mouse = { 0 };
    int64_t pc = player_get_local_pc_obj();
    int64_t location = pc != OBJ_HANDLE_NULL ? obj_field_int64_get(pc, OBJ_F_LOCATION) : 0;
    tig_mouse_get_state(&mouse);
    bool active = mouse.x != last_mouse.x || mouse.y != last_mouse.y
        || mouse.flags != last_mouse.flags || location != last_location;
    last_mouse = mouse;
    last_location = location;
    return active;
}

/* Counts time actually played: menus, loading and long stalls add at most
 * one capped step, and absences stop the clock. */
static void periodic_tick(void)
{
    int minutes = modern_periodic_minutes();
    unsigned int interval = (unsigned int)minutes * 60 * 1000;
    if (minutes == 0 || modern_tutorial_active() || tig_net_is_active()) {
        periodic_elapsed = 0;
        periodic_ticking = false;
        return;
    }

    unsigned int step = periodic_ticking ? (unsigned int)tig_timer_elapsed(periodic_ticked_at) : 0;
    if (step > PERIODIC_TICK_MAX) step = PERIODIC_TICK_MAX;
    tig_timer_now(&periodic_ticked_at);
    periodic_ticking = true;

    if (periodic_player_active()) periodic_idle = 0;
    else if (periodic_idle < PERIODIC_IDLE_MAX) periodic_idle += step;
    if (periodic_idle < PERIODIC_IDLE_MAX && periodic_elapsed < interval) periodic_elapsed += step;

    if (periodic_elapsed < interval || autosave_pending || !autosave_safe() || !autosave_sectors_ready()) return;
    gamelib_save_log("autosave_request", "periodic");
    // After a failure wait before trying again instead of saving every frame.
    periodic_elapsed = autosave_write(AUTOSAVE_PERIODIC) ? 0 : interval - PERIODIC_RETRY;
}

void modern_autosave_after_combat(void)
{
    if (!settings_get_value(&settings, MODERN_AUTOSAVE_KEY) || modern_tutorial_active() || gamelib_in_reset() || gamelib_in_load() || gamelib_in_save() || teleport_is_teleporting()) return;
    gamelib_save_log("autosave_request", "after_combat_deferred");
    autosave_pending = true;
    tig_timer_now(&autosave_requested_at);
}

static void autosave_try_write(void)
{
    if (!autosave_sectors_ready()) {
        if (!autosave_pending) gamelib_save_log("autosave_deferred", "sector_busy");
        autosave_pending = true;
        tig_timer_now(&autosave_requested_at);
        return;
    }
    autosave_pending = false;
    autosave_write(AUTOSAVE_EVENT);
}

void modern_autosave_before_combat(void)
{
    gamelib_save_log("autosave_request", "before_combat");
    if (settings_get_value(&settings, MODERN_AUTOSAVE_KEY) && autosave_safe()) {
        autosave_try_write();
    } else {
        gamelib_save_log("autosave_skipped", "unsafe_state");
    }
}

void modern_autosave_before_map_change(void)
{
    gamelib_save_log("autosave_request", "before_map_change");
    if (settings_get_value(&settings, MODERN_AUTOSAVE_KEY) && autosave_safe()) {
        autosave_try_write();
    } else {
        gamelib_save_log("autosave_skipped", "unsafe_state");
    }
}

void modern_autosave_tick(void)
{
    if (!settings_get_value(&settings, MODERN_AUTOSAVE_KEY) || modern_tutorial_active()) autosave_pending = false;
    if (autosave_pending && tig_timer_elapsed(autosave_requested_at) >= 1000 && autosave_safe()) {
        autosave_try_write();
    }
    periodic_tick();
}
