/* Test the Win64 calling convention and argument constants on Linux.
 * These stubs are not a test of the actual Windows VM implementation. */
#include <stdint.h>
#include <stddef.h>
#define MS_ABI __attribute__((ms_abi))
static unsigned char memory[4096];
static int live;
MS_ABI uintptr_t VirtualAlloc(uintptr_t address, uintptr_t size, uint32_t flags, uint32_t protection) {
    if (address || size != sizeof(memory) || flags != 0x3000 || protection != 4 || live) return 0;
    live = 1;
    return (uintptr_t)memory;
}
MS_ABI int32_t VirtualFree(uintptr_t address, uintptr_t size, uint32_t flags) {
    if (address != (uintptr_t)memory || size || flags != 0x8000 || !live) return 0;
    live = 0;
    return 1;
}
extern MS_ABI uintptr_t tick_mapping_open(uintptr_t);
extern MS_ABI uint32_t tick_mapping_close(uintptr_t,uintptr_t);
int main(void) {
    if (tick_mapping_open(0)) return 1;
    uintptr_t address = tick_mapping_open(sizeof(memory));
    if (address != (uintptr_t)memory || !live) return 2;
    if (tick_mapping_open(sizeof(memory))) return 3;
    if (!tick_mapping_close(address,sizeof(memory)) || live) return 4;
    if (tick_mapping_close(address,sizeof(memory))) return 5;
    return 0;
}
