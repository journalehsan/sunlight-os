typedef unsigned long Word;

static long syscall3(long call, long first, long second, long third)
{
    __asm__ volatile("syscall" : "+a"(call) : "D"(first), "S"(second), "d"(third)
                     : "rcx", "r11", "memory");
    return call;
}

static Word now(void)
{
    return syscall3(86, 0, 0, 0);
}

static void sleep_ms(Word duration)
{
    syscall3(195, duration * 1000000, 1, 0);
}

static void log_values(const char *label, Word first, Word second, Word third)
{
    char line[128];
    unsigned offset = 0;
    while (*label)
        line[offset++] = *label++;
    Word values[] = {first, second, third};
    for (unsigned index = 0; index < 3; ++index) {
        char digits[20];
        unsigned count = 0;
        line[offset++] = ' ';
        Word value = values[index];
        do {
            digits[count++] = '0' + value % 10;
            value /= 10;
        } while (value);
        while (count)
            line[offset++] = digits[--count];
    }
    line[offset++] = '\n';
    syscall3(99, (long)line, offset, 0);
}

static __attribute__((noreturn)) void finish(int code)
{
    if (code)
        log_values("SM03B FAIL line", code, now(), 0);
    syscall3(20, code, 0, 0);
    __builtin_trap();
}

#define CHECK(test) do { if (!(test)) finish(__LINE__); } while (0)

struct Reply {
    Word error, label, first, second, third, fourth;
};

static struct Reply call(Word endpoint, Word label, Word count, Word word1, Word word2)
{
    CHECK(syscall3(8, now() + 8000, 0, 0) == 0);
    for (;;) {
        Word result = 1, destination = endpoint, counts = count, operation = label;
        register Word first __asm__("r8") = word1;
        register Word second __asm__("r9") = word2;
        register Word third __asm__("r10") = 0;
        register Word fourth __asm__("r12") = 0;
        register Word cap1 __asm__("r13") = 0;
        register Word cap2 __asm__("r14") = 0;
        __asm__ volatile("syscall" : "+a"(result), "+D"(operation), "+S"(destination),
                         "+d"(counts), "+r"(first), "+r"(second), "+r"(third),
                         "+r"(fourth), "+r"(cap1), "+r"(cap2) : : "rcx", "r11", "memory");
        if (result != 3)
            return (struct Reply){result, operation, first, second, third, fourth};
        syscall3(21, 0, 0, 0);
    }
}

static Word lookup(const char *name)
{
    Word hash = 0xcbf29ce484222325UL;
    while (*name)
        hash = (hash ^ (unsigned char)*name++) * 0x100000001b3UL;
    struct Reply reply = call(syscall3(11, 0, 0, 0), 2, 1, hash, 0);
    CHECK(!reply.error);
    return reply.label == 3 ? reply.first : 0;
}

static char output[2048];
static const char *unit = "timezone_service";

static long spawn_ctl(const char *operation, unsigned output_fd)
{
    static const char path[] = "/bin/sunlightctl";
    const char *const args[] = {path, operation, unit, 0};
    long result = 39;
    register long input __asm__("r8") = -1;
    register long error __asm__("r9") = -1;
    register long extension __asm__("r10") = 0x53554e535444494fL;
    __asm__ volatile("syscall" : "+a"(result)
                     : "D"(path), "S"(args), "d"((long)output_fd), "r"(input), "r"(error), "r"(extension)
                     : "rcx", "r11", "memory");
    return result;
}

static long ctl_status(const char *operation)
{
    unsigned ends[2];
    CHECK(syscall3(47, (long)ends, 0, 0) == 0);
    long pid = spawn_ctl(operation, ends[1]);
    CHECK(pid > 0 && syscall3(41, ends[1], 0, 0) == 0);
    Word length = 0;
    for (;;) {
        long count = syscall3(42, ends[0], (long)(output + length), sizeof(output) - length - 1);
        if (count == 0)
            break;
        if (count == -2) {
            syscall3(21, 0, 0, 0);
            continue;
        }
        CHECK(count > 0);
        length += count;
        CHECK(length < sizeof(output) - 1);
    }
    output[length] = 0;
    CHECK(syscall3(41, ends[0], 0, 0) == 0);
    long status;
    do {
        status = syscall3(32, pid, 0, 0);
        if (status == -2)
            syscall3(21, 0, 0, 0);
    } while (status == -2);
    return status;
}

