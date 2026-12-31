/* Minimal x86-64 Limine base revision 3 entry adapter.
 * Protocol: https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md
 * The user owns kernel_main. No allocator, devices, IDT or scheduler here. */
.section .limine_requests,"aw",@progbits
.balign 8
.quad 0xf6b8f4b39de7d1ae, 0xfab91a6940fcb9cf
.quad 0x785c6ed015d3e316, 0x181e920a7852b9d9
base_revision:
.quad 0xf9562b2d5c95a6c8, 0x6a7b384944536bdc, 3
.quad 0xadc0e0531bb10d03, 0x9572709f31764c62

.section .bss,"aw",@nobits
.balign 16
stack_bottom:
.skip 65536
stack_top:

.section .text.entry,"ax",@progbits
.globl tick_kernel_entry
.type tick_kernel_entry,@function
tick_kernel_entry:
    cli
    cld
    cmpq $0, base_revision+16(%rip)
    jne 1f
    leaq stack_top(%rip), %rsp
    xorq %rbp, %rbp
    call kernel_main
1:
    cli
2:
    hlt
    jmp 2b
.size tick_kernel_entry, .-tick_kernel_entry
.section .note.GNU-stack,"",@progbits
