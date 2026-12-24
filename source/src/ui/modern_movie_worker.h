#ifndef ARCANUM_MODERN_MOVIE_WORKER_H
#define ARCANUM_MODERN_MOVIE_WORKER_H

#include <stdint.h>
#include "ui/modern_movie_file.h"

typedef enum MovieFileState {
    MOVIE_FILE_RUNNING, MOVIE_FILE_DONE, MOVIE_FILE_ABANDONED
} MovieFileState;

// Main thread only: start at most one worker. Poll until terminal; never touch
// an abandoned file again. DONE transfers ownership even if unusable.
MovieFile* movie_file_start(const char* path, int sound_track, int64_t texture_limit);
MovieFileState movie_file_poll(MovieFile* file, bool deadline);
bool movie_file_usable(MovieFile* file);
const char* movie_file_problem(MovieFile* file);

#endif