static void ctl(const char *operation)
{
    CHECK(ctl_status(operation) == 0);
}

static const char *find(const char *needle)
{
    for (const char *position = output; *position; ++position) {
        const char *prefix = needle;
        const char *scan = position;
        while (*prefix && *prefix == *scan) {
            ++prefix;
            ++scan;
        }
        if (!*prefix)
            return scan;
    }
    return 0;
}

static Word number(const char *prefix)
{
    const char *position = find(prefix);
    CHECK(position);
    while (*position == ' ')
        ++position;
    CHECK(*position >= '0' && *position <= '9');
    Word value = 0;
    while (*position >= '0' && *position <= '9')
        value = value * 10 + *position++ - '0';
    return value;
}

static struct Reply state(void)
{
    ctl("status");
    const char *states[] = {"inactive", "starting", "waiting-for-dependencies", "ready", "stopping",
                            "exited", "failed", "restart-pending", "recovery-blocked"};
    const char *actual = find("State:      ");
    CHECK(actual);
    for (unsigned index = 0; index < sizeof(states) / sizeof(states[0]); ++index) {
        const char *expected = states[index], *value = actual;
        while (*expected && *expected == *value) {
            ++expected;
            ++value;
        }
        if (!*expected && *value == '\n')
            return (struct Reply){.first = index, .second = number("PID:") | number("Restarts:") << 32,
                                  .third = number("Generation:")};
    }
    finish(__LINE__);
}

static struct Reply wait_state(Word wanted, Word after)
{
    Word deadline = now() + 16000;
    do {
        struct Reply reply = state();
        if ((reply.first & 255) == wanted && reply.third >= after)
            return reply;
        sleep_ms(10);
    } while (now() < deadline);
    finish(__LINE__);
}

static void mark(const char *path)
{
    long fd = syscall3(40, (long)path, 0x41, 0600);
    CHECK(fd >= 0);
    CHECK(syscall3(41, fd, 0, 0) == 0);
}

static void functional(Word capability)
{
    struct Reply reply = call(capability, 0x7001, 0, 0, 0);
    CHECK(!reply.error && reply.label == 0x70ff);
    CHECK((reply.first >> 40 & 255) >= 1 && (reply.first >> 40 & 255) <= 12);
    CHECK((reply.first >> 32 & 255) >= 1 && (reply.first >> 32 & 255) <= 31);
    CHECK((reply.first >> 24 & 255) < 24 && (reply.first >> 16 & 255) < 60);
}

static int recovery_reason(const char *expected)
{
    ctl("status");
    const char *value = find("Last exit reason: ");
    CHECK(value);
    while (*expected && *expected == *value) {
        ++expected;
        ++value;
    }
    return !*expected && *value == '\n';
}

static void kill_service(struct Reply old)
{
    CHECK((old.first & 255) == 3);
    Word requested = now();
    Word requested_ns = syscall3(194, 0, 0, 0);
    CHECK(syscall3(72, (unsigned)old.second, 9, 0) == 0);
    log_values("SM03B trigger", (unsigned)old.second, old.third, requested);
    log_values("[SM03B1] trigger", (unsigned)old.second, old.third, requested_ns);
}

static struct Reply cycle(struct Reply old)
{
    Word cap = lookup("tz");
    CHECK(cap);
    functional(cap);
    kill_service(old);
    wait_state(7, old.third);
    CHECK(lookup("tz") == 0);
    Word stale = call(cap, 0x7001, 0, 0, 0).error;
    CHECK(stale == 1 || stale == 2 || stale == 10);
    struct Reply ready = wait_state(3, old.third + 1);
    CHECK((unsigned)ready.second && (unsigned)ready.second != (unsigned)old.second);
    CHECK(ready.second >> 32 == (old.second >> 32) + 1);
    CHECK(recovery_reason("unexpected exit"));
    functional(lookup("tz"));
    log_values("[SM03B1] client", (unsigned)ready.second, ready.third, syscall3(194, 0, 0, 0));
    log_values("SM03B cycle", (unsigned)ready.second, ready.third, now());
    return ready;
}

