// SPDX-License-Identifier: MIT
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/auxv.h>

#ifdef TLS
static _Thread_local volatile int thread_value = 41;
#elif defined(SHARED)
extern int answer(void);
#elif defined(BSS)
static volatile unsigned char zeros[8 * 1024 * 1024];
#elif defined(LARGE)
static const volatile unsigned char data[LARGE] = {[0] = 17, [LARGE-1] = 23};
#endif

int main(int argc, char **argv) {
#ifdef ARGS
    const char *tag = getenv("PROBE");
    if (argc != 2 || strcmp(argv[1], "alpha") || !tag || strcmp(tag, "beta")
        || !getauxval(AT_PHDR) || getauxval(AT_PHENT) != 56 || !getauxval(AT_PHNUM)
        || getauxval(AT_PAGESZ) != 4096 || !getauxval(AT_ENTRY)
        || !getauxval(AT_BASE) || !getauxval(AT_RANDOM) || !getauxval(AT_EXECFN))
        return 2;
#elif defined(TLS)
    if (++thread_value != 42) return 3;
#elif defined(SHARED)
    if (answer() != 42) return 4;
#elif defined(BSS)
    for (size_t i = 0; i < sizeof zeros; ++i)
        if (zeros[i]) return 5;
    zeros[sizeof zeros - 1] = 1;
#elif defined(LARGE)
    if (data[0] != 17 || data[LARGE - 1] != 23) return 6;
#endif
    puts("GNU startup OK");
    return 0;
}
