#ifndef ARCANUM_MODERN_MOVIE_FILE_H
#define ARCANUM_MODERN_MOVIE_FILE_H

#include <stdbool.h>

struct AVFormatContext;
struct AVPacket;

// An open replacement movie, already checked up to its first picture.
typedef struct MovieFile MovieFile;

// Opens and checks a replacement and keeps it open for the next movie. The same
// name in 800/, 1080/ or 1440/ beside it is preferred, whichever suits the screen.
// Returns false within two seconds if none is usable. Until then the files are
// only touched on a worker thread.
bool movie_file_prepare(const char* path, int sound_track);

// Hands the prepared file to the player, or returns NULL.
MovieFile* movie_file_take(void);

// Owned by the movie file. Read packets with movie_file_read only: the ones
// used for the check come first.
struct AVFormatContext* movie_file_format(MovieFile* file);
int movie_file_read(MovieFile* file, struct AVPacket* packet);
void movie_file_close(MovieFile* file);

#endif