static void check_reconnection(struct Reply dependent, struct Reply provider)
{
    CHECK(dependent.first == 3 && provider.first == 3);
    log_values("[SM03B1 DEP] ready pair", dependent.third, provider.third, provider.second);
}

static void dependencies(void)
{
    const char *provider_unit = "d2-fixture";
    const char *dependent_unit = "d2-dependent";
    unit = dependent_unit;
    struct Reply waiting = wait_state(2, 0);
    CHECK(!waiting.second && !waiting.third);
    ctl("start");
    CHECK(find("transition-busy"));
    log_values("[SM03B1 DEP] absent denied", waiting.third, waiting.second, now());

    unit = provider_unit;
    ctl("start");
    CHECK(find("Started d2-fixture"));
    struct Reply starting = wait_state(1, 1);
    unit = dependent_unit;
    ctl("start");
    CHECK(find("transition-busy") && !state().second);
    log_values("[SM03B1 DEP] delayed denied", starting.third, 0, now());
    unit = provider_unit;
    struct Reply provider = wait_state(3, starting.third);
    unit = dependent_unit;
    struct Reply dependent = wait_state(3, 1);
    check_reconnection(dependent, provider);

    for (unsigned attempt = 0; attempt < 5; ++attempt) {
        unit = provider_unit;
        kill_service(provider);
        wait_state(7, provider.third);
        unit = dependent_unit;
        struct Reply unchanged = state();
        CHECK(unchanged.first == 3 && unchanged.second == dependent.second &&
              unchanged.third == dependent.third);
        if (attempt == 0) {
            kill_service(dependent);
            struct Reply deferred = wait_state(2, dependent.third);
            CHECK(!(unsigned)deferred.second && deferred.second >> 32 == 0);
            log_values("[SM03B1 DEP] waited without attempt", dependent.third, 0, now());
        }
        unit = provider_unit;
        struct Reply replacement = wait_state(3, provider.third + 1);
        CHECK(replacement.second >> 32 == attempt + 1);
        CHECK((unsigned)replacement.second != (unsigned)provider.second);
        provider = replacement;
        unit = dependent_unit;
        if (attempt == 0) {
            dependent = wait_state(3, dependent.third + 1);
            CHECK(dependent.second >> 32 == 1);
        }
        check_reconnection(dependent, provider);
    }
    unit = provider_unit;
    kill_service(provider);
    struct Reply exhausted = wait_state(8, provider.third);
    CHECK(exhausted.second == 5UL << 32 && find("budget exhausted"));
    unit = dependent_unit;
    kill_service(dependent);
    wait_state(2, dependent.third);
    sleep_ms(1500);
    struct Reply deferred = state();
    CHECK(deferred.first == 2 && deferred.second == 1UL << 32 && deferred.third == dependent.third);
    log_values("[SM03B1 DEP] shutdown with missing provider", exhausted.third, deferred.third, now());
}

