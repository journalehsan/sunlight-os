.global _start
.section .text
_start:
    lea fixture(%rip), %rdi
    xor %esi, %esi
    xor %edx, %edx
    mov $40, %eax
    syscall
    test %rax, %rax
    js failed
    mov %rax, %r12
    lea ready(%rip), %rdi
    mov $(ready_end-ready), %esi
    mov $99, %eax
    syscall
    movabs $30000000000, %rdi
    mov $1, %esi
    mov $195, %eax
    syscall
    mov %r12, %rdi
    mov $41, %eax
    syscall
    test %rax, %rax
    jnz failed
    lea closed(%rip), %rdi
    mov $(closed_end-closed), %esi
    mov $99, %eax
    syscall
    xor %edi, %edi
    jmp done
failed:
    mov $1, %edi
done:
    mov $157, %eax
    syscall
    ud2
.section .rodata
fixture: .asciz "/mnt/KEEP.TXT"
ready: .ascii "[FILES-UI-01] held KEEP.TXT"
ready_end:
closed: .ascii "[FILES-UI-01] closed KEEP.TXT"
closed_end:
