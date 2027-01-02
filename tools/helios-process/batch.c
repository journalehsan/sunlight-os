// SPDX-License-Identifier: MIT
#include "raw.h"
void __attribute__((force_align_arg_pointer)) _start(void) {
    for (int i = 0; i < 25; i++) {
        int fds[2], status = -1;
        if (call(__NR_pipe2, (long)fds, 0, 0)) finish(41);
        long first = create_child(__NR_clone);
        if (first < 0) finish(42);
        if (!first) {
            char byte;
            if (call(__NR_read, fds[0], (long)&byte, 1) != 1 || byte != 'x') finish(43);
            finish(1);
        }
        if (call(__NR_wait4, first, (long)&status, 1)) finish(44);
        long second = create_child(__NR_clone);
        if (second < 0 || second == first) finish(45);
        if (!second) finish(127);
        if (call(__NR_wait4, -1, (long)&status, 0) != second || status != 127*256) finish(46);
        if (call(__NR_write, fds[1], (long)"x", 1) != 1) finish(47);
        if (call(__NR_wait4, first, (long)&status, 0) != first || status != 256) finish(48);
        if (call(__NR_close, fds[0], 0, 0) || call(__NR_close, fds[1], 0, 0)) finish(49);
    }
    call(__NR_write, 1, (long)"batches 25\n", 11);
    finish(0);
}
