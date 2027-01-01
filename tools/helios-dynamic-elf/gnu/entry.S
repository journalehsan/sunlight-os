# SPDX-License-Identifier: MIT
# GNU interpreter entry control with no libc dependency.
.global _start
.text
_start:
    mov $1, %eax
    mov $1, %edi
    lea message(%rip), %rsi
    mov $15, %edx
    syscall
    mov $60, %eax
    xor %edi, %edi
    syscall
.section .rodata
message: .ascii "GNU startup OK\n"
.section .note.GNU-stack,"",@progbits
