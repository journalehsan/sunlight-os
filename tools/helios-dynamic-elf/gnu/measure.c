// SPDX-License-Identifier: MIT
#include <stdio.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <sys/resource.h>

static long ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000000000L + t.tv_nsec;
}
int main(int argc, char **argv) {
    int status;
    struct rusage ru;
    long start = ns();
    pid_t pid = fork();
    if (pid == 0) {
        execv(argv[1], argv + 1);
        _exit(127);
    }
    if (pid < 0 || wait4(pid, &status, 0, &ru) != pid) return 125;
    fprintf(stderr, "%s elapsed_ns=%ld maxrss_KiB=%ld wait_status=%d\n",
            argv[1], ns() - start, ru.ru_maxrss, status);
    return status != 0;
}
