/* Plays generated Bink files through the game's movie call, the real player,
 * FFmpeg and SDL. Only the game library is replaced, because it needs game
 * data to start. Run it in an empty directory. */
#undef NDEBUG
#include <assert.h>
#include <stdio.h>
#include <string.h>

#include <libavformat/avformat.h>
#include <tig/tig.h>

static int test_open(AVFormatContext** format, const char* path, const AVInputFormat* input, AVDictionary** options);
static void test_close(AVFormatContext** format);
static bool test_path_info(const char* path, SDL_PathInfo* info);
static Sint64 test_texture_limit(SDL_PropertiesID props, const char* name, Sint64 fallback);
static bool test_picture(SDL_Renderer* renderer, int width, int height, SDL_RendererLogicalPresentation mode);
static bool test_sound(SDL_AudioStream* stream, const void* data, int length);
static bool test_extract(const char* path, char* physical);
static SDL_Window* test_focus(void);
static void test_detach(SDL_Thread* thread);
static void test_poll(void);

#define avformat_open_input test_open
#define avformat_close_input test_close
#define SDL_GetPathInfo test_path_info
#define SDL_DetachThread test_detach
#define SDL_UpdateJoysticks test_poll
#define SDL_GetNumberProperty test_texture_limit
#include "../source/src/ui/modern_movie_file.c"
#undef SDL_GetPathInfo
#undef SDL_DetachThread
#undef SDL_UpdateJoysticks
#undef SDL_GetNumberProperty
#define SDL_SetRenderLogicalPresentation test_picture
#define SDL_PutAudioStreamData test_sound
#define SDL_GetKeyboardFocus test_focus
#include "../source/src/ui/modern_movie.c"
#undef SDL_SetRenderLogicalPresentation
#undef SDL_PutAudioStreamData
#undef SDL_GetKeyboardFocus
#undef avformat_open_input
#undef avformat_close_input
#define tig_file_extract test_extract
#include "../source/src/game/gmovie.c"
#undef tig_file_extract

enum { ORIGINAL_WIDTH = 320,
    ORIGINAL_HEIGHT = 240,
    WIDTH = 1600,
    HEIGHT = 800 };

typedef enum Damage {
    INTACT,
    TRUNCATED,
    BAD_AUDIO,
    NOT_BINK,
    EMPTY,
    TRAILING_DATA,
} Damage;

static SDL_ThreadID main_thread;
static SDL_Window* window;
static SDL_Renderer* window_renderer;
static int (*player)(const char*, TigMovieFlags, int);
static SDL_Semaphore* release;
static SDL_AtomicInt still_open, replacement_opens;
/* A worker that was given up may still read these. */
static SDL_AtomicInt hang_open, hang_lookup, slow_ms;
static Sint64 texture_limit;
static bool original_missing, skip_movie;
static int track;
static void (*observe_input)(void*, const SDL_Event*);
static void* observe_context;
static SDL_Joystick* pad;
static SDL_AtomicInt press_while_opening, polls;
static bool hold_button;
static int shown_width, shown_height, pictures, sounds, extractions, gsound_locks, silences;

static void test_poll(void)
{
    SDL_UpdateJoysticks();
    SDL_AddAtomicInt(&polls, 1);
}

static void press(bool down)
{
    assert(SDL_SetJoystickVirtualButton(pad, SDL_GAMEPAD_BUTTON_SOUTH, down));
}

/* Lasts until the waiting game has looked at the controller, however slow the
 * machine is. The second look surely began after the change. */
static void press_until_polled(bool down)
{
    press(down);
    int seen = SDL_GetAtomicInt(&polls);
    for (int i = 0; i < 100 && SDL_GetAtomicInt(&polls) < seen + 2; i++) {
        SDL_Delay(5);
    }
}

