#include <stdlib.h>
struct Obj { int value; };
int fixture_create(struct Obj **out) {
    *out = malloc(sizeof **out);
    if (!*out) return 1;
    (*out)->value = 42;
    return 0;
}
void fixture_destroy(struct Obj *p) { free(p); }
int fixture_validate(struct Obj *p) { return p ? p->value : -1; }
struct Obj *fixture_null(void) { return NULL; }
struct Obj *fixture_identity(struct Obj *p) { return p; }
typedef int (*Create)(struct Obj **);
Create fixture_get_create(void) { return fixture_create; }
