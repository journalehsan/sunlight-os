// SPDX-License-Identifier: MIT
#include <dlfcn.h>
#include <stdio.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

extern int bridge(void);

int main(void) {
    char cwd[1024];
    if (!getcwd(cwd, sizeof cwd) || !strstr(cwd, "/GnuGraph.sunapp/Program"))
        return 2;
    long bytes = syscall(SYS_getcwd, cwd, sizeof cwd);
    if (bytes != (long)strlen(cwd) + 1)
        return 6;
    puts(cwd);
    if (bridge() != 51)
        return 3;
    puts("GNU graph OK");
    for (int i = 0; i < 2; ++i) {
        void *lib = dlopen("./libbiganswer.so", RTLD_NOW | RTLD_LOCAL);
        if (!lib)
            return 4;
        int (*answer)(void) = dlsym(lib, "answer");
        if (!answer || answer() != 42 || dlclose(lib))
            return 5;
    }
    puts("GNU reload OK");
    return 0;
}
