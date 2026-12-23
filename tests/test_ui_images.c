#include "ui/modern_ui_images.h"
#include <stdio.h>

static bool check(const char* path, int w, int h, const unsigned char* png, size_t size)
{
    size_t length = 0;
    void* original = SDL_LoadFile(path, &length);
    bool matches = original && length == size && SDL_memcmp(original, png, size) == 0;
    SDL_free(original);
    SDL_Surface* built_in = modern_ui_image("missing-ui-image.png", w, h, png, size);
    SDL_Surface* custom = modern_ui_image(path, w, h, NULL, 0);
    bool ok = matches && built_in && custom && built_in->w == w && built_in->h == h;
    SDL_DestroySurface(built_in);
    SDL_DestroySurface(custom);
    return ok;
}

int main(void)
{
    if (!check("game/modern-ui/character-panels.png", 1847, 851, modern_character_panels_png, modern_character_panels_png_size)
        || !check("game/modern-ui/character-sheet.png", 1774, 887, modern_character_sheet_png, modern_character_sheet_png_size)
        || !check("game/modern-ui/confirmation.png", 1472, 864, modern_confirmation_png, modern_confirmation_png_size)
        || !check("game/modern-ui/gamepad-wheel.png", 1536, 2048, modern_gamepad_wheel_png, modern_gamepad_wheel_png_size)
        || !check("game/modern-ui/inventory-actions.png", 2172, 724, modern_inventory_actions_png, modern_inventory_actions_png_size)
        || !check("game/modern-ui/inventory-rack.png", 1254, 1254, modern_inventory_rack_png, modern_inventory_rack_png_size)) {
        fprintf(stderr, "Interface artwork check failed: %s\n", SDL_GetError());
        return 1;
    }
    puts("PASS: stock PNG bytes, embedded decoding and external artwork");
    return 0;
}
