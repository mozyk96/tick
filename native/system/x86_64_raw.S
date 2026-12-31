/* Tick's explicit trusted low-level boundary. No CRT or external symbols.
 * ABI: SysV AMD64 (Linux) or Microsoft x64 (Win64). */
#ifdef _WIN32
#define ADDRESS %rcx
#define VALUE8 %dl
#define VALUE16 %dx
#define VALUE32 %edx
#define VALUE64 %rdx
#define DESIRED32 %r8d
#define DESIRED64 %r8
#define FN(name) .globl name; name:
#else
#define ADDRESS %rdi
#define VALUE8 %sil
#define VALUE16 %si
#define VALUE32 %esi
#define VALUE64 %rsi
#define DESIRED32 %edx
#define DESIRED64 %rdx
#define FN(name) .globl name; .type name,@function; name:
#endif
.text
FN(tick_raw_load8)
    movzbl (ADDRESS),%eax
    ret
FN(tick_raw_load16)
    movzwl (ADDRESS),%eax
    ret
FN(tick_raw_load32)
    movl (ADDRESS),%eax
    ret
FN(tick_raw_load64)
    movq (ADDRESS),%rax
    ret
FN(tick_raw_store8)
    movb VALUE8,(ADDRESS)
    ret
FN(tick_raw_store16)
    movw VALUE16,(ADDRESS)
    ret
FN(tick_raw_store32)
    movl VALUE32,(ADDRESS)
    ret
FN(tick_raw_store64)
    movq VALUE64,(ADDRESS)
    ret
/* Naturally aligned ordinary RAM only. Locked RMW operations are
 * atomic and fully ordered on AMD64. Return the old memory value. */
FN(tick_raw_atomic_exchange32)
    movl VALUE32,%eax
    xchgl %eax,(ADDRESS)
    ret
FN(tick_raw_atomic_exchange64)
    movq VALUE64,%rax
    xchgq %rax,(ADDRESS)
    ret
FN(tick_raw_atomic_add32)
    movl VALUE32,%eax
    lock xaddl %eax,(ADDRESS)
    ret
FN(tick_raw_atomic_add64)
    movq VALUE64,%rax
    lock xaddq %rax,(ADDRESS)
    ret
FN(tick_raw_atomic_cas32)
    movl VALUE32,%eax
    lock cmpxchgl DESIRED32,(ADDRESS)
    ret
FN(tick_raw_atomic_cas64)
    movq VALUE64,%rax
    lock cmpxchgq DESIRED64,(ADDRESS)
    ret
FN(tick_raw_fence)
    mfence
    ret
/* The hardware-only build excludes the Linux syscall entry entirely. */
#ifndef TICK_BAREMETAL
FN(tick_raw_syscall6)
#ifdef _WIN32
    /* NT syscall numbers are not a supported Win64 interface. */
    movq $-38,%rax
#else
    movq %rdi,%rax
    movq %rsi,%rdi
    movq %rdx,%rsi
    movq %rcx,%rdx
    movq %r8,%r10
    movq %r9,%r8
    movq 8(%rsp),%r9
    syscall
#endif
    ret
#endif
#if !defined(_WIN32) || defined(__ELF__)
.section .note.GNU-stack,"",@progbits
#endif
