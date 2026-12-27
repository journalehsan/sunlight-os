# SUNLIGHT-STORAGE-02A — generation 58 incident

**BLOCKED. Keep dev running.** The operator declined forced exit. The protected
State lease remains unreleased. No guest commands, restart, third shutdown,
disk inspection, backup, repair, deployment or ingestion occurred during this
investigation. No production code or OWL qualification result changed.

[Results](sunlight-storage-02a-results.json) · [Serial and test extracts](sunlight-storage-02a-evidence.txt)

## Evidence and timeline

On 2026-12-27 UTC, host capture began at 05:18:15. QEMU PID 700777
started at 05:05:05 UTC, UUID e44cea13-571a-4ca5-99f5-d9b683f4869f.
The installed OS uses IDE disk.qcow2. Protected State is a separate virtio
drive backed by vm/ssh/state.raw. Home uses vm/dev/home.raw on virtio.
dev.sh status and version, the serial build markers and independent staging
hashes agree on generation 58, alpha-ssh, dirty c77f6de2d. Exact byte searches
located VFS, KV and all four Wise Owl images in that kernel. This identifies
the embedded payload. There was no live address-space dump.

Private host evidence in vm/incident-02a-700777 includes both serial logs,
QEMU logs (empty), launch, installation and previous manifests, version,
host process and thread observations, embedded offsets, two UUID-checked
tools/vm.py QMP snapshots, the prior Owl ledger and test logs. Verify there
with `sha256sum -c SHA256SUMS`. These files preserve evidence only.
The development logs rotate on launch. Keep this directory private.

| Guest event | Observation |
| --- | --- |
| Previous boot, generation 57 | Both leases synchronized. Dispatch 164730 ms, success 164740 ms. Prior Owl work failed on WAL open. |
| Generation 58 startup | VFS PID 3 incarnation 50 epoch 1. MemoryDB PID 38 registered after identity activation. Index PID 40 restored state and discovered DB. SSH authenticated UID 1000. |
| After tick 1085, serial 1481–82 | KV PID 27 reported State startup BadFd. Index reported create state temp. This is observation order. The first failing syscall was not logged. |
| Subsequent startup | Five KV inventory errors (-5), SSH authorization store unavailable. Index reported the same open failure again at line 2254. |
| ACPI 73780 ms | Session settled at 73920. No open descriptions or refs. Both leases active, no pending blocks, transport, mappings, retained data or pending flush. Each retained 20480 DMA bytes. |
| 73950–73960 ms | Lease 1 sync failed. Home lease 2 synchronized and released. VFS returned EIO and kernel refused power-off. |
| Guest Shutdown 101080 ms | Same lease 1 failure and reply in one clock tick. |
| Host 05:22:06 UTC | Same running PID. Four KVM threads sampled in kvm_vcpu_block. State and Home operation counts unchanged across roughly 215 seconds. |

No supported authenticated guest session was available after the authorization
failure. Serial and QMP cannot enumerate private service queues, all guest
FDs, individual task wait reasons, wakeups or the original IPC request.
The serial scheduler continued reporting memory samples. Host thread waits
do not establish guest scheduling fairness.

## Failure analysis — PARTIAL

The failure is a completed negative settlement reply. The strongest inference
from the two identical log sites is that **FatFs.poisoned was already set**
when shutdown tried to synchronize. In services/vfs_server/src/directory/attachment/native.rs,
SETTLE_SHUTDOWN passes a DMA tracker to unmount. An already latched
Fat32 media error would enter the unclean provider branch before the
observed synchronization message. A new native flush error in Fat32::sync
would latch media uncertainty and change the second attempt's path.
The ordinary non-USB Device is available, writable and has no special
barrier-only error classification. Root stat requires no directory read.
The remaining local rejection is sync_dir's ensure_healthy check. The
backend moves into withdrawal work and back to Closing on error, retaining
the poison flag. A retry cannot clear it.

In sunlight-fs/src/vfs.rs, mutation can poison the backend on FatError::Io
even before modification. A failed canonical lookup after successful stable
rename can also poison it. Existing handles then return BadHandle and new
opens can fail with Io. The earlier KV and Index errors fit these effects.
Index collapses all open errors for /state/wiseowl-indexd/state.tmp into
one string. No evidence selects the original mutation, caller, directory,
cluster, request ID or transaction. In particular the injected bad chain
below is **not established on SUNSTATE**. Do not clear the flag. The
next isolated reproduction should capture the first transition to poisoned,
operation, FAT error, modification state, request identity and lease before
trying any correction.

Neither attempt hung waiting for a flush, lease release, queue credit or
self-reply. No evidence of a stuck lock, missed wake, mismatched reply,
starvation or QEMU I/O failure at settlement. Earlier timeout, handle race,
resource pressure, rejected guest I/O or metadata error cannot be excluded.
The previous boot exercised less WAL traffic. Reviewed the local service
identity/path authorization and deferred reply changes, FAT hardening
8a164c696, Home 57d4e4a17, DB transport 70b5bcd3e, IPC telemetry
6c4e3da6e and scheduler history. No causal scheduler evidence warrants
changing scheduling, IPC or queue sizes.

