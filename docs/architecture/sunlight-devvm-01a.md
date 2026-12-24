# SUNLIGHT-DEVVM-01A — PASS · 2026-12-24

Generation 4 is ready for DEVVM-02 on this development VM. Stopped,
generation 3 recovery receipt retained. Same vm/dev/disk.qcow2, OVMF vars,
installation, machine UUID, SSH host fingerprint and SUNSTATE. Used dev.sh
build, stop, deploy, start --headless, version and verify. No reinstall,
disk copy, new ISO, cargo clean or new Python files. See
[results and running hashes](sunlight-devvm-01a-results.json).

## Failure and repair

Original vm/logs/ssh-failure.log and cold-2.log retained. Generation 2
reproduction (vm/logs/01a-repro.log): concurrent login, F2 and wallpaper,
uid/gid 1000 session 2, PTY 1:1 foreground sshl PID 46, pwd succeeded.
During timed's 0.pool.ntp.org miss, ssh-dev-worker PID 37 (also task 39)
exited 101. Tokio 1.55.0 src/runtime/io/driver.rs:235:23:

    unexpected error when polling the I/O driver: Custom { kind: Other, error: "native readiness transport: Timeout" }

Session Manager retired PID 46 status 129; PTYs returned to zero. Rebind
failed with 110 during DNS fallback. Guest userspace failure, independent
of the host probe. No full stack or OOM evidence. Source path: Tokio poll
→ Mio SunlightOS selector → net WAIT IPC. The single net server polled
frames and yielded inside synchronous DNS (3 s per attempt, retry and
fallback) without servicing IPC. Yielding schedules other tasks but cannot
dispatch the server's own queue. Mio's 1000 ms arm timeout is interruptible
only after cancellation succeeds; a timeout cancelling a wait can escape
as Other. No trace distinguishes arm cleanup from collect cancellation.
The one-shot UDP exchange had the same starvation path.

services/net_server/src/main.rs and sunlight-net/src/dns/upstream.rs now
defer exchange replies, serialize access to shared exchange buffers and
service network progress, waiters and incoming socket IPC on the existing
10 ms cadence during DNS and UDP waits. No changes to Tokio, deadlines,
kernel or panic handling. ICMP ping still runs synchronously; not qualified.
Boot 3 completed a second SSH login, pwd and retirement while DNS was
outstanding. An extra boot returned four pwd responses through 1074 ms
of DNS observation. All 32 sunlight-net host tests passed including a
silent upstream through both 3 s attempts.

Generation 3 exposed a separate refusal (01a-second.log): one worker
owns multiple connections but sessiond selected only by owner, and two
PTY slots can both have generation 1. services/sunlight-sessiond/src/ssh_shell.rs
and tools/ssh-russh/src/bin/ssh_auth/shell.rs now match authenticated owner
credentials plus PTY ID and generation for status, resize and close.
Both ends must deploy together. Each open still consumes a UAC proof,
creates its own Account session, master/slave roles and fixed non-root
shell. Eight slots, 30-minute lease and owner-death cleanup unchanged.
Updated tools/test_service_manager_03a2.py's obsolete refusal expectation;
exercised the scenario on disk, not that ISO-only runner.

## Installed evidence

tools/vm.py verify checks running state, installed boot and staged/live
hashes, listener announcement, real pinned SSH prompt, fresh non-root
authentication and launch, pwd and matching PID retirement even with
other sessions. Run again after login: post_desktop_ssh is null before
F2 plus wallpaper. These are boot milestones, not continuous UI health.

vm/logs/01a-boot-1..10.log: 3 before, 4 concurrent, 3 after. Checked
identity before login, ran pwd after desktop on each initial connection
and a fresh verify each boot. 20 successful shells, zero panics, unexpected
disconnects or failed sessions, PTY baseline restored, ten ACPI S5 stops.

01a-soak.log and 01a-{combined,mid,end}.ppm: Terminal PID 49, root shell
50 and remote 46 remained responsive for 901.1 s. Local /root, remote
/home/user, concurrent second remote /tmp. Killing only the second host
client retired shell 53 with 129, leaving two PTYs; reconnect 55 exited
0. Files, System Monitor and Voice Recorder opened during SSH, detached
and reaped after Alt+F4. S5 with SSH active, separately with two active
shells (01a-extra-stop.log); no per-shell retirement claim after poweroff.
Guest free: 267/1835 MB used, swap 0 throughout samples. QEMU process
CPU ~71% of one host core from 56 to 901 s including probes; RSS 734216
to 755492 KiB over that interval. No guest CPU split, per-session heap
or continuous allocation counters measured. RSS growth remains unattributed.

## Performance — reference only

Both historical runs report KVM q35, OVMF, four CPUs, 2048 MiB and VirtIO
1280×720, Alpha SSH. Exact firmware bytes and host load not established.
DEVVM-00 used older 98a5db948 lineage, process-start to authenticated F2
5.1 s, listener 4.5 s. DEVVM-01 used wrapper invocation to wallpaper
6.849–6.995 s, listener 5.286–5.432 s, serialized SSH before login.
The increase splits into ~0.8–0.9 s before listener and ~1 s afterward.
Generation 4 serial sampling (~10 ms, wrapper start) brackets the added
live ELF/resource digest output at 774–793 ms from BOOT-SOURCE; SSH
adds roughly half a second when serialized, and wallpaper follows F2
by roughly 0.6 s. These explain the scale, not an exact historical
attribution. No equivalent historical split or instrumentation control.
Kept identity checks and 5.1 s reference; no performance optimization.

Current seconds: first CPU 2.655–2.977, init 3.882–4.222, VFS 4.024–4.359,
DHCP 4.537–5.059, Session Manager 4.853–5.173, listener 4.893–5.194,
SSH prompt 5.522–6.833 depending on order (last timing overwritten,
omitted), F2 5.520–6.048, wallpaper 6.103–6.622. Missing DNS completion
times mean the observer stopped sampling before the line.
