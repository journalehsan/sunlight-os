# SUNLIGHT-SERVICE-MANAGER-03A.2 — Concurrent sessions and resource accounting

24 December 2026 · [Qualification ledger](sunlight-service-manager-03a-2-results.json)

**SERVICE-MANAGER-03B: GO for ordinary non-storage supervision work.**
The one-shell limit belongs to the development desktop worker. It does not
block that work. The restart evidence covers the authorized timezone pilot;
each further unit still needs its own readiness, dependency and loss contract.

| Scope | Decision | Boundary |
| --- | --- | --- |
| A. Ordinary non-storage supervision | GO | Continue 03B with bounded, per-unit admission. Timezone is the demonstrated manual restart. |
| B. Automatic sunlightd recovery | NO-GO | A successor still lacks proven reconciliation of surviving children, spawns, endpoint ownership and reap receipts. |
| C. Display and Input recovery | NO-GO | A working desktop during timezone restart does not prove window, input or device handoff. |
| D. Storage-owner recovery | NO-GO | Shutdown settlement does not qualify recovery of live leases, dirty state or uncertain DMA. |
| E. Development SSH concurrency | GO for two isolated workers; NO-GO for two shells on the manual worker | Two distinct accounts and two sessions for one account work with distinct owners. One remote shell alongside graphical Terminal works on the desktop. |

## Why the second client closed

[03A](sunlight-service-manager-03a.md) and [03A.1](sunlight-service-manager-03a-1.md)
tested the desktop fixture. The earlier missing PTY handler prevented even
the first launch. Its private embedding repair is retained. In this run the
second desktop transport established TCP and authenticated by public key.
The first refusal was the owner equality check in
[Session Manager](../../services/sunlight-sessiond/src/ssh_shell.rs), on
`SSH_SHELL_OPEN`, **before** Account registration, PTY creation or spawn.
The new refusal record identifies the authenticated owner and the one live
record. The first shell returned fresh output. There were spare PTY and TCP
slots and no second shell launch. The guard was already in bb9b75c34.

| Dimension | [SSH-2D pair](sunlight-ssh-2d.md) | [SSH-2D.1 desktop](sunlight-ssh-2d-1.md) |
| --- | --- | --- |
| Release and embedded inputs | Restricted native-C guest, `ssh-1g --ssh-auth-peer --remote-shell-pair`, fixture UAC, PTY, sessiond, sshl and net | Alpha SUNRES01 plus `ssh_dev`, sunlightd unit, native `ssh-dev-worker`, development services and Alpha shell |
| Transport | Two single-accept listeners (22022/22023), each with its own worker thread and native caller PID | One persistent listener (22022), concurrent Tokio tasks on the same native worker |
| Session Manager | Separate service with bootstrap spawn capability | Supervised daemon resolves spawn by name; same eight-record shell table, one per owner and 30-minute lease |
| Authorization | Disposable enrolled iris (2101) and plain (2103), or iris twice | Sole enrolled user (1000). A second client sharing the worker is denied regardless of the free table entries |
| PTY / TCP capacities | 16 / 128; the two listeners close after accept | 16 / 128; local Terminal also uses the broker and the listener persists |
| Host exercise | Two pinned clients held open together, independently resized and driven | Two sequential successes in the older regression were insufficient; the new check overlaps clients and requires the refusal marker |

The PTY master identifier uses PID and foreground incarnation. Session Manager
uses PID, account credentials and address-space generation. Their generation
numbers are distinct domains. The check correlates the worker PID and uses
the actual Session Manager comparison for the refusal. There is no evidence
of a global single-session or per-UID cap in the tested pair.
[SSH-2C](sunlight-ssh-2c.md) instead linked the remote registry into an echo
broker; it did not run this shell path. The native-C fixture has no desktop.
Two remote shells plus a graphical Terminal in one guest are **unqualified**:
neither authorized fixture supplies that topology.

