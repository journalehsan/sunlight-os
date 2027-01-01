// SPDX-License-Identifier: MIT
#include <stdio.h>
#include <stdint.h>
#ifdef THREADS
#include <pthread.h>
static _Thread_local volatile uintptr_t tag;
#endif
#ifdef __linux__
#include <sys/resource.h>
#endif

// Keep all frames live and verify both ends of each page on unwind.
__attribute__((noinline)) static int compute(unsigned depth, unsigned seed) {
    volatile unsigned char data[16384];
    for (unsigned i = 0; i < sizeof data; ++i)
        data[i] = (unsigned char)(seed + i);
    if (depth > 1 && !compute(depth - 1, seed + 1)) return 0;
    for (unsigned i = 0; i < sizeof data; ++i)
        if (data[i] != (unsigned char)(seed + i)) return 0;
    return 1;
}

#ifdef THREADS
static void *worker(void *arg) {
    if (tag) return NULL;
    tag = (uintptr_t)arg;
    return compute(8, tag) && tag == (uintptr_t)arg ? arg : NULL;
}
#endif

int main(int argc, char **argv) {
#ifdef THREADS
    pthread_t threads[8];
    unsigned n = argc > 1 ? argv[1][0] - '0' : 1;
    if (n != 1 && n != 4 && n != 8) return 2;
    tag = 42;
    for (unsigned i = 0; i < n; ++i)
        if (pthread_create(&threads[i], NULL, worker, (void *)(uintptr_t)(i+1))) return 3;
    for (unsigned i = 0; i < n; ++i) {
        void *value = NULL;
        if (pthread_join(threads[i], &value) || (uintptr_t)value != i+1) return 4;
    }
    if (tag != 42) return 5;
    puts("stack threads OK");
#else
#ifdef __linux__
    struct rlimit limit;
    if (getrlimit(RLIMIT_STACK, &limit)) puts("stack limit unavailable");
    else printf("stack limit %lu %lu\n", limit.rlim_cur, limit.rlim_max);
#endif
    unsigned depth = argc > 1 && argv[1][0] == 'L' ? 96 : 16;
    if (!compute(depth, 1)) return 6;
    puts(depth == 96 ? "stack 1536 KiB OK" : "stack 256 KiB OK");
#endif
    return 0;
}
