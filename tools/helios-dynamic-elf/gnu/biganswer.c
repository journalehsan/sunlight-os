// SPDX-License-Identifier: MIT
// Force actual reads at both boundaries and across the writable load.
static volatile unsigned char payload[2 << 20] = {
    [0] = 17, [1 << 20] = 2, [(2 << 20) - 1] = 23
};

int answer(void) {
    return payload[0] + payload[1 << 20] + payload[sizeof payload - 1];
}
