// SPDX-License-Identifier: MIT
#include "raw.h"
asm(".global _start\n_start: mov %rsp,%rdi; call worker; ud2");
static int equal(const char *a, const char *b) {
    while (*a && *a == *b) { a++; b++; }
    return *a == *b;
}
void worker(long *stack) {
    if (*stack != 3 || !equal((void *)stack[2], "hello")) finish(31);
    long pid = 0;
    for (char *p = (void *)stack[3]; *p; ++p) pid = pid * 10 + *p - '0';
    if (pid != call(__NR_getpid, 0, 0, 0)) finish(35);
    if (stack[4] || !stack[5] || !equal((void *)stack[5], "MODE=child") || stack[6]) finish(32);
    if (call(__NR_fcntl, 3, 1, 0) != -9) finish(33);
    if (call(__NR_write, 4, (long)"OK", 2) != 2) finish(34);
    finish(42);
}
