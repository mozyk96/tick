/* Minimal x86-64 Limine base revision 3 entry adapter.
 * Protocol: https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md
 * The user owns kernel_main. No allocator, devices, IDT or scheduler here. */
.section .limine_requests,"aw",@progbits
.balign 8
.quad 0xf6b8f4b39de7d1ae, 0xfab91a6940fcb9cf
.quad 0x785c6ed015d3e316, 0x181e920a7852b9d9
base_revision:
.quad 0xf9562b2d5c95a6c8, 0x6a7b384944536bdc, 3
hhdm_request:
.quad 0xc7b1dd30df4c8b88, 0x0a82e883a194f07b
.quad 0x48dcf1cb8ad2b852, 0x63984e959a98244b
.quad 0, 0
memmap_request:
.quad 0xc7b1dd30df4c8b88, 0x0a82e883a194f07b
.quad 0x67cf3d9d378a806f, 0xe304acdfc50c3c62
.quad 0, 0
framebuffer_request:
.quad 0xc7b1dd30df4c8b88, 0x0a82e883a194f07b
.quad 0x9d5827dcd881dd75, 0xa3148604f6fab11b
.quad 0, 0
rsdp_request:
.quad 0xc7b1dd30df4c8b88, 0x0a82e883a194f07b
.quad 0xc5e77b6b397e7b43, 0x27637845accdcf3c
.quad 0, 0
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
.macro response name, request
.section .text.\name,"ax",@progbits
.globl \name
.type \name,@function
\name:
    movq \request+40(%rip), %rax
    ret
.size \name, .-\name
.endm
response tick_boot_hhdm, hhdm_request
response tick_boot_memmap, memmap_request
response tick_boot_framebuffer, framebuffer_request
response tick_boot_rsdp, rsdp_request
.section .note.GNU-stack,"",@progbits
