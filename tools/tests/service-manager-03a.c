#define CHECK(condition, code) do { if (!(condition)) finish(code); } while (0)

static long syscall3(long call, long first, long second, long third)
{
    __asm__ volatile("syscall" : "+a"(call)
                     : "D"(first), "S"(second), "d"(third)
                     : "rcx", "r11", "memory");
    return call;
}

static void log_line(const char *text)
{
    unsigned long size = 0;
    while (text[size])
        ++size;
    syscall3(99, (long)text, size, 0);
}

static __attribute__((noreturn)) void finish(long code)
{
    if (code) {
        char message[] = "SM03A FAIL 00\n";
        message[11] = '0' + code / 10;
        message[12] = '0' + code % 10;
        log_line(message);
    }
    syscall3(20, code, 0, 0);
    __builtin_trap();
}

static long spawn(const char *path, const char *const *args, unsigned out)
{
    long result = 39;
    register long input __asm__("r8") = -1;
    register long error __asm__("r9") = -1;
    register long extension __asm__("r10") = 0x53554e535444494fL;
    __asm__ volatile("syscall" : "+a"(result)
                     : "D"(path), "S"(args), "d"((long)out), "r"(input), "r"(error), "r"(extension)
                     : "rcx", "r11", "memory");
    return result;
}

static char output[8192];

static void run(const char *path, const char *operation, const char *unit)
{
    unsigned ends[2];
    CHECK(syscall3(47, (long)ends, 0, 0) == 0, 1);
    const char *const args[] = {path, operation, unit, 0};
    long pid = spawn(path, args, ends[1]);
    CHECK(pid > 0 && syscall3(41, ends[1], 0, 0) == 0, 2);
    unsigned long length = 0;
    for (;;) {
        long count = syscall3(42, ends[0], (long)(output + length), sizeof(output) - length - 1);
        if (count == 0)
            break;
        if (count == -2) {
            syscall3(21, 0, 0, 0);
            continue;
        }
        CHECK(count > 0, 3);
        length += count;
        CHECK(length < sizeof(output) - 1, 4);
    }
    output[length] = 0;
    CHECK(syscall3(41, ends[0], 0, 0) == 0, 5);
    long status;
    do {
        status = syscall3(32, pid, 0, 0);
        if (status == -2)
            syscall3(21, 0, 0, 0);
    } while (status == -2);
    CHECK(status == 0, 6);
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

static unsigned long number(const char *prefix)
{
    const char *position = find(prefix);
    CHECK(position, 7);
    while (*position == ' ')
        ++position;
    CHECK(*position >= '0' && *position <= '9', 8);
    unsigned long value = 0;
    while (*position >= '0' && *position <= '9')
        value = value * 10 + *position++ - '0';
    return value;
}

static const char ctl[] = "/bin/sunlightctl";
static const char timezone[] = "timezone_service";

static unsigned long zone_ipc(unsigned long cap, unsigned long operation,
                              unsigned long count, unsigned long word,
                              unsigned long expected)
{
    CHECK(syscall3(8, syscall3(86, 0, 0, 0) + 1000, 0, 0) == 0, 24);
    for (;;) {
        unsigned long status = 1, label = operation, dest = cap, counts = count;
        register unsigned long value __asm__("r8") = word;
        register unsigned long second __asm__("r9") = 0;
        register unsigned long third __asm__("r10") = 0;
        register unsigned long fourth __asm__("r12") = 0;
        register unsigned long cap1 __asm__("r13") = 0;
        register unsigned long cap2 __asm__("r14") = 0;
        __asm__ volatile("syscall" : "+a"(status), "+D"(label), "+S"(dest),
                         "+d"(counts), "+r"(value), "+r"(second), "+r"(third),
                         "+r"(fourth), "+r"(cap1), "+r"(cap2)
                         : : "rcx", "r11", "memory");
        if (status == 0) {
            CHECK(expected != 0 && label == expected, 29);
            return value;
        }
        if (status != 3) {
            CHECK(expected == 0, 25);
            return status;
        }
        syscall3(21, 0, 0, 0);
    }
}

static unsigned long lookup_zone(void)
{
    unsigned long hash = 0xcbf29ce484222325UL;
    hash = (hash ^ 't') * 0x100000001b3UL;
    hash = (hash ^ 'z') * 0x100000001b3UL;
    return zone_ipc(syscall3(11, 0, 0, 0), 2, 1, hash, 3);
}

static void wait_ready(unsigned long expected)
{
    unsigned long deadline = syscall3(86, 0, 0, 0) + 5000;
    do {
        run(ctl, "status", timezone);
        CHECK(find("Owner:      sunlightd"), 9);
        CHECK(!expected || number("PID:") == expected, 10);
        if (find("State:      ready") && find("Readiness:  ready"))
            return;
        CHECK(find("State:      starting"), 11);
    } while ((unsigned long)syscall3(86, 0, 0, 0) < deadline);
    finish(12);
}

__attribute__((used, noreturn)) static void workload(const long *stack)
{
    CHECK(stack[0] == 2, 13);
    const char *argument = (const char *)stack[2];
    unsigned cycles = 0;
    for (; *argument >= '0' && *argument <= '9'; ++argument)
        cycles = cycles * 10 + *argument - '0';
    CHECK(!*argument && cycles > 0 && cycles <= 50, 14);
    run(ctl, "list", 0);
    CHECK(find("sunlight-account-broker") && find("sunlight-sessiond"), 15);
    run(ctl, "dependencies", timezone);
    CHECK(find("Dependencies: none declared"), 16);
    run(ctl, "dependencies", "timed");
    CHECK(find("After: timezone_service.service (available)"), 17);
    run(ctl, "restart", "wiseowl-memorydb");
    CHECK(find("recovery-blocked"), 18);
    wait_ready(0);
    unsigned long old_pid = number("PID:");
    unsigned long generation = number("Generation:");
    unsigned long restarts = number("Restarts:");
    unsigned long old_cap = lookup_zone();
    CHECK(old_cap && zone_ipc(old_cap, 0x7006, 0, 0, 0x70ff) <= 6, 26);
    for (unsigned index = 0; index < cycles; ++index) {
        run(ctl, "restart", timezone);
        CHECK(find("Restarted timezone_service.service (pid="), 19);
        unsigned long new_pid = number("(pid=");
        CHECK(new_pid && new_pid != old_pid, 20);
        unsigned long stale = zone_ipc(old_cap, 0x7006, 0, 0, 0);
        CHECK(stale == 1 || stale == 2 || stale == 10, 27);
        wait_ready(new_pid);
        unsigned long next_generation = number("Generation:");
        CHECK(next_generation > generation && number("Restarts:") == ++restarts, 21);
        CHECK(number("Last exit:") != 0, 22);
        old_cap = lookup_zone();
        CHECK(old_cap && zone_ipc(old_cap, 0x7006, 0, 0, 0x70ff) <= 6, 28);
        run("/bin/date", 0, 0);
        CHECK(output[0] && find(":") && find("\n") && !find(" UTC "), 23);
        old_pid = new_pid;
        generation = next_generation;
        log_line("SM03A RESTART PASS\n");
    }
    log_line("SM03A PILOT PASS\n");
    finish(0);
}

__asm__(".global _start\n"
        "_start:\n"
        "mov %rsp, %rdi\n"
        "and $-16, %rsp\n"
        "call workload\n");