## Independent inventories

The [broker](../../services/pty_server/src/main.rs) walks live slots at startup,
create, foreground binding, resize, close and owner cleanup. Slot lines give
ID, generation, UID, creator, master, foreground PID, geometry and closing
state. Allocation is synchronous with no broker pending queue. A half-closed
live slot still consumes capacity. Destroy releases the slot synchronously;
there is no separate broker zombie list. Child reap is checked independently.

[TcpManager](../../sunlight-net/src/tcp.rs) walks the actual slot map and
smoltcp states. [net_server](../../services/net_server/src/main.rs) joins
those counts with its waiter table, summed socket interests and ticket count.
Pending accepts are a subset of slots. The 132 shared protocol storage entries
are not the 128 application TCP slots. Topology changes are logged immediately;
waiter-only changes are sampled at 250 ms. A closing stream remains charged
until removal. The paired runtime separately asserts zero Mio registrations,
waiters and reserved TCP buffers, balanced allocations and joined tasks. A
desktop listener normally retains one accept interest. Counts do not measure
all kernel capabilities or all internal runtime objects.

## Profile guard

[Kernel packaging](../../kernel/build.rs) builds the six participating
executables through Cargo's incremental cache and embeds their private
`OUT_DIR` copies. [The verifier](../../tools/stage_service.py) requires a
successful Cargo artifact for the exact binary and release path, checks
resolved fixture features and userspace ELF entry, and records source,
features, Cargo profile and SHA-256 beside the staged bytes. PTY, network,
Session Manager, UAC and sunlightd have additional binary marker checks.
The shell uses Cargo feature evidence. The separately staged native worker
has a development listener marker and hash, not a nested Cargo receipt.
Ordinary kernels have no worker include. Native-C continues to use its
explicit manifest. This prevents accidental profile mixing; it is not a
signature or supply-chain attestation.

Both release builds were checked against their stripped kernels: each
expected artifact occurred once, and the opposite build's variants were
absent. The ordinary image contained no worker. Negative tests rejected
both directions of a simulated Cargo feature mismatch and both directions
of an actual opposite-profile PTY ELF with apparently matching metadata.
The native-C kernel was checked separately for the five support ELFs and
the rebuilt peer. Historical source and artifact controls are in 03A.1;
the new pair is a reconstruction from current sources, not a bitwise
replay of the historical kernel.

## Native results

| Release fixture | KVM 1×512, 1×2048, 4×512, 4×2048 MiB | TCG 4×2048 MiB | Disposable installed disk |
| --- | --- | --- | --- |
| Isolated pair | 4 pairs per row | 4 pairs | 4 pairs, KVM 1×2048 |
| Graphical development | Terminal, duplicate refusal, normal and abrupt logout, reuse and S5 on all four | Same smoke passed on fresh run | Not an installed SSH service |
| Ordinary Alpha with disposable trusted state | Pilot and S5 on all four | Pilot smoke and S5 | 50 restarts and S5, KVM 4×2048 |

The final 24 pairs comprised 12 distinct-account and 12 same-account
pairs. Each guest reused two slots across generations 1–4. Separate
91×32 and 108×39 grids matched the broker's foreground PIDs, native UID/GID
and distinct master identities. Each shell exported its own value; both
read it back, and the survivor read it again after the first retirement.
Twelve first clients exited normally and twelve were killed. The remaining
client then closed the other way. All 48 shells reaped, with guest status
0 or 129. Each guest balanced 16 TCP allocations and releases. The interval
from first observed closing stream to all slots free was 200–440 guest ms,
including the survivor command. The peer enforces a 15-second settlement
bound. The isolated runner exits via debug-exit after cleanup, not ACPI.

