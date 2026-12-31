/* Initial ring-0 integer-only interrupt adapter. No user-mode transitions,
 * TSS/IST, SMP initialization, APIC/PIC programming or nested IRQ handling. */
.section .rodata.tick_gdt,"a",@progbits
.balign 8
tick_gdt:
    .quad 0,0x00af9a000000ffff,0x00cf92000000ffff
tick_gdtr:
    .word 23
    .quad tick_gdt
tick_idtr:
    .word 4095
    .quad tick_idt

.section .bss.tick_idt,"aw",@nobits
.balign 16
tick_idt:
    .skip 4096

.section .text.tick_interrupt,"ax",@progbits
.globl tick_interrupt_install
.type tick_interrupt_install,@function
tick_interrupt_install:
    cli
    leaq tick_idt(%rip),%rdi
    leaq tick_irq_offsets(%rip),%rsi
    leaq tick_irq_stubs(%rip),%rdx
    movl $256,%ecx
1:
    movslq (%rsi),%rax
    addq %rdx,%rax
    movw %ax,(%rdi)
    movw $8,2(%rdi)
    movw $0x8e00,4(%rdi)
    shrq $16,%rax
    movw %ax,6(%rdi)
    shrq $16,%rax
    movl %eax,8(%rdi)
    movl $0,12(%rdi)
    addq $4,%rsi
    addq $16,%rdi
    loop 1b
    lgdt tick_gdtr(%rip)
    pushq $8
    leaq 2f(%rip),%rax
    pushq %rax
    lretq
2:
    movw $16,%ax
    movw %ax,%ds
    movw %ax,%es
    movw %ax,%ss
    lidt tick_idtr(%rip)
    ret
.size tick_interrupt_install,.-tick_interrupt_install

.globl tick_interrupt_breakpoint
.type tick_interrupt_breakpoint,@function
tick_interrupt_breakpoint:
    int3
    ret
.size tick_interrupt_breakpoint,.-tick_interrupt_breakpoint

.altmacro
.macro IRQ n
tick_irq_\n:
    .if (\n != 8) && (\n != 10) && (\n != 11) && (\n != 12) && (\n != 13) && (\n != 14) && (\n != 17) && (\n != 21) && (\n != 29) && (\n != 30)
        pushq $0
    .endif
    pushq $\n
    jmp tick_irq_common
.endm
tick_irq_stubs:
.set i,0
.rept 256
    IRQ %i
    .set i,i+1
.endr
.macro OFFSET n
    .long tick_irq_\n-tick_irq_stubs
.endm
.balign 4
tick_irq_offsets:
.set i,0
.rept 256
    OFFSET %i
    .set i,i+1
.endr
.noaltmacro

tick_irq_common:
    cld
    pushq %rax
    pushq %rbx
    pushq %rcx
    pushq %rdx
    pushq %rbp
    pushq %rsi
    pushq %rdi
    pushq %r8
    pushq %r9
    pushq %r10
    pushq %r11
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    movq %rsp,%r12
    movq 120(%r12),%rdi
    movq 128(%r12),%rsi
    movq 136(%r12),%rdx
    andq $-16,%rsp
    call kernel_interrupt
    testb %al,%al
    jz tick_irq_fatal
    movq %r12,%rsp
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %r11
    popq %r10
    popq %r9
    popq %r8
    popq %rdi
    popq %rsi
    popq %rbp
    popq %rdx
    popq %rcx
    popq %rbx
    popq %rax
    addq $16,%rsp
    iretq

/* Optional exported Tick handler. Without it, fail-stop. */
.weak kernel_interrupt
.type kernel_interrupt,@function
kernel_interrupt:
    xorl %eax,%eax
    ret

/* QEMU debug port, not a general real-hardware console. Report
 * vector, error, and saved RIP as hex; then stop with IF clear. */
tick_irq_fatal:
    cli
    movb $'V',%al
    outb %al,$0xe9
    movq 120(%r12),%rdi
    call tick_irq_hex
    movb $'E',%al
    outb %al,$0xe9
    movq 128(%r12),%rdi
    call tick_irq_hex
    movb $'I',%al
    outb %al,$0xe9
    movq 136(%r12),%rdi
    call tick_irq_hex
    movb $10,%al
    outb %al,$0xe9
3:
    hlt
    jmp 3b
tick_irq_hex:
    movl $16,%ecx
4:
    rolq $4,%rdi
    movl %edi,%eax
    andb $15,%al
    cmpb $10,%al
    jb 5f
    addb $7,%al
5:
    addb $48,%al
    outb %al,$0xe9
    loop 4b
    movb $32,%al
    outb %al,$0xe9
    ret
.section .note.GNU-stack,"",@progbits
