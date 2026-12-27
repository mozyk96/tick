#include <cpuid.h>
#include <stdint.h>
#include <string.h>

#define MS_ABI __attribute__((ms_abi))
extern MS_ABI void tick_cpu_cpuid(uint32_t leaf, uint32_t subleaf, unsigned char *output);
extern MS_ABI uint64_t tick_cpu_xcr0(void);
extern MS_ABI uint64_t tick_cpu_timestamp_counter(void);

int main(void) {
    unsigned a, b, c, d;
    uint32_t actual[4];
    __cpuid_count(0,0,a,b,c,d);
    register uint64_t preserved __asm__("rbx") = UINT64_C(0x123456789abcdef0);
    __asm__ volatile("" : "+r"(preserved));
    tick_cpu_cpuid(0,0,(unsigned char *)actual);
    __asm__ volatile("" : "+r"(preserved));
    if (preserved != UINT64_C(0x123456789abcdef0)) return 1;
    if (actual[0] != a || actual[1] != b || actual[2] != c || actual[3] != d) return 2;
    if (a < 1) return 0;
    __cpuid_count(1,0,a,b,c,d);
    if ((c & UINT32_C(0x0c000000)) == UINT32_C(0x0c000000)) {
        unsigned low, high;
        __asm__ volatile("xgetbv" : "=a"(low), "=d"(high) : "c"(0));
        if (tick_cpu_xcr0() != ((uint64_t)high << 32 | low)) return 3;
    }
    if ((d & 16) != 0 && tick_cpu_timestamp_counter() == 0) return 4;
    return 0;
}