static int test_open(AVFormatContext** format, const char* path, const AVInputFormat* input, AVDictionary** options)
{
    if (strcmp(path, "original.bik") != 0) {
        assert(SDL_GetCurrentThreadID() != main_thread);
        SDL_AddAtomicInt(&replacement_opens, 1);
        if (SDL_GetAtomicInt(&press_while_opening)) {
            press_until_polled(true);
            if (!hold_button) {
                press_until_polled(false);
            }
        }
        if (SDL_GetAtomicInt(&hang_open)) {
            SDL_WaitSemaphore(release);
        }
        SDL_Delay(SDL_GetAtomicInt(&slow_ms));
    }
    int result = avformat_open_input(format, path, input, options);
    if (result >= 0) {
        SDL_AddAtomicInt(&still_open, 1);
    }
    return result;
}

static void test_close(AVFormatContext** format)
{
    if (*format != NULL) {
        SDL_AddAtomicInt(&still_open, -1);
    }
    avformat_close_input(format);
}

static bool test_path_info(const char* path, SDL_PathInfo* info)
{
    assert(SDL_GetCurrentThreadID() != main_thread);
    if (SDL_GetAtomicInt(&hang_lookup)) {
        SDL_WaitSemaphore(release);
    }
    SDL_Delay(SDL_GetAtomicInt(&slow_ms));
    return SDL_GetPathInfo(path, info);
}

/* SDL still uses a thread while detaching it, so the worker must not end first. */
static void test_detach(SDL_Thread* thread)
{
    SDL_Delay(20);
    assert(SDL_GetAtomicInt(&movie_file_busy));
    SDL_DetachThread(thread);
}

static Sint64 test_texture_limit(SDL_PropertiesID props, const char* name, Sint64 fallback)
{
    return texture_limit != 0 ? texture_limit : SDL_GetNumberProperty(props, name, fallback);
}

static bool test_picture(SDL_Renderer* renderer, int width, int height, SDL_RendererLogicalPresentation mode)
{
    if (mode == SDL_LOGICAL_PRESENTATION_LETTERBOX) {
        shown_width = width;
        shown_height = height;
        pictures++;
    }
    return SDL_SetRenderLogicalPresentation(renderer, width, height, mode);
}

static bool test_sound(SDL_AudioStream* stream, const void* data, int length)
{
    sounds++;
    return SDL_PutAudioStreamData(stream, data, length);
}

static bool test_extract(const char* path, char* physical)
{
    assert(strcmp(path, "movies\\test.bik") == 0);
    strcpy(physical, "original.bik");
    extractions++;
    return !original_missing;
}

void tig_movie_set_player(int (*function)(const char*, TigMovieFlags, int)) { player = function; }
int tig_movie_play(const char* path, TigMovieFlags flags, int sound_track) { return player(path, flags, sound_track); }
int tig_video_renderer_get(SDL_Renderer** result)
{
    *result = window_renderer;
    return TIG_OK;
}
int tig_video_fade(tig_color_t color, int steps, float duration, TigFadeFlags flags)
{
    (void)color;
    (void)steps;
    (void)duration;
    (void)flags;
    return TIG_OK;
}
void tig_ping(void)
{
    SDL_Event event;
    while (SDL_PollEvent(&event)) {
        if (observe_input != NULL) {
            observe_input(observe_context, &event);
        }
    }
    /* The player waits for a held button to come up after a skip. */
    if (pad != NULL && observe_input != NULL && SDL_GetAtomicInt(&press_while_opening)) {
        press(false);
    }
}
void tig_message_set_movie_input(void (*observe)(void*, const SDL_Event*), void* context)
{
    observe_input = observe;
    observe_context = context;
}
static SDL_Window* test_focus(void) { return window; }
int tig_message_dequeue(TigMessage* message)
{
    (void)message;
    return TIG_ERR_GENERIC;
}
int tig_message_post_quit(int code)
{
    (void)code;
    return TIG_OK;
}
bool tig_kb_is_key_pressed(SDL_Scancode key)
{
    (void)key;
    return false;
}
void tig_window_invalidate_rect(TigRect* rect) { (void)rect; }
bool mes_load(const char* path, mes_file_handle_t* handle)
{
    (void)path;
    (void)handle;
    return false;
}
bool mes_unload(mes_file_handle_t handle)
{
    (void)handle;
    return true;
}
bool mes_search(mes_file_handle_t handle, MesFileEntry* entry)
{
    (void)handle;
    (void)entry;
    return false;
}
void gsound_lock(void)
{
    assert(gsound_locks++ == 0);
    silences++;
}
void gsound_unlock(void) { assert(--gsound_locks == 0); }
bool modern_tutorial_skip_movie(const char* path)
{
    (void)path;
    return skip_movie;
}
void modern_ui_gamepad_barrier(void) { }

