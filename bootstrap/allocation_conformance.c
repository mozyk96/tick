// Linux test-only linker wrappers. Check exact allocation identity, guard
// bytes, failure paths and eventual reclamation, even after early returns.
#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

void *__real_malloc(size_t);
void __real_free(void *);
static struct { unsigned char *base; size_t size; } live[32];
static int calls, fail;

__attribute__((constructor)) static void start(void) {
    const char *s = getenv("FAIL_AT");
    fail = s ? atoi(s) : 0;
}

static size_t locate(void *p) {
    for (size_t i = 0; i < 32; ++i) {
        if (!live[i].base || live[i].base + 16 != p) continue;
        for (size_t j = 0; j < 16; ++j) {
            assert(live[i].base[j] == 0xab);
            assert(live[i].base[16 + live[i].size + j] == 0xab);
        }
        return i;
    }
    abort();
}

void *__wrap_malloc(size_t n) {
    if (++calls == fail) return NULL;
    assert(n && n <= SIZE_MAX - 32);
    for (size_t i = 0; i < 32; ++i) {
        if (live[i].base) continue;
        live[i].base = __real_malloc(n + 32);
        assert(live[i].base);
        live[i].size = n;
        memset(live[i].base, 0xab, n + 32);
        return live[i].base + 16;
    }
    abort();
}

void __wrap_free(void *p) {
    if (!p) return;
    size_t i = locate(p);
    memset(p, 0xcd, live[i].size);
    __real_free(live[i].base);
    live[i].base = NULL;
}

void *__wrap_realloc(void *p, size_t n) {
    size_t old = p ? live[locate(p)].size : 0;
    assert(n > old);
    void *result = __wrap_malloc(n);
    if (result && p) {
        memcpy(result, p, old);
        __wrap_free(p);
    }
    return result;
}

__attribute__((destructor)) static void finish(void) {
    assert(calls == (fail ? fail : 26));
    for (size_t i = 0; i < 32; ++i) assert(!live[i].base);
}
