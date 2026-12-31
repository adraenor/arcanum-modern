#ifndef ARCANUM_UI_MODERN_DEATH_SCENE_H_
#define ARCANUM_UI_MODERN_DEATH_SCENE_H_

#include <SDL3/SDL.h>

// The grave on a windy evening, in place of its still picture. False when one of
// its pictures is missing or cannot be read, or when there is no graphics card to
// draw it; nothing is kept then.
bool modern_death_scene_load(SDL_Renderer* renderer);

// Draws the scene of this moment over the whole output, in its own pixels.
void modern_death_scene_draw(SDL_Renderer* renderer, int width, int height);

void modern_death_scene_release(void);

#endif
