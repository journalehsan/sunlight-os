// SPDX-License-Identifier: MIT
#include "raw.h"
asm(".global _start\n_start: mov %rsp,%rdi; call launch; ud2");
void launch(long *stack) {
    if (*stack != 2) finish(20);
    const char *path = (void *)stack[2];
    for (int i = 0; i < 50; i++) {
        int fds[2], status = -1;
        if (call(__NR_pipe2, (long)fds, 0, 0)) finish(21);
        if (fds[0] != 3 || fds[1] != 4) finish(22);
        if (call(__NR_fcntl, 3, 2, 1)) finish(23);
        long pid = create_child(__NR_fork);
        if (pid < 0) finish(24);
        if (!pid) {
            char id[12] = {0};
            int pos = 11;
            long self = call(__NR_getpid, 0, 0, 0);
            do {
                id[--pos] = '0' + self % 10;
                self /= 10;
            } while (self);
            const char *argv[] = {path, "hello", id + pos, 0};
            const char *env[] = {"MODE=child", 0};
            call(__NR_execve, (long)path, (long)argv, (long)env);
            finish(25);
        }
        if (call(__NR_close, 4, 0, 0)) finish(26);
        if (call(__NR_wait4, pid, (long)&status, 0) != pid) finish(27);
        if (status != 42*256) finish((status>>8) ? (status>>8) : 28);
        char msg[3];
        if (call(__NR_read, 3, (long)msg, 3) != 2 || msg[0]!='O' || msg[1]!='K') finish(29);
        if (call(__NR_read, 3, (long)msg, 3) || call(__NR_close, 3, 0, 0)) finish(30);
    }
    call(__NR_write, 1, (long)"workers 50\n", 11);
    finish(0);
}
