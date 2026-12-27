/* Test harness, Linux x86-64 process entry. The Tick object is OS-independent. */
.text
.global _start
.type _start,@function
_start:
    andq $-16,%rsp
    subq $16,%rsp
    movq %rsp,%rdi
    call tick_packet_init
    test %eax,%eax
    jne .failed
    movq %rsp,%rdi
    call tick_checksum
    cmp $28,%eax
    jne .failed
    xor %edi,%edi
    jmp .exit
.failed:
    mov $1,%edi
.exit:
    mov $60,%eax
    syscall
.section .note.GNU-stack,"",@progbits