static void put(Uint8** out, Uint32 value)
{
    for (int i = 0; i < 4; i++) {
        *(*out)++ = (Uint8)(value >> 8 * i);
    }
}

/* Two pictures of one colour each, with one sound block per track in front.
 * Tracks are numbered from 0, and only the first one is ever damaged. */
static void write_movie(const char* path, int width, int height, int tracks, Damage damage)
{
    enum { COUNT = 2 };
    Uint8 data[512] = { 0 };
    Uint8* out = data;
    /* A sound block states its decoded size; without the rest it is damaged. */
    Uint32 sound_size[2] = { damage == BAD_AUDIO ? 4 : 72, 72 };
    Uint32 all_sound = 0;
    for (int i = 0; i < tracks; i++) {
        all_sound += sound_size[i];
    }
    Uint32 frame_size = 16 + 4 * tracks;
    Uint32 header = 48 + 12 * tracks + 4 * COUNT;
    Uint32 total = header + COUNT * frame_size + all_sound;
    put(&out, MKTAG('B', 'I', 'K', 'k'));
    put(&out, total - 8);
    put(&out, COUNT);
    put(&out, frame_size + all_sound);
    put(&out, COUNT);
    put(&out, width);
    put(&out, height);
    put(&out, 30);
    put(&out, 1);
    put(&out, 0);
    put(&out, tracks);
    put(&out, 0);
    for (int i = 0; i < tracks; i++) {
        put(&out, 1920);
    }
    for (int i = 0; i < tracks; i++) {
        put(&out, 8000);
    }
    for (int i = 0; i < tracks; i++) {
        put(&out, i);
    }
    put(&out, header | 1);
    put(&out, (header + frame_size + all_sound) | 1);
    for (int i = 0; i < COUNT; i++) {
        for (int j = 0; j < tracks; j++) {
            put(&out, i == 0 ? sound_size[j] : 0);
            if (i == 0) {
                put(&out, 1920);
                out += sound_size[j] - 4;
            }
        }
        put(&out, 0);
        put(&out, 1 | (100 << 1));
        put(&out, 257);
        put(&out, 257);
    }
    assert((Uint32)(out - data) == total);

    if (damage == NOT_BINK) {
        memset(data, 'x', total);
    }
    size_t length = damage == EMPTY ? 0 : damage == TRUNCATED ? total - 1
        : damage == TRAILING_DATA                             ? total + 9
                                                              : total;
    assert(SDL_SaveFile(path, data, length));
}

#define REPLACEMENT "modern-ui/hd-movies/test.bik"

static void add(int tracks, Damage damage)
{
    write_movie(REPLACEMENT, WIDTH, HEIGHT, tracks, damage);
}

static void reset(void)
{
    SDL_RemovePath(REPLACEMENT);
    SDL_SetAtomicInt(&hang_open, 0);
    SDL_SetAtomicInt(&hang_lookup, 0);
    texture_limit = 0;
    track = 0;
}

/* Shows the movie once and returns how long it took, in milliseconds. */
static Uint64 play(void)
{
    shown_width = shown_height = pictures = sounds = extractions = silences = 0;
    SDL_SetAtomicInt(&replacement_opens, 0);
    Uint64 start = SDL_GetTicks();
    gmovie_play_path("movies\\test.bik", GAME_MOVIE_NO_FINAL_FLIP, track);
    assert(gsound_locks == 0 && prepared_start == 0);
    return SDL_GetTicks() - start;
}

