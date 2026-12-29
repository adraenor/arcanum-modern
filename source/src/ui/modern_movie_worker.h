#ifndef ARCANUM_MODERN_MOVIE_WORKER_H
#define ARCANUM_MODERN_MOVIE_WORKER_H

#include <stdint.h>
#include "ui/modern_movie_file.h"

typedef enum MovieFileState {
    MOVIE_FILE_RUNNING, MOVIE_FILE_DONE, MOVIE_FILE_ABANDONED
} MovieFileState;

// The sizes 800, 1080 and 1440, then the loose file.
enum {
    MOVIE_FILE_LOOSE = 3,
    MOVIE_FILE_VARIANTS
};

// Main thread only: start at most one worker. Poll until terminal; never touch
// an abandoned file again. DONE transfers ownership even if unusable.
MovieFile* movie_file_start(const char* path, int sound_track, int64_t texture_limit,
    int output_width, int output_height);
MovieFileState movie_file_poll(MovieFile* file, bool deadline);
bool movie_file_usable(MovieFile* file);
const char* movie_file_path(MovieFile* file, int variant);
// The usable file.
int movie_file_variant(MovieFile* file);
// Why this file was refused, or NULL.
const char* movie_file_problem(MovieFile* file, int variant);

#endif
