#include <fcntl.h>
#include <stdint.h>
int32_t fixture_open_fds(void) {
    int32_t count = 0;
    for (int i = 0; i < 1024; ++i) {
        if (fcntl(i, F_GETFD) >= 0) ++count;
    }
    return count;
}
