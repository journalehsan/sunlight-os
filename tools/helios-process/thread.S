/* SPDX-License-Identifier: MIT */
.global _start
.text
_start:
    mov $39,%eax
    syscall
    mov %rax,%r12
    mov $56,%eax
    mov $0x350f00,%edi
    lea top(%rip),%rsi
    lea tid(%rip),%rdx
    mov %rdx,%r10
    syscall
    test %rax,%rax
    js fail
    jz worker
join:
    mov tid(%rip),%edx
    test %edx,%edx
    jz check
    mov $202,%eax
    lea tid(%rip),%rdi
    xor %esi,%esi
    xor %r10d,%r10d
    syscall
    test %rax,%rax
    jz join
    cmp $-11,%rax
    je join
    jmp fail
check:
    cmpl $1,done(%rip)
    jne fail
    xor %edi,%edi
    jmp exit
worker:
    mov $39,%eax
    syscall
    cmp %r12,%rax
    jne fail
    mov $186,%eax
    syscall
    cmp tid(%rip),%eax
    jne fail
    cmp %r12,%rax
    je fail
    movl $1,done(%rip)
    xor %edi,%edi
exit:
    mov $60,%eax
    syscall
    ud2
fail:
    mov $231,%eax
    mov $61,%edi
    syscall
    ud2
.bss
.balign 16
tid: .skip 4
done: .skip 4
.balign 16
.skip 16384
top:
.section .note.GNU-stack,"",@progbits
