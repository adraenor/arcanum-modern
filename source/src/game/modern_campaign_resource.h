#ifndef MODERN_CAMPAIGN_RESOURCE_H
#define MODERN_CAMPAIGN_RESOURCE_H

#include "../../../shared/world_updates_codec.h"
#include <string.h>

/* Private queue value, never serialized or used as a slide.mes index. */
#define MODERN_SLIDE_SHROUDED_HILLS_UNRESOLVED (-2928)

/* Restrict repairs to known campaign resources. Other modules can reuse IDs. */
static inline bool modern_campaign_resource_matches(const char* module, const void* data,
    size_t size, const char* expected)
{
    static const char hex[] = "0123456789abcdef";
    uint8_t digest[32];
    if (!module || strcmp(module, "Arcanum") != 0) {
        return false;
    }
    rw_sha256(data, size, digest);
    for (size_t i = 0; i < sizeof(digest); ++i) {
        if (expected[2 * i] != hex[digest[i] >> 4] || expected[2 * i + 1] != hex[digest[i] & 15]) {
            return false;
        }
    }
    return true;
}

#endif
