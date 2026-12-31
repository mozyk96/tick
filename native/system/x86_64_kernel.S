/* Explicit ring-0 x86-64 primitives; System V ABI, no hosted runtime.
 * Everything except read_flags and pause requires kernel context or
 * architecture-provided I/O permissions. Never call blindly in userspace. */
.text
#define FN(name) .globl name; .type name,@function; name:
FN(tick_kernel_flags)
    pushfq
    popq %rax
    ret
FN(tick_kernel_irq_save)
    pushfq
    popq %rax
    cli
    ret
FN(tick_kernel_irq_restore)
    testq $0x200,%rdi
    jz 1f
    sti
    ret
1:  cli
    ret
FN(tick_kernel_in8)
    movw %di,%dx
    xorl %eax,%eax
    inb %dx,%al
    ret
FN(tick_kernel_in16)
    movw %di,%dx
    xorl %eax,%eax
    inw %dx,%ax
    ret
FN(tick_kernel_in32)
    movw %di,%dx
    inl %dx,%eax
    ret
FN(tick_kernel_out8)
    movw %di,%dx
    movb %sil,%al
    outb %al,%dx
    ret
FN(tick_kernel_out16)
    movw %di,%dx
    movw %si,%ax
    outw %ax,%dx
    ret
FN(tick_kernel_out32)
    movw %di,%dx
    movl %esi,%eax
    outl %eax,%dx
    ret
FN(tick_kernel_fault_address)
    movq %cr2,%rax
    ret
FN(tick_kernel_invalidate_page)
    invlpg (%rdi)
    ret
FN(tick_kernel_pause)
    pause
    ret
FN(tick_kernel_halt)
    hlt
    ret
.section .note.GNU-stack,"",@progbits
