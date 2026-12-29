#include "ui/modern_movie_worker.h"
#include <SDL3/SDL.h>
#include <tig/tig.h>

static MovieFile* movie_file_prepared;

bool movie_file_prepare(const char* path, int sound_track)
{
    SDL_Renderer* renderer;
    // Any previous prepared file must be closed before starting this budget.
    movie_file_close(movie_file_take());
    if (tig_video_renderer_get(&renderer) != TIG_OK) return false;
    Uint64 deadline = SDL_GetTicksNS() + 2 * SDL_NS_PER_SECOND;
    Sint64 texture_limit = SDL_GetNumberProperty(SDL_GetRendererProperties(renderer),
        SDL_PROP_RENDERER_MAX_TEXTURE_SIZE_NUMBER, 0);
    int output_width = 0, output_height = 0;
    SDL_GetRenderOutputSize(renderer, &output_width, &output_height);
    MovieFile* file = movie_file_start(path, sound_track, texture_limit, output_width, output_height);
    if (file == NULL) {
        SDL_Log("Replacement movie skipped: could not start worker");
        return false;
    }

    MovieFileState state;
    for (;;) {
        state = movie_file_poll(file, SDL_GetTicksNS() >= deadline);
        if (state != MOVIE_FILE_RUNNING) break;
        // Some controllers are only read when polled; preserve short presses.
        SDL_UpdateJoysticks();
        SDL_Delay(5);
    }
    if (state == MOVIE_FILE_ABANDONED) {
        SDL_Log("Replacement movie skipped: not ready within two seconds");
        return false;
    }
    for (int i = 0; i < MOVIE_FILE_VARIANTS; i++) {
        const char* problem = movie_file_problem(file, i);
        if (problem != NULL) SDL_Log("Replacement movie skipped: %s: %s", movie_file_path(file, i), problem);
    }
    if (!movie_file_usable(file)) {
        movie_file_close(file);
        return false;
    }
    SDL_Log("Replacement movie: %s for a %dx%d screen",
        movie_file_path(file, movie_file_variant(file)), output_width, output_height);
    movie_file_prepared = file;
    return true;
}

MovieFile* movie_file_take(void)
{
    MovieFile* file = movie_file_prepared;
    movie_file_prepared = NULL;
    return file;
}
