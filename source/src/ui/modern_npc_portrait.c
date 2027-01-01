#include "ui/modern_npc_portrait.h"

#include <limits.h>

#include <SDL3/SDL.h>

#include "game/gamelib.h"
#include "game/obj.h"
#include "ui/modern_media.h"

#define FOLDER "modern-ui/hd-npc-portraits"

bool modern_npc_portraits_installed(void)
{
    SDL_PathInfo info;
    return modern_media_enabled() && SDL_GetPathInfo(FOLDER, &info) && info.type == SDL_PATHTYPE_DIRECTORY;
}

bool modern_npc_portrait_path(int number, char* path, size_t size)
{
    if (number < MODERN_NPC_PORTRAIT_FIRST) return false;
    // Modules reuse description numbers for different people.
    int written = SDL_snprintf(path, size, FOLDER "/%s-%d.png",
        gamelib_loaded_module_name_get(), number - MODERN_NPC_PORTRAIT_FIRST);
    if (written < 0 || (size_t)written >= size) return false;
    SDL_strlwr(path);
    return true;
}

int modern_npc_portrait_get(int64_t obj)
{
    if (!modern_media_enabled()
        || obj == OBJ_HANDLE_NULL
        || obj_field_int32_get(obj, OBJ_F_TYPE) != OBJ_TYPE_NPC
        || (obj_field_int32_get(obj, OBJ_F_SPELL_FLAGS) & OSF_POLYMORPHED) != 0) {
        return 0;
    }
    int description = obj_field_int32_get(obj, OBJ_F_DESCRIPTION);
    if (description <= 0 || description > INT_MAX - MODERN_NPC_PORTRAIT_FIRST) return 0;

    char path[512];
    SDL_PathInfo info;
    int number = MODERN_NPC_PORTRAIT_FIRST + description;
    return modern_npc_portrait_path(number, path, sizeof(path))
            && SDL_GetPathInfo(path, &info) && info.type == SDL_PATHTYPE_FILE
        ? number : 0;
}
