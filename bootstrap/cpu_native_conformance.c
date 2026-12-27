#include <cpuid.h>
#include <stdbool.h>
#include <stdint.h>

uint32_t fixture_cpuid(uint32_t leaf, uint32_t subleaf, uint32_t eax, uint32_t ebx,
                   uint32_t ecx, uint32_t edx) {
    unsigned a, b, c, d;
    __cpuid_count(leaf, subleaf, a, b, c, d);
    return a == eax && b == ebx && c == ecx && d == edx;
}

uint32_t fixture_xcr0(uint64_t value) {
    unsigned a, d;
    __asm__ volatile("xgetbv" : "=a"(a), "=d"(d) : "c"(0));
    return value == ((uint64_t)d << 32 | a);
}
