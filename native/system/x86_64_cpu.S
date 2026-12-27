/* AMD64 CPU queries: SysV and Microsoft x64 ABI, no external runtime.
 * The caller supplies the checked 16-byte result buffer. */
#ifdef _WIN32
#define FN(name) .globl name; name:
#else
#define FN(name) .globl name; .type name,@function; name:
#endif
.text
FN(tick_cpu_cpuid)
#ifdef _WIN32
    movq %r8,%r10
    movl %ecx,%eax
    movl %edx,%ecx
#else
    movq %rdx,%r10
    movl %edi,%eax
    movl %esi,%ecx
#endif
    movq %rbx,%r11
    cpuid
    movl %eax,0(%r10)
    movl %ebx,4(%r10)
    movl %ecx,8(%r10)
    movl %edx,12(%r10)
    movq %r11,%rbx
    ret
FN(tick_cpu_xcr0)
    xorl %ecx,%ecx
    xgetbv
    shlq $32,%rdx
    orq %rdx,%rax
    ret
FN(tick_cpu_timestamp_counter)
    lfence
    rdtsc
    lfence
    shlq $32,%rdx
    orq %rdx,%rax
    ret
#if !defined(_WIN32) || defined(__ELF__)
.section .note.GNU-stack,"",@progbits
#endif
