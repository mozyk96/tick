#include <stdint.h>
#include <stddef.h>
#include <string.h>

static _Alignas(4096) unsigned char memory[4096];
static uint32_t live, closed, attempted;

uintptr_t tick_mapping_open(size_t size) {
    if (live || size != sizeof memory) return 0;
    memset(memory, 0, sizeof memory);
    live = 1;
    return (uintptr_t)memory;
}

uint32_t tick_mapping_close(uintptr_t base, size_t size) {
    ++attempted;
    if (!live || base != (uintptr_t)memory || size != sizeof memory) return 0;
    live = 0;
    ++closed;
    return 1;
}

uint32_t fixture_live(void) { return live; }
uint32_t fixture_closed(void) { return closed; }
uint32_t fixture_attempted(void) { return attempted; }