static void expect(int line, bool original, int opens)
{
    int width = original ? ORIGINAL_WIDTH : WIDTH;
    play();
    if (shown_width != width || pictures != 2 || extractions != original
        || SDL_GetAtomicInt(&replacement_opens) != opens || SDL_GetAtomicInt(&still_open) != 0) {
        fprintf(stderr, "line %d: showed %dx%d, %d pictures, %d opens, %d extractions; expected width %d, %d opens\n",
            line, shown_width, shown_height, pictures, SDL_GetAtomicInt(&replacement_opens), extractions,
            width, opens);
        abort();
    }
}

/* A replacement is opened exactly once. */
#define EXPECT_REPLACEMENT() expect(__LINE__, false, 1)
#define EXPECT_ORIGINAL(opens) expect(__LINE__, true, opens)

static void check_choice(void)
{
    /* Without a file, or with the setting off, only the original plays. */
    reset();
    EXPECT_ORIGINAL(0);
    add(0, INTACT);
    EXPECT_REPLACEMENT();
    assert(modern_media_set(false));
    EXPECT_ORIGINAL(0);
    assert(modern_media_set(true));
    reset();

    /* A missing original leaves the game's sound alone; a replacement plays. */
    original_missing = true;
    play();
    assert(pictures == 0 && silences == 0);
    add(0, INTACT);
    play();
    assert(pictures == 2 && silences == 1 && extractions == 0);
    original_missing = false;

    /* A replacement prepared for a skipped movie is closed. */
    skip_movie = true;
    play();
    assert(pictures == 0 && SDL_GetAtomicInt(&still_open) == 0);
    skip_movie = false;
}

static void check_damage(void)
{
    static const Damage kinds[] = { TRUNCATED, BAD_AUDIO, NOT_BINK, EMPTY };
    for (size_t i = 0; i < SDL_arraysize(kinds); i++) {
        reset();
        add(1, kinds[i]);
        EXPECT_ORIGINAL(1);
    }
    add(0, TRAILING_DATA);
    EXPECT_REPLACEMENT();

    /* The renderer cannot show the replacement. */
    texture_limit = 400;
    EXPECT_ORIGINAL(1);
}

/* Only the requested sound track is checked and played. */
static void check_sound_track(void)
{
    reset();
    add(1, INTACT);
    EXPECT_REPLACEMENT();
    assert(sounds == 1);
    track = 1;
    EXPECT_REPLACEMENT();
    assert(sounds == 0);
    add(2, BAD_AUDIO);
    EXPECT_REPLACEMENT();
    assert(sounds == 1);
    track = 0;
    EXPECT_ORIGINAL(1);
}

/* A button pressed while the replacement opens skips the movie that follows. */
static void check_skip(void)
{
    SDL_VirtualJoystickDesc desc;
    SDL_INIT_INTERFACE(&desc);
    desc.type = SDL_JOYSTICK_TYPE_GAMEPAD;
    desc.nbuttons = SDL_GAMEPAD_BUTTON_COUNT;
    desc.button_mask = (1u << SDL_GAMEPAD_BUTTON_COUNT) - 1;
    desc.name = "Movie skip test";
    assert(SDL_InitSubSystem(SDL_INIT_GAMEPAD));
    SDL_JoystickID id = SDL_AttachVirtualJoystick(&desc);
    pad = SDL_OpenJoystick(id);
    assert(pad != NULL);

    /* Tapped or held, and with the original after a damaged replacement. */
    SDL_SetAtomicInt(&press_while_opening, 1);
    for (int i = 0; i < 4; i++) {
        reset();
        add(0, i & 1 ? TRUNCATED : INTACT);
        hold_button = i & 2;
        play();
        assert(pictures < 2 && extractions == (i & 1));
        press(false);
        tig_ping();
    }
    SDL_SetAtomicInt(&press_while_opening, 0);

    /* A button held since the previous screen does not. */
    reset();
    add(0, INTACT);
    press(true);
    tig_ping();
    EXPECT_REPLACEMENT();

    SDL_CloseJoystick(pad);
    pad = NULL;
    assert(SDL_DetachVirtualJoystick(id));
    SDL_QuitSubSystem(SDL_INIT_GAMEPAD);
}

