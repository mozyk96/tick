#include <stdint.h>
#include <stddef.h>
#include <string.h>
static _Alignas(8) unsigned char buffer[32];
uintptr_t fixture_address(void) { return (uintptr_t)buffer; }
int32_t fixture_verify(void) {
    static const unsigned char expected[] = {0xaa,0,0x34,0x12,0x78,0x56,0x34,0x12,0xef,0xcd,0xab,0x89,0x67,0x45,0x23,0x01};
    if(memcmp(buffer,expected,sizeof expected))return 12;
    for(size_t i=16;i<sizeof buffer;i++)if(buffer[i])return 13;
    return 0;
}
