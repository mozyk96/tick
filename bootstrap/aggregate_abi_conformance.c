#include <stdint.h>
#include <stdarg.h>

struct tiny { int8_t a; uint16_t b; };
struct mixed { double x; int32_t y; };
struct wide { struct mixed m; int64_t z; };
struct floats { float a, b, c, d; };

struct tiny c_tiny(struct tiny value) {
    if (value.a != -5 || value.b != 65530) return (struct tiny){0, 0};
    return (struct tiny){-6, 65531};
}

struct mixed c_mixed(struct mixed value) {
    if (value.x != 2.5 || value.y != -20) return (struct mixed){0, 0};
    return (struct mixed){3.5, -21};
}

struct wide c_wide(int32_t a, int32_t b, int32_t c, int32_t d, int32_t e, int32_t f,
                   struct mixed value, double last, struct wide wide) {
    if (a != 1 || b != 2 || c != 3 || d != 4 || e != 5 || f != 6 ||
        value.x != 2.5 || value.y != -20 || last != 4.5 ||
        wide.m.x != 5.5 || wide.m.y != -30 || wide.z != -45)
        return (struct wide){{0, 0}, 0};
    return (struct wide){{6.5, -31}, -46};
}

struct floats c_floats(struct floats value) {
    if (value.a != 1.25f || value.b != 2.25f || value.c != 3.25f || value.d != 4.25f)
        return (struct floats){0, 0, 0, 0};
    return (struct floats){5.25f, 6.25f, 7.25f, 8.25f};
}

extern struct wide tick_wide(struct wide, struct tiny);
typedef struct mixed (*callback)(struct mixed);

int c_records(callback fn) {
    struct wide wide = tick_wide((struct wide){{2.5, -25}, -47}, (struct tiny){-5, 65530});
    struct mixed mixed = fn((struct mixed){7.5, -13});
    return wide.m.x == 3.5 && wide.m.y == -26 && wide.z == -48 &&
        mixed.x == 8.5 && mixed.y == -14 ? 0 : 1;
}

int c_variadic_record(int marker, ...) {
    va_list ap;
    va_start(ap, marker);
    struct tiny tiny = va_arg(ap, struct tiny);
    struct mixed mixed = va_arg(ap, struct mixed);
    va_end(ap);
    return marker == 5 && tiny.a == -5 && tiny.b == 65530 &&
        mixed.x == 2.5 && mixed.y == -20 ? 0 : 1;
}
