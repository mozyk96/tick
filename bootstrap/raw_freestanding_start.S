.text
.global _start
.type _start,@function
_start:
    andq $-16,%rsp
    subq $16,%rsp
    movq %rsp,%rdi
    call tick_raw_probe
    movl %eax,%edi
    test %eax,%eax
    jne .exit
    movabsq $0x123456789abcdef0,%rax
    cmpq %rax,(%rsp)
    je .exit
    movl $5,%edi
.exit:
    movl $60,%eax
    syscall
.section .note.GNU-stack,"",@progbits
