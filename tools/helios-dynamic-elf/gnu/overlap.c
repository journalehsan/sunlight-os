// SPDX-License-Identifier: MIT
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

static pthread_mutex_t gate = PTHREAD_MUTEX_INITIALIZER;
static _Thread_local volatile uintptr_t tag;

static void *worker(void *arg) {
    volatile unsigned char data[128 * 1024];
    if (tag) return NULL;
    tag = (uintptr_t)arg;
    for (unsigned i = 0; i < sizeof data; ++i)
        data[i] = (unsigned char)(i + tag);
    if (pthread_mutex_lock(&gate) || pthread_mutex_unlock(&gate)) return NULL;
    for (unsigned i = 0; i < sizeof data; ++i)
        if (data[i] != (unsigned char)(i + tag)) return NULL;
    return tag == (uintptr_t)arg ? arg : NULL;
}

static long now(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) return -1;
    return t.tv_sec * 1000000000L + t.tv_nsec;
}

int main(int argc, char **argv) {
    pthread_t workers[8];
    unsigned n = argc > 1 ? argv[1][0] - '0' : 1;
    if (n != 1 && n != 4 && n != 8) return 2;
    tag = 42;
    if (pthread_mutex_lock(&gate)) return 3;
    long begin = now();
    unsigned created = 0;
    int error = 0;
    while (created < n) {
        error = pthread_create(&workers[created], NULL, worker,
                               (void *)(uintptr_t)(created + 1));
        if (error) break;
        ++created;
    }
    long end = now();
    if (pthread_mutex_unlock(&gate)) return 4;
    int failed = 0;
    for (unsigned i = 0; i < created; ++i) {
        void *value = NULL;
        int rc = pthread_join(workers[i], &value);
        if (rc || (uintptr_t)value != i+1) {
            printf("join index=%u error=%d\n", i, rc);
            failed = 1;
        }
    }
    printf("created=%u error=%d batch_ns=%ld\n", created, error,
           begin < 0 || end < begin ? -1L : end - begin);
    if (failed || error || tag != 42) return 5;
    puts("overlap OK");
    return 0;
}
