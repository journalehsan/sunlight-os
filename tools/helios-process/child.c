// SPDX-License-Identifier: MIT
// Linux x86-64, no CRT. Zero child_stack retains the caller's private stack.
#include "raw.h"
static volatile int data = 7, bss;
void __attribute__((force_align_arg_pointer)) _start(void) {
    long me = call(__NR_getpid,0,0,0);
    if (me <= 0 || call(__NR_gettid,0,0,0) != me) finish(10);
    for (int i=0; i<100; ++i) {
        volatile int local = 8;
        int status = -1;
        int code = (int[]){42,0,1,127,255}[i%5];
        long pid = create_child(__NR_clone);
        if (pid < 0) finish(11);
        if (!pid) {
            long id = call(__NR_getpid,0,0,0);
            if (id <= 0 || id == me || call(__NR_gettid,0,0,0) != id ||
                call(__NR_getppid,0,0,0) != me) finish(12);
            data = 9;
            bss = 10;
            local = 11;
            finish(code);
        }
        long target = i%2 ? -1 : pid;
        long got = call(__NR_wait4,target,(long)&status,i%3 == 1);
        if (!got && i%3 == 1) got = call(__NR_wait4,target,(long)&status,0);
        if (got != pid || status != code*256) finish(13);
        if (local != 8 || data != 7 || bss) finish(14);
        if (call(__NR_wait4,pid,0,0) != -10) finish(15);
        if (!i) call(__NR_write,1,(long)"reaped 42\n",10);
    }
    call(__NR_write,1,(long)"reaped 100\n",11);
    finish(0);
}