| Owner sample | PTY allocated / free | TCP listening / established / closing / free |
| --- | --- | --- |
| Pair before listeners | 0 / 16 | 0 / 0 / 0 / 128 |
| Pair listening | 0 / 16 | 2 / 0 / 0 / 126 |
| Both interactive | 2 / 14 | 0 / 2 / 0 / 126 |
| First stream closing, one survivor (sample) | 1 / 15 | 0 / 1 / 1 / 126 |
| Pair settled | 0 / 16 | 0 / 0 / 0 / 128 |
| Development desktop, Terminal and remote | 2 / 14 | 1 / 1 / 0 / 126 |
| Desktop after both clients and Terminal close | 0 / 16 | 1 / 0 / 0 / 127 |

These are independent owner observations, not atomic cross-service reads.
The additional refused transport briefly reached two established streams
plus one listener. In the 4-vCPU development pilot Session Manager logged
duplicate owner 36:88; the PTY master was 36:85. Remote PID 50 kept PTY
2:1 across **50 consecutive timezone restarts**. The native probe checked
each reported replacement PID, stale endpoint rejection, generation,
restart count, fresh service reply, date and blocked MemoryDB restart.
Serial order was ready → exact reap → replacement spawn, with 51 distinct
ready instances and 50 reaps, from PID 14 generation 46 to PID 310
generation 630. No overlapping timezone instances or unexpected SSH
retirement were observed. The next login received PTY 2:2, PID 315.
Terminal rendered status during SSH and dependencies after remote teardown;
Alt+F4 detached and reaped it. All final graphical and ordinary runs
confirmed VFS settlement before S5. The ordinary 1-vCPU 2048 MiB live
control also completed 50 restarts; other ordinary live rows ran one.

Earlier attempts are retained in the ledger. The historical survivor
assertion expected a home directory, but the minimal guest printed `/`
and a fresh prompt. It now checks the connection's exported value.
One desktop probe incorrectly equated generation domains. One TCG capture
missed the rendered status despite successful command exit. Another TCG
run recorded three local PTYs for one Terminal before SSH, only one with a
foreground child. The remote slot released; the old one-local-slot
assertion stopped that guest before Terminal shutdown. The source retries
timed-out CREATE calls, but the cause and eventual release of those two
extra local allocations were not established. The harness now checks the
measured local baseline and requires zero after Terminal closure. The
fresh TCG run had one local slot and passed. This does not qualify repeated
local allocation timeouts or establish a general leak-free desktop.

## Reproduction

Use the SSH-2D native peer build, replacing its cases file with
`tools/ssh-russh/ssh-2d-mixed-cases.json`. Use new private output directories:

```sh
python3 tools/ssh-russh/mixed_vm.py target/sm032-final-build target/new-matrix kvm-1-512 kvm-1-2048 kvm-4-512 kvm-4-2048 tcg-4-2048 installed
cc -Wall -Wextra -Werror -Os -ffreestanding -nostdlib -static -no-pie -fno-stack-protector -Wl,--build-id=none tools/tests/service-manager-03a.c -o target/SM03A.ELF
SUNLIGHT_SSH_DEV=1 ./tools/build.sh --release target/dev-check
python3 tools/test_service_manager_03a2.py target/dev-check.iso target/new-desktop kvm-4-2048 --probe target/SM03A.ELF
SUNLIGHT_TRUST_LEGACY_STATE=1 ./tools/build.sh --release target/ordinary-check
python3 tools/test_service_manager_03a.py target/ordinary-check.iso target/new-ordinary --cpus 1 --memory 2048 --cycles 50 --probe target/SM03A.ELF
```

The desktop build assumes the SSH-2D.1 native worker is staged as in
`tools/runs.sh`. Use the same probe without `--probe` for other graphical
rows; use `--source disk` on the ordinary harness for a disposable install.
The existing development state and VM are not inputs. The ledger includes
local evidence paths and hashes; private keys and raw logs stay under
ignored target directories. Host tests passed for PTY, networking and
Session Manager (70 total). No authorization, scheduler, restart or
storage-owner policy changed.
