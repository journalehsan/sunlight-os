#define PTR(value) ((long)(value))
#define CHECK(test, code) do { if (!(test)) finish(code); } while (0)
#define ROOT "/state/users/0/"
#define EXE "/mnt/DMA01A.ELF"
#define KV "/bin/sunlight-kvctl"

static long call(long number, long first, long second, long third)
{
    __asm__ volatile("syscall" : "+a"(number)
                     : "D"(first), "S"(second), "d"(third)
                     : "rcx", "r11", "memory");
    return number;
}

static long open_file(const char *path, long flags)
{
    return call(40, PTR(path), flags, 0644);
}

static unsigned length(const char *text)
{
    unsigned size = 0;
    while (text[size])
        size++;
    return size;
}

static void say(const char *text)
{
    call(43, 1, PTR(text), length(text));
    call(99, PTR(text), length(text), 0);
}

static __attribute__((noreturn)) void finish(long code)
{
    if (code) {
        char message[] = "DMA01A failure 00\n";
        message[15] = '0' + code / 10;
        message[16] = '0' + code % 10;
        say(message);
    }
    call(20, code, 0, 0);
    __builtin_trap();
}

static long spawn(const char *path, const char *const args[])
{
    return call(39, PTR(path), PTR(args), -1);
}

static long wait_child(long pid)
{
    long code;
    do {
        code = call(32, pid, 0, 0);
        if (code == -2)
            call(21, 0, 0, 0);
    } while (code == -2);
    return code;
}

static void signal_gate(const char *path)
{
    long fd = open_file(path, 0101 | 0200);
    CHECK(fd >= 0 && call(41, fd, 0, 0) == 0, 10);
}

static void await_gate(const char *path)
{
    for (;;) {
        long fd = open_file(path, 0);
        if (fd >= 0) {
            CHECK(call(41, fd, 0, 0) == 0, 11);
            return;
        }
        CHECK(fd == -3, 12);
        call(21, 0, 0, 0);
    }
}

static void check_file(const char *path, const char *expected)
{
    char data[16];
    long fd = open_file(path, 0);
    unsigned size = length(expected);
    CHECK(fd >= 0, 20);
    CHECK(call(42, fd, PTR(data), sizeof(data)) == size, 21);
    for (unsigned idx = 0; idx < size; idx++)
        CHECK(data[idx] == expected[idx], 22);
    CHECK(call(41, fd, 0, 0) == 0, 23);
}

static void worker(char id, char phase)
{
    char dir[] = ROOT "d0";
    char file[] = ROOT "r0.txt";
    char replacement[] = ROOT "n0.txt";
    char ready[] = "/tmp/dmaready0";
    char data[] = "client0";
    char key[] = "dma0";
    dir[sizeof(dir)-2] = ready[sizeof(ready)-2] = data[6] = key[3] = id;
    file[sizeof(file)-6] = replacement[sizeof(replacement)-6] = id;
    const char *mode = phase == 'v' ? "get" : "put";
    const char *kv[] = {KV, mode, key, phase == 'v' ? 0 : data, 0};
    if (phase == 'v') {
        check_file(file, data);
        CHECK(open_file(dir, 0) == -3 && open_file(replacement, 0) == -3, 24);
        long child = spawn(KV, kv);
        CHECK(child > 0 && wait_child(child) == 0, 25);
        finish(0);
    }
    CHECK(call(62, PTR(dir), 0755, 0) == 0, 30);
    long fd = open_file(file, 0101 | 0200);
    CHECK(fd >= 0, 31);
    signal_gate(ready);
    await_gate("/tmp/dmarelease");
    CHECK(call(43, fd, PTR("old"), 3) == 3, 32);
    CHECK(call(153, fd, 0, 0) == 0 && call(41, fd, 0, 0) == 0, 33);
    check_file(file, "old");
    fd = open_file(replacement, 0101 | 0200);
    CHECK(fd >= 0, 34);
    CHECK(call(43, fd, PTR(data), length(data)) == length(data), 35);
    CHECK(call(153, fd, 0, 0) == 0 && call(41, fd, 0, 0) == 0, 36);
    CHECK(call(66, PTR(replacement), PTR(file), 0) == 0, 37);
    check_file(file, data);
    CHECK(open_file(replacement, 0) == -3, 38);
    CHECK(call(198, PTR(dir), 0, 0) == 0, 39);
    long child = spawn(KV, kv);
    CHECK(child > 0 && wait_child(child) == 0, 40);
    finish(0);
}

__attribute__((used, noreturn)) static void workload(const long *stack)
{
    const char *const *argv = (const char *const *)(stack + 1);
    CHECK(stack[0] == 3 || stack[0] == 4, 50);
    if (stack[0] == 4)
        worker(argv[3][0], argv[1][0]);
    char phase = argv[1][0];
    unsigned count = argv[2][0] - '0';
    CHECK((phase == 'w' || phase == 'v') && (count == 2 || count == 4 || count == 8), 51);
    if (phase == 'w')
        CHECK(call(62, PTR("/state/users/0"), 0700, 0) == 0, 52);
    long children[8];
    for (unsigned idx = 0; idx < count; idx++) {
        char id[] = {'0' + idx, 0};
        const char *args[] = {EXE, argv[1], argv[2], id, 0};
        children[idx] = spawn(EXE, args);
        CHECK(children[idx] > 0, 53);
    }
    if (phase == 'w') {
        for (unsigned idx = 0; idx < count; idx++) {
            char ready[] = "/tmp/dmaready0";
            ready[sizeof(ready)-2] = '0' + idx;
            await_gate(ready);
        }
        say("DMA01A all clients hold persistent descriptions\n");
        await_gate("/tmp/dmahostgo");
        signal_gate("/tmp/dmarelease");
    }
    for (unsigned idx = 0; idx < count; idx++)
        CHECK(wait_child(children[idx]) == 0, 54);
    say(phase == 'w' ? "DMA01A WRITE PASS\n" : "DMA01A REOPEN PASS\n");
    finish(0);
}

__asm__(".global _start\n_start:\nmov %rsp,%rdi\nand $-16,%rsp\ncall workload");
