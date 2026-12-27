#include <stdint.h>
#include <stddef.h>
uint32_t c_read(const uint8_t *p) { return p[0]; }
int32_t c_write(uint8_t *p) { p[0]=42; p[7]=23; return 0; }
typedef int32_t (*writer)(uint8_t *);
writer c_get_writer(void) { return c_write; }
int32_t c_callback(writer callback) {
    uint8_t p[10]={99,0,0,0,0,0,0,0,0,88};
    return callback(p+1) || p[0]!=99 || p[1]!=91 || p[8]!=37 || p[9]!=88;
}
int32_t c_tail(int32_t a,int32_t b,int32_t c,int32_t d,int32_t e,int32_t f,uint8_t *p) {
    if(a!=1||b!=2||c!=3||d!=4||e!=5||f!=6)return 1;
    p[3]=73;return 0;
}