__attribute__((used, noreturn)) static void workload(const long *stack)
{
    CHECK(stack[0] == 2);
    log_values("[SM03B1] clock", syscall3(194, 1, 0, 0), 0, 0);
    const char *scenario = (const char *)stack[2];
    CHECK(!scenario[1]);
    if (*scenario == 'g') {
        dependencies();
        log_values("SM03B PASS", *scenario, now(), 0);
        finish(0);
    }
    struct Reply ready = wait_state(3, 1);
    if (*scenario == 'o') {
        CHECK(find("Restart policy: on-failure (legacy)"));
        functional(lookup("tz"));
    } else if (*scenario == 'c') {
        for (unsigned index = 0; index < 5; ++index) {
            log_values("[SM03B1] control", index, ready.third, syscall3(194, 0, 0, 0));
            functional(lookup("tz"));
            CHECK(state().third == ready.third);
            sleep_ms(9200);
        }
    } else if (*scenario == 'i') {
        log_values("[SM03B1] interactive", ready.third, 0, syscall3(194, 0, 0, 0));
    } else if (*scenario == 'd' || (*scenario >= '1' && *scenario <= '5')) {
        unsigned cycles = *scenario == 'd' ? 5 : *scenario - '0';
        for (unsigned index = 0; index < cycles; ++index) {
            ready = cycle(ready);
            if (*scenario == 'd' && index + 1 < cycles)
                sleep_ms(9000);
        }
    } else if (*scenario == 'b') {
        for (unsigned index = 0; index < 5; ++index)
            ready = cycle(ready);
        kill_service(ready);
        wait_state(8, ready.third);
        CHECK(find("Recovery reason: restart budget exhausted") && find("Restart budget: 0/5")
              && number("Recent failures:") == 6 && !find("Next recovery:"));
        sleep_ms(750);
        CHECK(state().third == ready.third);
        ctl("restart");
        CHECK(find("Restarted timezone_service"));
        wait_state(3, ready.third + 1);
        functional(lookup("tz"));
        CHECK(find("Restart budget: 5/5"));
    } else if (*scenario == 'n') {
        kill_service(ready);
        wait_state(6, ready.third);
        sleep_ms(750);
        CHECK(state().third == ready.third && !lookup("tz") && recovery_reason("unexpected exit"));
        CHECK(find("Restart budget: 5/5"));
    } else if (*scenario == 'e' || *scenario == 'a') {
        mark("/root/.sm03b-exit");
        struct Reply reply = call(lookup("tz"), 0x70fd, 0, 0, 0);
        CHECK(!reply.error && reply.label == 0x70ff);
        if (*scenario != 'a') {
            wait_state(5, ready.third);
            sleep_ms(750);
            CHECK(state().third == ready.third && !lookup("tz"));
            CHECK(find("Restart budget: 5/5"));
        } else {
            wait_state(3, ready.third + 1);
            functional(lookup("tz"));
        }
        CHECK(recovery_reason("normal exit"));
    } else if (*scenario == 'f' || *scenario == 't') {
        mark(*scenario == 'f' ? "/root/.sm03b-fail" : "/root/.sm03b-hold");
        kill_service(ready);
        wait_state(7, ready.third);
        struct Reply replacement = wait_state(3, ready.third + 1);
        CHECK(replacement.second >> 32 == (ready.second >> 32) + 2);
        CHECK(recovery_reason(*scenario == 'f' ? "startup failed" : "readiness timeout"));
        functional(lookup("tz"));
    } else if (*scenario == 'm') {
        ctl("stop");
        CHECK(find("Stopped timezone_service"));
        wait_state(5, ready.third);
        sleep_ms(750);
        CHECK(state().third == ready.third && !lookup("tz") && recovery_reason("administrative stop"));
        ctl("start");
        CHECK(find("Started timezone_service"));
        ready = wait_state(3, ready.third + 1);
        ctl("restart");
        CHECK(find("Restarted timezone_service"));
        struct Reply restarted = wait_state(3, ready.third + 1);
        sleep_ms(750);
        CHECK(state().third == restarted.third && recovery_reason("administrative stop"));
        functional(lookup("tz"));
    } else if (*scenario == 's') {
        ready = cycle(ready);
        sleep_ms(60100);
        ctl("status");
        CHECK(find("Restart budget: 5/5"));
        cycle(ready);
    } else if (*scenario == 'p' || *scenario == 'h') {
        for (unsigned index = 0; index < 4; ++index)
            ready = cycle(ready);
        kill_service(ready);
        wait_state(7, ready.third);
        log_values("SM03B power pending", ready.third, now(), 0);
        if (*scenario == 'p')
            syscall3(80, 0, 0, 0);
    } else {
        finish(__LINE__);
    }
    log_values("SM03B PASS", *scenario, now(), 0);
    finish(0);
}

__asm__(".global _start\n"
        "_start:\n"
        "mov %rsp, %rdi\n"
        "and $-16, %rsp\n"
        "call workload\n");
