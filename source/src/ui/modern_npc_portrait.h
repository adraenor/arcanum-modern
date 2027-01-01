#ifndef ARCANUM_UI_MODERN_NPC_PORTRAIT_H_
#define ARCANUM_UI_MODERN_NPC_PORTRAIT_H_

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// Numbers of optional NPC portraits: this plus the NPC's description number.
// They are never stored: objects and saved games keep their own portrait.
#define MODERN_NPC_PORTRAIT_FIRST 1000000

// True if the folder for optional NPC portraits is there and replacement media is on.
bool modern_npc_portraits_installed(void);

// The number of the picture for this NPC in the loaded module, or 0 if there is none.
int modern_npc_portrait_get(int64_t obj);

// The picture of a number returned by modern_npc_portrait_get.
bool modern_npc_portrait_path(int number, char* path, size_t size);

#endif
