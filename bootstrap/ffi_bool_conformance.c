#include <stdbool.h>
#include <stdint.h>
#include <stdarg.h>
struct Backend { bool enabled; };
struct State { bool enabled; uint32_t count; bool ready; };
static struct Backend backend;
struct Backend *fixture_backend(void) { return &backend; }
bool fixture_start(struct Backend *p) { if (!p) return false; return p->enabled=true; }
bool fixture_toggle(struct Backend *p, bool enabled) { return p->enabled=enabled; }
struct State fixture_state(struct State v) { v.enabled=!v.enabled; v.ready=!v.ready; v.count+=2; return v; }
bool fixture_call(bool (*cb)(bool),bool arg) { return cb(arg); }
bool fixture_call_record(struct State (*cb)(struct State)) { struct State s=cb((struct State){true,41,false}); return !s.enabled && s.ready && s.count==43; }
bool fixture_variadic(int marker, ...) { va_list args; va_start(args,marker); int a=va_arg(args,int); int b=va_arg(args,int); va_end(args); return marker==7 && a==1 && b==0; }
#if defined(__x86_64__) && !defined(_WIN32)
__asm__(".text\n.globl fixture_dirty_false\nfixture_dirty_false:\n movl $0x7fffff00,%eax\n ret\n.globl fixture_dirty_true\nfixture_dirty_true:\n movl $0x7fffff01,%eax\n ret\n.globl fixture_dirty_arg\nfixture_dirty_arg:\n movq %rdi,%rax\n movl $0x7fffff00,%edi\n jmp *%rax\n");
#else
bool fixture_dirty_false(void) { return false; }
bool fixture_dirty_true(void) { return true; }
bool fixture_dirty_arg(bool (*cb)(bool)) { return cb(false); }
#endif
