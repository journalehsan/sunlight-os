# SUNLIGHT-SSH-2C — development sessions and PTYs

[Qualification ledger](sunlight-ssh-2c-results.json) · [Authentication](sunlight-ssh-2b.md) ·
[Identity](sunlight-ssh-2a.md) · [Transport](sunlight-ssh-1g.md)

## Ownership

The normal Session Manager in services/sunlight-sessiond/src/main.rs
creates local session records, publishes Account authority and supervises
desktop components. Its TTY path and Terminal's spawn_shell use numbered
sshl entries. Terminal normally creates a PTY, binds a slave to a child,
and supervises that child. The loader and RAMFS select /bin/sshl and
/bin/sh for Sunlight Shell. The /bin/ssh spelling is reserved for the
future SSH client; the existing negative shell test checks its absence.
No alias migration was necessary.

The native C guest has no local login or Display. Its explicit
--ssh-session-test mode requires the restricted SSH-2B identity fixture
and an isolated release. It boots a dedicated build of pty_server and
links sunlight-sessiond's remote registry into that process. This uses
Session Manager's checked identity allocator with the high bit set and
avoids starting a desktop manifest. It does not exercise the installed
sessiond daemon, publish a desktop session or change a process UID.
The ordinary broker loop and the authentication-only fixture are separate.

Each one-shot SSH process has one connection and one native protocol
thread. The trusted russh verified-key callback asks UAC for an optional
grant. UAC checks current Account and authorized-key records, then sends
the kernel-supplied caller badge and UID/GID to the broker. Kernel admission
checks the selected UAC or designated SSH process and the boot broker.
Only UAC may arm a record. The broker obtains thread PID and incarnation
from PTY credentials. Neither a numeric ID alone nor a caller-supplied
UID authorizes a terminal operation. The trusted fixture owns proof
verification; the kernel cannot independently establish key possession.

A pending grant expires after five seconds. One channel open consumes it.
The resulting session expires after 25 seconds or earlier on termination,
owner death, EOF or cancellation. The broker reaps on timed receive while
records exist. The SSH owner also enforces its connection deadline.
This binding depends on one connection per thread; never share it across
connections. IDs are scoped to the guest boot. No spawn capability,
desktop resource, shell, password, forwarded port or file service is issued.

The only subsystem is sunlight-pty-test. The broker validates bounded
geometry, allocates its existing PtySession under the authenticated UID/GID
and retains role tokens internally. A synchronous in-broker endpoint drains
the input FIFO and writes the same bytes to the output FIFO. It accepts
at most 256 bytes per SSH data callback. Resizes update the broker's
TerminalWinsize. No child TTY attachment, line discipline or SIGWINCH
delivery to a guest program is claimed. Close destroys the slot; a lost
reply is covered by owner death and expiry. No shared desktop PTY
endpoint is exposed to the development client.

## Reproduction

Run tools/ssh-russh/prepare.sh and the SSH-2A native build with
--target-dir target/ssh2b/app. Use fresh output directories:

```sh
python3 tools/native-c/guest.py --identity-test --ssh-auth-test --ssh-session-test \
  --isolated-release --build-only --net --restrict-net --cpus 4 \
  --cases tools/ssh-russh/ssh-2c-cases.json --out target/ssh2c-build
python3 tools/ssh-russh/session_vm.py target/ssh2c-build target/ssh2c-run
```

The operator generates disposable credentials under a private temporary
directory. Only a temporary loopback mapping enters each restricted VM.
The driver pins the enrolled public key, requests a PTY at 80×24,
resizes to 117×43, compares round-trip bytes, and alternates input closure
with killing the client. It requires guest reaps as well as client results.

## Measured results and limits

All five rows passed ten serial cycles each: KVM 1 and 4 vCPUs at
512 and 2048 MiB, plus TCG 4 vCPUs at 2048 MiB. Each row had five
EOFs and five client kills. Every connection authenticated, consumed
a grant, allocated a PTY, resized and echoed the expected bytes.
All 50 reported zero remaining sessions and PTYs, zero live Tokio tasks,
balanced socket allocations, no remaining waiters, full 1 MiB protected
quota reuse and zero owned frames and descriptors at reap. Runner rows
and references stayed at zero. These samples do not count every IPC
object, Mio registration or capability. No sustained growth was seen
in the measured counts. Raw runs are under target/ssh2c-run4.

Attempts 1–3 failed closed: UAC initially lacked broker lookup, then
exec cleared broker trust before publication. The fix grants lookup only
in the isolated profile and assigns trust after the embedded ELF loads.
The subsequent invalid-size rollback change was tested on the host only.
Hosted tests passed for sessiond (28), broker (13), Terminal (30) and
sshl with std (61). The shell differential driver lacked dash; /bin/sh
returned 1 rather than 2 on readonly assignment. The default native
shell features do not build as a hosted test. SSH-2B, SSH-2A and the
SSH-1G KVM transport regression passed using prior fixture binaries.
Concurrent owners were tested in memory only. The isolated image cannot
qualify desktop coexistence, local graphical lifecycle or installed sessiond.

## SSH-2D prerequisites

1. Qualify installed supervisor identities, immutable Account generations,
   revocation between authentication and open, service restart, PID reuse,
   expiry, cancellation and descriptor transfer. Bind each connection
   independently of a dedicated thread before multiplexing.
2. Exercise the separately running Session Manager and ordinary multiuser
   broker alongside a live desktop. Prove isolation under simultaneous
   logins, allocation failure and recovery, including stale and foreign roles.
3. Verify non-inheritable least-privilege spawn grants, child credentials,
   controlling terminal, foreground ownership, resize, EOF, signal, hangup
   and reap with a non-command child before qualifying an interactive shell.
4. Complete outstanding resource, storage and protected-memory gates from
   SSH-1G through SSH-2B. Require independent Mio, IPC and capability
   inventories and pressure evidence. Keep production startup disabled.

## Separate VFS baseline

SSH-2B reproduced both failures on ad1ee4894: default file_channel.rs:111
unwraps a missing reply; native-c-guest-seed,vfs-c2i1-candidate finds
/etc/gitconfig where the test expects ENOENT. Neither is counted as an
SSH-2C result.
