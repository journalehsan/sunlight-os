// SPDX-License-Identifier: MIT
extern int answer(void);
static volatile int delta = 9;

int bridge(void) {
    return answer() + delta;
}