## Persistence obligations

1. Index provisions through MemoryDB using deferred service replies.
   database.rs appends encoded Begin, record and Commit frames before
   making the transaction visible. NativeFsStore writes
   /state/wiseowl-memorydb/WAL/wal-000001 with append, loops on short
   writes and checks close. An append failure fences later appends.
   Unlike the host store, native write_bytes does not request file_sync.
   **A logical Commit has no independently demonstrated barrier here.**
   Index writes and closes state.tmp then renames to state.bin. FAT flushes
   destination publication before source deletion and again before freeing
   the old chain. Such volume barriers can cover previous WAL writes.
   The last successful State barrier cannot be linked to a frame.
2. Kernel file continuations bind caller, epoch, token and reply. See
   kernel/src/ipc/vfs_registration/file.rs for five-second expiration,
   private caller validation and mutation-pending exceptions. Timeout
   does not establish rollback. VFS open.rs locks description then filesystem
   across append offset selection and write. Close drops ownership. Explicit
   native file_sync checks write rights and routes SYNC to the FAT barrier.
3. VFS owns FAT metadata, file handles and protected attachment retirement.
   The namespace guard is released before work.synchronize. The kernel
   authenticates lease and extent under the binding lock in vfs_n1j_test.rs.
   Native sector operations 0x101/102 and barrier 0x103 use device_lease
   tickets and vfs_n1i_test.rs execute/barrier, typed VirtIO completions
   and exact ticket settlement. Write completion alone establishes no
   durability. This path has no independent Storage daemon queue.
   USB unclean retirement is inapplicable. The kernel retains the S5 gate.

## Hosted regression and measurements

The added sunlight-fs storage test uses an in-memory protected mount,
two-slot cache, four bursts totaling 44 synthetic records and 59138 bytes,
257-byte writes, interleaved reader and writer handles, explicit sync per
burst and four 11587-byte temp publications. These sizes follow prior
evidence and cross cluster boundaries. A final unsynced write and open
handles exercise busy shutdown, close, successful withdrawal and remount
byte checks. A second fixture injects an invalid first cluster on another
file before mount. Extension fails validation, invalidates the reader,
blocks temp creation and refuses two withdrawals without new device
mutations or flushes. This tests the refusal mechanism, not the initiating
incident. No true parallel native clients or service crash were exercised.

```sh
cargo test --locked --target x86_64-unknown-linux-gnu -p sunlight-fs -p sunlight-fat -p sunlight-vfs-server --features sunlight-vfs-server/vfs-c2e-candidate --lib
cargo test --locked --target x86_64-unknown-linux-gnu -p sunlight-vfs-server --lib
```

PASS for 155 FS, 27 FAT, 117 candidate VFS and 113 default VFS tests,
including cancellation before and during flush and transport loss.
QMP State recorded 87254 reads, 2097 writes and 51 flushes, zero failed
or invalid operations. Cumulative means were 23.0 µs/read, 30.9 µs/write
and 0.957 ms/flush. These are QEMU device statistics. There are no
individual samples for median or p95, guest commit latencies, ingestion
throughput or post-fix comparisons. Guest used memory was 225783808 bytes
at tick 1085 and 224657408 at tick 101616 (36 tasks). Process RSS on
the host was 684396 KiB at the second observation.

## Recovery boundary and remaining gates

Live recovery BLOCKED. There is no supported in-place revalidation of this
protected attachment. Ordinary interactive withdrawal is denied. A third
shutdown offers no demonstrated recovery path. Preserve the current process.

If separately authorized later, follow [STORAGE-01A](sunlight-storage-01a.md).
Refresh logs and UUID, process start time and all backing paths first.
A controlled QMP quit risks losing dirty data. Confirm process absence,
stopped status and no open users of all images before inspection. Preserve
offline evidence and hashes. Check QCOW2 without repair, GPT and ESP,
read-only Home partition export and fsck.fat -n, and State FAT copies,
chains, LFN entries, cross-links, orphan allocation, FSInfo and expected
BIOS exclusion signature. Inspect both Index names and WAL frame CRC,
sequence, transaction boundaries and tail without replaying into originals.
Compare SSH key and authorization hashes with trusted history, then verify
KV, vault, accounts, session configuration and installed payload. Stop for
approval and preserve an offline backup before any repair. Isolate any
fault reproduction from the installed media. Generation 58 auto-provisions
at startup, so prevent automatic reingestion before the next installed boot.

Offline integrity and data loss are unknown. Prior OWL evidence identified
four logical transactions and 32 chunks. Zero through four may survive.
The 47-document, 376-chunk target remains unverified natively. No deployment,
update preservation, native stress, three cold cycles, replay, deduplication,
replacement, provenance, grounded answers, citations, long response or
UTF-8/Markdown verification. The existing 64 KiB transport remains intact.
