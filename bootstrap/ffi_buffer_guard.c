#include <stdint.h>
#include <string.h>
#include <stdlib.h>
extern int32_t tick_packet_copy(uint8_t *, const uint8_t *);
extern int32_t tick_packet_init(uint8_t *);
extern uint32_t tick_shared_pair(const uint8_t *,const uint8_t *);
int main(int argc,char **argv) {
    uint8_t buf[16]={0,1,2,3,4,5,6,7};
    if(argc!=2)return 2;
    if(!strcmp(argv[1],"valid")) {
        if(tick_packet_copy(buf+8,buf)||memcmp(buf,buf+8,8)||tick_shared_pair(buf,buf)!=56)return 3;
        return 0;
    }
    if(!strcmp(argv[1],"overlap"))return tick_packet_copy(buf+1,buf);
    if(!strcmp(argv[1],"reverse"))return tick_packet_copy(buf,buf+1);
    if(!strcmp(argv[1],"null"))return tick_packet_init(NULL);
    if(!strcmp(argv[1],"wrap"))return tick_packet_init((uint8_t *)(UINTPTR_MAX-3));
    return 4;
}
