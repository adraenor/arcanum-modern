/* Names an arrival save, which is also part of its file name: the place in the
 * game's own words, without the characters file systems refuse. Long places are
 * shortened so that "first" or "latest" stays visible in the load menu. */
#define ARRIVAL_PLACE_LETTERS 32

/* These systems only accept Unicode file names. A single-byte game encoding is
 * not one, so accented Latin letters lose their accent there. */
#if defined(_WIN32) || defined(__APPLE__)
#define ARRIVAL_PLAIN_LATIN true
#else
#define ARRIVAL_PLAIN_LATIN false
#endif

static void arrival_place_text(const char* place, bool plain, char* buffer, size_t capacity)
{
    static const char latin[] = "AAAAAAACEEEEIIIIDNOOOOO OUUUUYTsaaaaaaaceeeeiiiidnooooo ouuuuyty";
    char text[256], letters[ARRIVAL_PLACE_LETTERS + 1][5];
    int count = 0;
    from_encoding(floating_text_encoding(), place ? place : "", text, sizeof(text));
    for (const char* next = text; *next && count <= ARRIVAL_PLACE_LETTERS;) {
        const char* start = next;
        Uint32 letter = SDL_StepUTF8(&next, NULL);
        if (letter == 0x2019) letter = '\'';
        if (plain && letter >= 0xC0 && letter <= 0xFF) letter = (unsigned char)latin[letter - 0xC0];
        if (letter == 0xA0 || letter < 32 || (letter < 128 && strchr("\\/:*?\"<>|", (int)letter))) letter = ' ';
        if (letter == ' ' && (!count || letters[count - 1][0] == ' ')) continue;
        if (letter < 128) {
            letters[count][0] = (char)letter;
            letters[count][1] = 0;
        } else {
            memcpy(letters[count], start, next - start);
            letters[count][next - start] = 0;
        }
        count++;
    }
    bool shortened = count > ARRIVAL_PLACE_LETTERS;
    if (shortened) count = ARRIVAL_PLACE_LETTERS - 3;
    while (count && letters[count - 1][0] == ' ') count--;
    *buffer = 0;
    for (int index = 0; index < count; index++) SDL_strlcat(buffer, letters[index], capacity);
    if (shortened) SDL_strlcat(buffer, "...", capacity);
}

void modern_ui_arrival_label(const char* place, bool first, char* buffer, size_t capacity)
{
    char name[ARRIVAL_PLACE_LETTERS * 4 + 4], label[256];
    arrival_place_text(place, ARRIVAL_PLAIN_LATIN && floating_text_encoding() != GAME_TEXT_UTF8, name, sizeof(name));
    snprintf(label, sizeof(label), "%s - %s", name,
        first ? modern_ui_translate("premier passage", "first arrival")
              : modern_ui_translate("dernier passage", "latest arrival"));
    to_encoding(floating_text_encoding(), label, buffer, capacity);
}
