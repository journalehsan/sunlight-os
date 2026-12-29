// cc -Wall -O2 export.c -lxkbcommon -o /tmp/export-xkb
// /tmp/export-xkb us '' > us.skm
#include <xkbcommon/xkbcommon.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <time.h>
#ifdef BENCHMARK_XKB
#include <sys/resource.h>
#endif

int main(int argc, char **argv) {
    if (argc != 3) return 1;
    struct xkb_context *ctx = xkb_context_new(XKB_CONTEXT_NO_DEFAULT_INCLUDES |
                                               XKB_CONTEXT_NO_ENVIRONMENT_NAMES);
    if (!ctx || !xkb_context_include_path_append(ctx, "/usr/share/X11/xkb")) return 1;
    struct xkb_rule_names names = {"evdev", "pc105", argv[1], argv[2], ""};
    struct xkb_keymap *map = xkb_keymap_new_from_names(ctx, &names, 0);
    if (!map) return 1;
    struct xkb_state *state = xkb_state_new(map);
    if (!state) return 1;
#ifdef BENCHMARK_XKB
    // Same physical position and number of pairs as measure_translation.
    clock_t start = clock();
    uint32_t last = 0;
    for (unsigned i = 0; i < 1000000; ++i) {
        xkb_state_update_key(state, 30 + 8, XKB_KEY_DOWN);
        last = xkb_state_key_get_utf32(state, 30 + 8);
        xkb_state_update_key(state, 30 + 8, XKB_KEY_UP);
    }
    double elapsed = (double)(clock() - start) / CLOCKS_PER_SEC;
    struct rusage usage;
    if (getrusage(RUSAGE_SELF, &usage)) return 1;
    fprintf(stderr, "CPU %.6f s, max RSS %ld KiB, scalar %u\n",
            elapsed, usage.ru_maxrss, last);
#endif
    int level3 = xkb_state_key_get_one_sym(state, 100+8) == XKB_KEY_ISO_Level3_Shift;
    fwrite("SKM1", 1, 4, stdout);
    putchar(level3);
    // evdev's alphanumeric block matches Set 1. Include ISO and JIS positions.
    for (unsigned key = 2; key <= 124; key++) {
        if (!(key <= 13 || (key >= 16 && key <= 27) || (key >= 30 && key <= 41)
            || (key >= 43 && key <= 53) || key == 57 || key == 86 || key == 89 || key == 124))
            continue;
        for (int level = 0; level < 8; level++) {
            xkb_state_update_mask(state, (level & 1) | ((level & 2) << 6),
                                  0, (level & 4) >> 1, 0, 0, 0);
            uint32_t ch = xkb_state_key_get_utf32(state, key+8);
            if (ch < 32 || (ch >= 127 && ch < 160)) ch = 0;
            for (int i = 0; i < 3; i++) putchar(ch >> (8*i));
        }
    }
    xkb_state_unref(state);
    xkb_keymap_unref(map);
    xkb_context_unref(ctx);
    return fflush(stdout) || ferror(stdout);
}
