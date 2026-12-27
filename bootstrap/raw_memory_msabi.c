#include <stdint.h>
#include <stddef.h>

#define MS_ABI __attribute__((ms_abi))
extern MS_ABI uint8_t tick_raw_load8(uintptr_t);
extern MS_ABI uint16_t tick_raw_load16(uintptr_t);
extern MS_ABI uint32_t tick_raw_load32(uintptr_t);
extern MS_ABI uint64_t tick_raw_load64(uintptr_t);
extern MS_ABI void tick_raw_store8(uintptr_t, uint8_t);
extern MS_ABI void tick_raw_store16(uintptr_t, uint16_t);
extern MS_ABI void tick_raw_store32(uintptr_t, uint32_t);
extern MS_ABI void tick_raw_store64(uintptr_t, uint64_t);
extern MS_ABI void tick_raw_fence(void);
extern MS_ABI uint32_t tick_raw_atomic_exchange32(uintptr_t, uint32_t);
extern MS_ABI uint64_t tick_raw_atomic_exchange64(uintptr_t, uint64_t);
extern MS_ABI uint32_t tick_raw_atomic_add32(uintptr_t, uint32_t);
extern MS_ABI uint64_t tick_raw_atomic_add64(uintptr_t, uint64_t);
extern MS_ABI uint32_t tick_raw_atomic_cas32(uintptr_t, uint32_t, uint32_t);
extern MS_ABI uint64_t tick_raw_atomic_cas64(uintptr_t, uint64_t, uint64_t);
extern MS_ABI int64_t tick_raw_syscall6(uintptr_t, uintptr_t, uintptr_t,
    uintptr_t, uintptr_t, uintptr_t, uintptr_t);

int main(void) {
    _Alignas(8) unsigned char data[16] = {0};
    uintptr_t p = (uintptr_t)data;
    tick_raw_store8(p, 0xaa);
    tick_raw_store16(p+2, 0x1234);
    tick_raw_store32(p+4, UINT32_C(0x12345678));
    tick_raw_store64(p+8, UINT64_C(0xfedcba9876543210));
    tick_raw_fence();
    if (data[0] != 0xaa || data[1] != 0 || data[2] != 0x34 ||
        data[3] != 0x12 || data[4] != 0x78 || data[15] != 0xfe) return 1;
    if (tick_raw_load8(p) != 0xaa || tick_raw_load16(p+2) != 0x1234 ||
        tick_raw_load32(p+4) != UINT32_C(0x12345678) ||
        tick_raw_load64(p+8) != UINT64_C(0xfedcba9876543210)) return 2;
    if (tick_raw_atomic_exchange32(p+4,UINT32_MAX) != UINT32_C(0x12345678) ||
        tick_raw_atomic_add32(p+4,1) != UINT32_MAX ||
        tick_raw_atomic_cas32(p+4,0,41) != 0 ||
        tick_raw_atomic_cas32(p+4,0,42) != 41 ||
        tick_raw_load32(p+4) != 41) return 4;
    if (tick_raw_atomic_exchange64(p+8,UINT64_MAX) != UINT64_C(0xfedcba9876543210) ||
        tick_raw_atomic_add64(p+8,1) != UINT64_MAX ||
        tick_raw_atomic_cas64(p+8,0,71) != 0 ||
        tick_raw_atomic_cas64(p+8,0,72) != 71 ||
        tick_raw_load64(p+8) != 71) return 5;
    return tick_raw_syscall6(0,1,2,3,4,5,6) == -38 ? 0 : 3;
}
