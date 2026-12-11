#ifndef MODERN_ENCODING_H
#define MODERN_ENCODING_H

#include <SDL3/SDL.h>

static const unsigned short cp1252[32] = {
    0x20AC,0x81,0x201A,0x192,0x201E,0x2026,0x2020,0x2021,
    0x2C6,0x2030,0x160,0x2039,0x152,0x8D,0x17D,0x8F,
    0x90,0x2018,0x2019,0x201C,0x201D,0x2022,0x2013,0x2014,
    0x2DC,0x2122,0x161,0x203A,0x153,0x9D,0x17E,0x178};

static const Uint16 cp1250[128] = {
    0x20AC, 0xFFFD, 0x201A, 0xFFFD, 0x201E, 0x2026, 0x2020, 0x2021,
    0xFFFD, 0x2030, 0x0160, 0x2039, 0x015A, 0x0164, 0x017D, 0x0179,
    0xFFFD, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0xFFFD, 0x2122, 0x0161, 0x203A, 0x015B, 0x0165, 0x017E, 0x017A,
    0x00A0, 0x02C7, 0x02D8, 0x0141, 0x00A4, 0x0104, 0x00A6, 0x00A7,
    0x00A8, 0x00A9, 0x015E, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x017B,
    0x00B0, 0x00B1, 0x02DB, 0x0142, 0x00B4, 0x00B5, 0x00B6, 0x00B7,
    0x00B8, 0x0105, 0x015F, 0x00BB, 0x013D, 0x02DD, 0x013E, 0x017C,
    0x0154, 0x00C1, 0x00C2, 0x0102, 0x00C4, 0x0139, 0x0106, 0x00C7,
    0x010C, 0x00C9, 0x0118, 0x00CB, 0x011A, 0x00CD, 0x00CE, 0x010E,
    0x0110, 0x0143, 0x0147, 0x00D3, 0x00D4, 0x0150, 0x00D6, 0x00D7,
    0x0158, 0x016E, 0x00DA, 0x0170, 0x00DC, 0x00DD, 0x0162, 0x00DF,
    0x0155, 0x00E1, 0x00E2, 0x0103, 0x00E4, 0x013A, 0x0107, 0x00E7,
    0x010D, 0x00E9, 0x0119, 0x00EB, 0x011B, 0x00ED, 0x00EE, 0x010F,
    0x0111, 0x0144, 0x0148, 0x00F3, 0x00F4, 0x0151, 0x00F6, 0x00F7,
    0x0159, 0x016F, 0x00FA, 0x0171, 0x00FC, 0x00FD, 0x0163, 0x02D9
};

typedef enum GameTextEncoding {
    GAME_TEXT_CP1252,
    GAME_TEXT_CP1250,
    GAME_TEXT_UTF8,
} GameTextEncoding;

static GameTextEncoding game_text_encoding(void)
{
    const char* encoding = SDL_getenv("ARCANUM_GAME_ENCODING");
    if (!encoding) return GAME_TEXT_CP1252;
    if (SDL_strcasecmp(encoding, "windows-1250") == 0 || SDL_strcasecmp(encoding, "cp1250") == 0)
        return GAME_TEXT_CP1250;
    if (SDL_strcasecmp(encoding, "utf-8") == 0 || SDL_strcasecmp(encoding, "utf8") == 0)
        return GAME_TEXT_UTF8;
    return GAME_TEXT_CP1252;
}

static const Uint16* game_text_table(GameTextEncoding encoding)
{
    if (encoding == GAME_TEXT_CP1250) return cp1250;
    return NULL;
}

static bool append_utf8(char** dst, size_t* available, Uint32 codepoint)
{
    char bytes[4];
    size_t width = SDL_UCS4ToUTF8(codepoint, bytes) - bytes;
    if (width >= *available) return false;
    SDL_memcpy(*dst, bytes, width);
    *dst += width;
    *available -= width;
    return true;
}

/* Game resources and save fields stay in their configured encoding. The
 * native renderer and SDL text input use UTF-8 at the UI boundary. */
static void from_game(const char* src, char* dst, size_t capacity)
{
    if (!capacity) return;
    GameTextEncoding encoding = game_text_encoding();
    const Uint16* table = game_text_table(encoding);
    while (src && *src) {
        Uint32 codepoint;
        if (encoding == GAME_TEXT_UTF8) {
            codepoint = SDL_StepUTF8(&src, NULL);
            if (codepoint == 0xFEFF) continue;
        } else {
            unsigned byte = (unsigned char)*src++;
            if (table && byte >= 128) codepoint = table[byte - 128];
            else if (byte >= 128 && byte < 160) codepoint = cp1252[byte - 128];
            else codepoint = byte;
        }
        if (!append_utf8(&dst, &capacity, codepoint)) break;
    }
    *dst = 0;
}

static void to_game(const char* src, char* dst, size_t capacity)
{
    if (!capacity) return;
    GameTextEncoding encoding = game_text_encoding();
    const Uint16* table = game_text_table(encoding);
    while (*src && capacity > 1) {
        Uint32 c = SDL_StepUTF8(&src, NULL);
        if (c < 32 || (c >= 127 && c < 160) || c == 0xFEFF || c == 0xFFFD) continue;
        if (encoding == GAME_TEXT_UTF8) {
            if (!append_utf8(&dst, &capacity, c)) break;
            continue;
        }
        if (table && c >= 128) {
            size_t index = 0;
            while (index < 128 && table[index] != c) index++;
            if (index == 128) continue;
            c = 128 + index;
        } else if (c > 255) {
            size_t index = 0;
            while (index < SDL_arraysize(cp1252) && cp1252[index] != c) index++;
            if (index == SDL_arraysize(cp1252)) continue;
            c = 128 + index;
        }
        *dst++ = (char)c;
        capacity--;
    }
    *dst = 0;
}

#endif
