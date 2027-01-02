#ifndef ARCANUM_GAME_MODERN_AUTOSAVE_H_
#define ARCANUM_GAME_MODERN_AUTOSAVE_H_

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define MODERN_AUTOSAVE_KEY "modern autosave"
#define MODERN_QUICK_SAVES_KEY "modern quick saves"
#define MODERN_PERIODIC_MINUTES_KEY "modern periodic save minutes"
#define MODERN_PERIODIC_SAVES_KEY "modern periodic saves"
#define MODERN_ARRIVAL_SAVES_KEY "modern arrival saves"

#define MODERN_SAVES_KEPT_MIN 1
#define MODERN_SAVES_KEPT_MAX 50

typedef struct ModernSaveUsage {
    unsigned int saves;
    uint64_t bytes;
    uint64_t largest;
} ModernSaveUsage;

bool modern_autosave_is_slot(const char* name);
bool modern_arrival_is_slot(const char* name);
bool modern_quick_save(void);
bool modern_quick_save_latest(char* name, size_t capacity);
int modern_saves_kept(const char* key);
int modern_periodic_minutes(void);
int modern_periodic_minutes_step(int minutes, int direction);
void modern_save_usage(ModernSaveUsage* usage);
void modern_autosave_reset(void);
void modern_autosave_before_combat(void);
void modern_autosave_after_combat(void);
void modern_autosave_before_map_change(void);
void modern_autosave_tick(void);

#endif
