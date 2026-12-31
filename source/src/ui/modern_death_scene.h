#ifndef ARCANUM_UI_MODERN_DEATH_SCENE_H_
#define ARCANUM_UI_MODERN_DEATH_SCENE_H_

#include <SDL3/SDL.h>

// Starts to read the pictures and to set the scene up beside the game, for a
// scene that is needed soon. Without it modern_death_scene_load() does it all.
void modern_death_scene_prepare(void);

// The grave on a windy evening, in place of its still picture. False when one of
// its pictures is missing or cannot be read, or when SDL draws without a graphics
// card; nothing is kept then.
bool modern_death_scene_load(SDL_Renderer* renderer);

// Draws the scene of this moment over the whole output, in its own pixels.
void modern_death_scene_draw(SDL_Renderer* renderer, int width, int height);

// Also ends a preparation that nobody used.
void modern_death_scene_release(void);

#endif
