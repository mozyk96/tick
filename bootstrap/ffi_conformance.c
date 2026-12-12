#include <stdint.h>

extern int8_t tick_compute(int8_t, double, int32_t, int32_t, int32_t, int32_t, int32_t, int32_t, int32_t);

static int32_t marked;

void fixture_mark(void) {
    marked = 1;
}

int32_t fixture_marked(void) {
    return marked;
}

int8_t fixture_call(int8_t n, double value, int32_t a, int32_t b, int32_t c, int32_t d, int32_t e, int32_t f, int32_t g) {
    return tick_compute(n, value, a, b, c, d, e, f, g);
}

double fixture_float(float a, double b) {
    return a + b;
}

#include <stdarg.h>

int fixture_variadic(double base, int count, ...) {
    if (base != 0.5 || count != 8) return 1;
    va_list args;
    va_start(args, count);
    int result = 0;
    for (int i = 1; i <= count; ++i) {
        if (va_arg(args, double) != i + 0.25) result = 2;
        if (va_arg(args, int) != i - 3) result = 3;
    }
    va_end(args);
    return result;
}

typedef int8_t (*tick_callback)(int8_t, double);

int32_t fixture_callback(tick_callback callback) {
    return callback(-9, 3.5) == -8 ? 0 : 1;
}

static int8_t c_callback(int8_t value, double factor) {
    return factor == 4.5 && value == -17 ? -16 : -1;
}

tick_callback fixture_get_callback(void) {
    return c_callback;
}
