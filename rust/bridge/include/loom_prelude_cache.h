#ifndef LOOM_PRELUDE_CACHE_H
#define LOOM_PRELUDE_CACHE_H
#include "loom_bridge.h"
LoomBridgeAnswer loom_prelude_cache_open(uint64_t id, const uint8_t *_Nonnull input, size_t length);
LoomBridgeAnswer loom_prelude_cache_read(uint64_t id, const uint8_t *_Nonnull input, size_t length);
LoomBridgeAnswer loom_prelude_cache_write(uint64_t id, const uint8_t *_Nonnull input, size_t length);
LoomBridgeAnswer loom_prelude_cache_clean(uint64_t id, const uint8_t *_Nonnull input, size_t length);
#endif
