/* Mapping-specific bridge: Linux syscalls, Windows VirtualAlloc/VirtualFree.
 * Kept separate from the freestanding raw memory and atomics bridge. */
.text
.globl tick_mapping_open
.globl tick_mapping_close
#ifdef _WIN32
#if !defined(__ELF__)
.seh_proc tick_mapping_open
#endif
tick_mapping_open:
    subq $40,%rsp
#if !defined(__ELF__)
    .seh_stackalloc 40
    .seh_endprologue
#endif
    movq %rcx,%rdx
    xorq %rcx,%rcx
    movl $0x3000,%r8d
    movl $4,%r9d
    call VirtualAlloc
    addq $40,%rsp
    ret
#if !defined(__ELF__)
.seh_endproc
.seh_proc tick_mapping_close
#endif
tick_mapping_close:
    subq $40,%rsp
#if !defined(__ELF__)
    .seh_stackalloc 40
    .seh_endprologue
#endif
    xorq %rdx,%rdx
    movl $0x8000,%r8d
    call VirtualFree
    testl %eax,%eax
    setne %al
    movzbl %al,%eax
    addq $40,%rsp
    ret
#if !defined(__ELF__)
.seh_endproc
#endif
#else
.type tick_mapping_open,@function
tick_mapping_open:
    movq %rdi,%rsi
    xorq %rdi,%rdi
    movl $3,%edx
    movl $34,%r10d
    movq $-1,%r8
    xorq %r9,%r9
    movl $9,%eax
    syscall
    testq %rax,%rax
    jg 1f
    xorq %rax,%rax
1:  ret
.size tick_mapping_open,.-tick_mapping_open
.type tick_mapping_close,@function
tick_mapping_close:
    movl $11,%eax
    syscall
    testq %rax,%rax
    sete %al
    movzbl %al,%eax
    ret
.size tick_mapping_close,.-tick_mapping_close
#endif
#if !defined(_WIN32) || defined(__ELF__)
.section .note.GNU-stack,"",@progbits
#endif
