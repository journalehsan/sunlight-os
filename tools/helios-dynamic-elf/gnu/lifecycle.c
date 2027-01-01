// SPDX-License-Identifier: MIT
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

static pthread_mutex_t gate = PTHREAD_MUTEX_INITIALIZER;
static _Thread_local volatile uintptr_t tag;
static long finished[8];
static long now(void);

static void *worker(void *arg) {
    volatile unsigned char data[128 * 1024];
    if (tag) return NULL;
    tag = (uintptr_t)arg;
    for (unsigned i = 0; i < sizeof data; ++i)
        data[i] = (unsigned char)(i + tag);
    if (pthread_mutex_lock(&gate) || pthread_mutex_unlock(&gate)) return NULL;
    for (unsigned i = 0; i < sizeof data; ++i)
        if (data[i] != (unsigned char)(i + tag)) return NULL;
    finished[(uintptr_t)arg - 1] = now();
    return tag == (uintptr_t)arg ? arg : NULL;
}

static long now(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) return -1;
    return t.tv_sec * 1000000000L + t.tv_nsec;
}

static int batch(unsigned n) {
    pthread_t workers[8];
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
    long release = now();
    if (pthread_mutex_unlock(&gate)) return 4;
    int failed = 0;
    long last = release;
    for (unsigned i = 0; i < created; ++i) {
        void *value = NULL;
        int rc = pthread_join(workers[i], &value);
        if (rc || (uintptr_t)value != i+1) {
            printf("join index=%u error=%d\n", i, rc);
            failed = 1;
        } else if (finished[i] > last) {
            last = finished[i];
        }
    }
    long joined = now();
    printf("workers=%u error=%d create_ns=%ld work_ns=%ld join_ns=%ld\n",
           created, error, end - begin, last - release, joined - release);
    if (begin < 0 || release < end || joined < last) return 6;
    if (failed || error || tag != 42) return 5;
    return 0;
}

int main(int argc, char **argv) {
    unsigned n = argc > 1 ? argv[1][0] - '0' : 1;
    for (unsigned i = 0; i < 10; ++i) {
        int result = batch(n);
        if (result) return result;
    }
    puts("lifecycle OK");
    return 0;
}
