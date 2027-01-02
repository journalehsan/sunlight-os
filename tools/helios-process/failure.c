// SPDX-License-Identifier: MIT
#include "raw.h"
void __attribute__((force_align_arg_pointer)) _start(void) {
    long me = call(__NR_getpid, 0, 0, 0);
    const char *args[] = {"/tmp/no-such-linux-process-01", 0};
    if (call(__NR_execve, (long)args[0], (long)args, 0) != -2) finish(51);
    if (call(__NR_getpid, 0, 0, 0) != me) finish(52);
    if (call(__NR_execve, -1, (long)args, 0) != -14) finish(53);
    long pid = create_child(__NR_clone);
    if (pid < 0) finish(54);
    if (!pid) {
        if (call(__NR_write, 1, (long)"offset ", 7) != 7) finish(55);
        if (call(__NR_close, 1, 0, 0)) finish(56);
        finish(42);
    }
    long delay[] = {0, 50000000};
    if (call(__NR_nanosleep, (long)delay, 0, 0)) finish(57);
    int status;
    if (call(__NR_wait4, pid, -1, 0) != -14) finish(58);
    if (call(__NR_wait4, pid, (long)&status, 1) != -10) finish(59);
    if (call(__NR_write, 1, (long)"ok\n", 3) != 3) finish(60);
    finish(0);
}