static void wait_for_worker(void)
{
    for (int i = 0; i < 500 && SDL_GetAtomicInt(&movie_file_busy); i++) {
        SDL_Delay(10);
    }
    assert(!SDL_GetAtomicInt(&movie_file_busy) && !SDL_GetAtomicInt(&still_open));
}

static void expect_timeout(void)
{
    Uint64 elapsed = play();
    fprintf(stderr, "fallback after %d ms\n", (int)elapsed);
    assert(shown_width == ORIGINAL_WIDTH && pictures == 2);
    assert(elapsed >= 2000 && elapsed < 3500);
}

static void check_time_limit(void)
{
    enum { OPEN, LOOKUP, MISSING, ROUNDS };
    for (int round = 0; round < ROUNDS; round++) {
        reset();
        if (round != MISSING) {
            add(0, INTACT);
        }
        SDL_SetAtomicInt(&hang_open, round == OPEN);
        SDL_SetAtomicInt(&hang_lookup, round != OPEN);
        expect_timeout();
        /* The disk still hangs: later movies do not wait again. */
        assert(play() < 1500 && shown_width == ORIGINAL_WIDTH && pictures == 2);
        SDL_SignalSemaphore(release);
        wait_for_worker();
        SDL_SetAtomicInt(&hang_open, 0);
        SDL_SetAtomicInt(&hang_lookup, 0);
        if (round != MISSING) {
            EXPECT_REPLACEMENT();
        } else {
            EXPECT_ORIGINAL(0);
        }
    }

    /* Lookup and opening share the limit: neither is too slow by itself. */
    reset();
    add(0, INTACT);
    SDL_SetAtomicInt(&slow_ms, 1200);
    expect_timeout();
    wait_for_worker();
    SDL_SetAtomicInt(&slow_ms, 300);
    EXPECT_REPLACEMENT();
    SDL_SetAtomicInt(&slow_ms, 0);
}

/* The player quits while a file still hangs, and the disk answers later. */
static void check_quit(void)
{
    reset();
    add(0, INTACT);
    SDL_SetAtomicInt(&hang_open, 1);
    expect_timeout();
    SDL_DestroyRenderer(window_renderer);
    SDL_DestroyWindow(window);
    SDL_Quit();
    SDL_SignalSemaphore(release);
    wait_for_worker();
}

int main(void)
{
    assert(SDL_CreateDirectory("modern-ui/hd-movies"));
    write_movie("original.bik", ORIGINAL_WIDTH, ORIGINAL_HEIGHT, 0, INTACT);

    main_thread = SDL_GetCurrentThreadID();
    release = SDL_CreateSemaphore(0);
    assert(release != NULL);
    SDL_SetHint(SDL_HINT_VIDEO_DRIVER, "dummy");
    SDL_SetHintWithPriority(SDL_HINT_RENDER_DRIVER, "software", SDL_HINT_OVERRIDE);
    SDL_SetHint(SDL_HINT_AUDIO_DRIVER, "dummy");
    assert(SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO));
    assert(SDL_CreateWindowAndRenderer("movies", 800, 600, SDL_WINDOW_RESIZABLE, &window, &window_renderer));
    modern_movie_init();

    check_choice();
    check_damage();
    check_sound_track();
    check_skip();
    check_time_limit();
    check_quit();

    reset();
    SDL_DestroySemaphore(release);
    puts("PASS: replacement movies, damaged files, sound tracks, skipping, shared time limit and fallback");
    return 0;
}
