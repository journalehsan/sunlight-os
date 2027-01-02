// SPDX-License-Identifier: MIT
#include <asm/unistd.h>
static long call(long n, long a, long b, long c) {
    register long d asm("r10") = 0;
    register long e asm("r8") = 0;
    asm volatile("syscall" : "+a"(n) : "D"(a), "S"(b), "d"(c), "r"(d), "r"(e)
                 : "rcx", "r11", "memory", "cc");
    return n;
}
static __attribute__((noreturn)) void finish(int code) {
    call(__NR_exit, code, 0, 0);
    __builtin_trap();
}

// A refused fork never publishes a child. Bound retries on Linux EAGAIN
// and sleep between attempts so outstanding VFS retirements can drain.
static __attribute__((unused)) long create_child(long nr) {
    for (int attempt = 0; attempt < 8; ++attempt) {
        long pid = call(nr, nr == __NR_clone ? 17 : 0, 0, 0);
        if (pid != -11) return pid;
        long delay[] = {0, 20000000};
        if (call(__NR_nanosleep, (long)delay, 0, 0)) return -11;
    }
    return -11;
}
