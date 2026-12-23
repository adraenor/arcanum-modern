#ifndef ARCANUM_GAME_TEXT_LIMIT_H_
#define ARCANUM_GAME_TEXT_LIMIT_H_

#include <stdbool.h>
#include <stddef.h>

#include "game/text_encoding_selection.h"

static inline bool game_text_selected_is_utf8(void)
{
    const char* env = SDL_getenv(GAME_TEXT_ENCODING_ENV);
    char configured[GAME_TEXT_ENCODING_NAME_CAPACITY] = "";
    if (!env || !*env) {
        game_text_read_configured_encoding(configured);
    }
    return game_text_encoding_is_utf8(game_text_select_encoding(env, configured));
}

/* Length left after cutting text to `limit` bytes. A UTF-8 character that
 * crosses the limit is dropped whole; other text is cut at the exact byte.
 * When length > limit, text[limit] must be readable. */
static inline size_t game_text_cut_length(const char* text, size_t length, size_t limit, bool utf8)
{
    if (length <= limit) return length;
    if (!utf8 || ((unsigned char)text[limit] & 0xC0) != 0x80) return limit;
    for (size_t back = 1; back <= 3 && back <= limit; back++) {
        unsigned char byte = (unsigned char)text[limit - back];
        if ((byte & 0xC0) == 0x80) continue;
        size_t width = byte >= 0xF0 && byte <= 0xF4 ? 4 : byte >= 0xE0 && byte <= 0xEF ? 3 : byte >= 0xC2 && byte <= 0xDF ? 2 : 1;
        return width > back ? limit - back : limit;
    }
    return limit;
}

#endif
