# SUNLIGHT-SSH-2D — First native interactive shell

An authorized OpenSSH client reached the native `/bin/sshl` in a disposable
SunlightOS development guest. The installed `sunlight-sessiond` executable
ran as a separate service and created an Account session for a fictional
non-root user. This is isolated development evidence. It does not qualify
the ordinary installed supervisor or production remote access.

See the [first-session transcript](sunlight-ssh-2d-first-session.txt) and
[results ledger](sunlight-ssh-2d-results.json). Earlier requirements and
remaining gaps are in [SSH-2C](sunlight-ssh-2c.md), [SSH-2B](sunlight-ssh-2b.md),
[SSH-2A](sunlight-ssh-2a.md), and [SSH-1G](sunlight-ssh-1g.md).

## Ownership and lifetime

1. The isolated build boots the installed Session Manager executable with a
   fixture switch, the ordinary multiuser PTY broker, and the existing native
   UAC and VFS services. The SSH worker runs in the test process with one
   connection per worker thread. QEMU maps the temporary ports to host
   loopback only; the listener closes when it accepts the test client.
2. Russh proves possession of the offered key. UAC reads the protected policy
   and checks native Account eligibility at authentication and again at shell
   open. It issues a short-lived, single-use proof for that worker and launch
   purpose. Session Manager registers a separate Account session via the
   existing Account lifecycle path. It limits the fixture to eight live shell
   records and a thirty-minute lease per shell.
3. Session Manager creates a PTY in the existing broker, keeps its control
   role, and gives the SSH worker only the master role bound to that worker
   incarnation. The kernel accepts the fixture launch only from the selected
   Session Manager via its bootstrap spawn endpoint. It uses the ordinary
   Account initial spawn path with the recorded credentials and resolves the
   fixed `/bin/sshl` entry. The worker cannot use the spawn endpoint or spawn
   directly. The child receives the ordinary PTY slave arguments used by local
   Terminal and its account environment; it receives neither the listener
   nor the host-key, control or spawn authority. The reserved `ssh` alias is
   outside this path.
4. The native shell uses the existing terminal input, command and PTY output
   code. It binds its own PTY, and Session Manager sets the foreground process.
   The fixture selects a plain terminal prompt compatible with OpenSSH. The
   PTY broker owns input, output and dimensions. Local Terminal still uses
   its existing prompt presentation and local launch path.
5. On orderly shell exit the SSH worker drains output and sends exit status,
   EOF and channel close. Session Manager closes the PTY and drops the Account
   reference after the child settles. A lost worker or expired lease goes
   through the same close path. The broker wakes the slave on hangup; Session
   Manager checks the exact child generation before a bounded kill fallback.
   The kernel reaps the child. PTYs and Account references are allocated
   separately for each account even when two SSH workers share a fixture.

Only a PTY shell request is accepted. Password and root login, exec requests,
subsystems including file transfer, forwarding, and persistent startup are
outside the fixture's authority. The OpenSSH policy run explicitly refused
root, password, exec, SFTP, remote forwarding and a shell without a PTY.
`sshl` retains its normal command policy.

## Qualification boundary

The OpenSSH PTY tests observe welcome and prompt, typed input, ASCII
backspace/Enter, confirmed geometry changes, UTF-8 text and multiline
output, `pwd`, `help`, `env`, `sysfetch --plain`, normal exit, Ctrl+D at an
empty prompt, SSH channel EOF after a complete command, and termination of
the client with a live shell. In the foreground probe, native `cat`
returned typed text, Ctrl+C ended it with status 130, and the shell prompt
returned. Native process credentials are compared with enrollment and
each child is reaped.
The reported USER, HOME and SHELL values come from the guest's account table
and default environment; `id` is not installed in this minimal guest.
SSH channel EOF with an unfinished input line still needs an end-to-end
test. Terminal bytes and native serial evidence are
available; no graphical screen capture of a remote shell was produced.

The disk run builds a disposable Limine GPT/ESP installation of the fixture
and boots it directly as a virtual disk, with a separate protected state
disk. It does not certify regular desktop installation, upgrade or startup.
SSH-2A/B/C passed on separately rebuilt identity, authentication and echo
fixtures. Desktop and Terminal baseline gates ran separately on the
existing desktop ISO. Calculator close and Edit close confirmation passed;
Files visibility and an earlier local TTY shell-ready marker timed out. A
separate graphical Terminal check showed the command's output on the
native desktop, then confirmed window detachment and process reap after
Alt+F4. See the [native local Terminal screenshot](../graphics/ssh-2d-local-terminal-baseline.png).
Simultaneous local desktop and Terminal alongside SSH remains unqualified.

