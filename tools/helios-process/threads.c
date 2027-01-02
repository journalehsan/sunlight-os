// SPDX-License-Identifier: MIT
#include <pthread.h>
#include <stdio.h>
#include <unistd.h>
#include <sys/wait.h>

static _Thread_local int value = 7;

static void *task(void *p) {
    value = 9;
    return p;
}

int main(void) {
    for (int i = 0; i < 32; ++i) {
        pthread_t thread;
        void *result;
        if (pthread_create(&thread, NULL, task, &i) ||
            pthread_join(thread, &result) || result != &i || value != 7) return 1;
    }
    pid_t pid = fork();
    if (!pid) _exit(42);
    int status;
    if (pid < 0 || waitpid(pid, &status, 0) != pid || status != 42*256) return 2;
    puts("threads 32");
}
