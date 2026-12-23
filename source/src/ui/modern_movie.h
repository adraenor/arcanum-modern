#ifndef ARCANUM_MODERN_MOVIE_H
#define ARCANUM_MODERN_MOVIE_H

#include <stdbool.h>

void modern_movie_init(void);
int modern_movie_check(void);
// Opens and checks a replacement for the next movie. Returns false within two
// seconds if the original should play instead. Presses made meanwhile still count
// for whichever movie follows. Cancel if none does.
bool modern_movie_prepare(const char* path, int sound_track);
void modern_movie_cancel(void);

#endif