The ledger distinguishes terminal, service and kernel measurements. Runner
process frames, file/socket descriptors, VFS rows and references, PTY
destruction, kernel shell reaps, Mio registrations, Tokio live tasks and a
reusable 1 MiB protected allocation were measured. Those checks do not cover
all IPC objects or global capability references. The protected quota probe
runs after connection settlement, without memory pressure.

The KVM timing sample measured 5.42 ms median from client launch to TCP,
32.10 ms from TCP to the SSH authentication service, 258.10 ms from the
start of SSH authentication to success, 344.79 ms from client launch to
prompt and 13.01 ms for the edited `pwd` round trip. In a matched guest,
one client and shell consumed about 3.59 MiB of additional managed memory
over the already listening fixture. The final soak stayed idle for 900.041
seconds without an OpenSSH application keepalive, then accepted a resize,
ran an edited `pwd` in 21.30 ms and exited cleanly. The shell and fixture
parent recorded no CPU runtime across the measured guest interval. The SSH
worker consumed 4.39% of one guest core; its Mio helper consumed 1.05%.
The ledger preserves earlier disconnects and the parent that spent 72.25%
of one core spinning in native thread join.

The fixture parent now blocks on completion. The native network selector
reuses its readiness request page after an acknowledged handoff and abandons
it on a failed call. This bounds normal page and token issuance over time
without relaxing kernel token retirement.

## Reproduce

Build the native russh peer and EFI/BIOS fixture using the existing native
toolchain and published dependencies:

```sh
bash tools/ssh-russh/prepare.sh
SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom bash tools/build_native_std.sh \
  build --release --locked --offline --manifest-path tools/ssh-russh/Cargo.toml \
  --target-dir target/ssh2b/app --bin ssh-1g
python3 tools/native-c/guest.py --identity-test --ssh-auth-test --ssh-shell-test \
  --isolated-release --build-only --net --restrict-net --cpus 4 \
  --cases tools/ssh-russh/ssh-2d-cases.json --out target/ssh2d-build
python3 tools/ssh-russh/shell_vm.py target/ssh2d-build target/ssh2d-test
python3 tools/ssh-russh/shell_vm.py target/ssh2d-build target/ssh2d-disk --smoke --installed
python3 tools/ssh-russh/shell_vm.py target/ssh2d-build target/ssh2d-idle-test --smoke --idle-seconds 900
```

Use a new output directory for each run. To exercise two simultaneous SSH
connections, build with `ssh-2d-pair-cases.json` and pass `--pair` to the
harness. Use `--policy` for the refusal cases and `--row` for one matrix
row. For the foreground probe, add `--ssh-shell-foreground-probe` at
build time and `--foreground --smoke` at run time. Use
`--channel-eof --smoke` to send a real OpenSSH EOF after a complete command.
Raw VM captures are under
`target/` and the checked-in transcript contains fictional account and
terminal data only. These commands do not use a developer VM or physical
disk.

## SSH-2E entry gates

1. Keep the five-row matrix green with 50 verified cycles as SSH-2E changes it.
   Extend the demonstrated two-client PTY isolation to a working local
   Terminal during SSH interaction in the same live desktop. Preserve
   foreground Ctrl+C for a native child and extend it to pipelines. Exercise
   partial-line/channel EOF, hangup with a running child, expiry,
   allocation failure, stale and foreign PTY roles, and native reap.
2. Integrate an authenticated, versioned service identity through the
   installed supervisor. Prove no ordinary startup listener, then qualify
   installation and upgrade with unchanged external host pins. Bind grants
   to immutable account creation generation and authenticated connection;
   test live revocation between authentication and open, user recreation,
   fail-closed service/worker restart, stale handles, PID reuse, cancellation,
   and descriptor/capability transfer denial. Preserve authorized local
   sessions. Do not depend on a worker thread as durable session identity.
3. Extend the existing PTY, Mio and process inventories to overlap, failure
   and restart, including exhaustion, recovery, global IPC objects and
   capability references. Repeat matched CPU and memory measurements
   with multiple sessions, and replace polled SSH output with native
   readiness before considering sustained service. Measure peak protected
   allocation during concurrency/rekey, prove lock and wipe behavior, and
   prove targeted and pressure-driven swap refusal with an ordinary-page
   eviction-and-restore control.
4. Finish SSH-2A/B storage gates: durable managed enrollment and upgrade,
   live VFS loss and restart, stale handles, read-only refusal, interrupted
   writes/flush and power loss, key rotation and storage rollback,
   confidentiality and media custody. Keep the two existing VFS failures
   separate: missing reply at `file_channel.rs:111` and the candidate test
   expecting ENOENT for the existing seed `/etc/gitconfig`.
5. Preserve the independent OpenSSH disconnect-receipt, full upstream ring,
   AWS-LC native C ABI and network performance gates. Explicitly exercise
   password, root, forwarding, exec and file-transfer refusal against the
   intended profile before any startup change. This milestone does not
   authorize enabling those features or a persistent listener.
