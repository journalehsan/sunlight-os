# PRISM-PROCESS-01A — PARTIAL

Generation 9 passed the two fixed managed packages, repeated and overlapping
execution, scoped record persistence, stream transfer, cancellation and cold
boot. The [ledger](PRISM-PROCESS-01A-results.json) records 26 PASS, nine
PARTIAL and two BLOCKED gates. The remaining launcher, filesystem and
native mapping limits prevent general PE admission. Keep 7-Zip closed.

* [Terminal excerpts](PRISM-PROCESS-01A-terminal.log) include the initial
  installation, redirection comparison, lease boundary, regression commands
  and cold boot. Terminal control sequences and repeated output are omitted.
* [Serial excerpts](PRISM-PROCESS-01A-serial.log) include identities,
  timing boundaries, resource samples, wait replays and retirement.
* [Launch records](PRISM-PROCESS-01A-launches.csv) join sealed processes
  with native reaps and terminal markers by boot and PID. Order columns
  count observed PE markers within each boot. Missing output is blank.
  Admission failures before sealing are recorded separately in the ledger.

## Design decision at edc7c4d66

Generation 6 matched [the ledger](PRISM-PROCESS-01-results.json) on the
existing SSH guest. UID 1000 ran Compute41, sun-exec compute43 and the
original exit fixture with results 41, 43 and 42.

Keep both prior measured paths and their computation-only policy. Add a
separate opt-in measurement for two local packages. Catalog and sun-exec
own discovery and profile checks. Native Spawn authenticates actual launcher
bytes from copied VFS backing. The measured initializer verifies the whole
manifest and PE before irrevocable attenuation. Run only a fixed Win64
callback fixture after the transition. This separates authority in time
within a single native process. A separate clean address space for arbitrary
code remains outside that guarantee.

Use the synchronous IPC reply target and live session to let the native KV
owner obtain the sealed package digest and UID. Reserve a private namespace
against ordinary KV requests. Use only protected State and bounded records,
including typed HKCU data. Scope this version to the exact package revision.
Use process-local volatile scratch for temporary data. Resolve logical paths
through Prism and allow only enumerated objects. Grant no ambient Home or
configuration access. Preserve virtual HKLM metadata.

Use only inherited standard streams, checked for direction, kind and length,
through existing native read/write and PTY or pipe ownership. Keep arbitrary
IPC and descriptor acquisition closed. Group exit and scheduler reap own
all instance memory and descriptor retirement. Check overlap inside PE
callbacks independently of admission. Never widen 7-Zip entry.

## Installation and approvals

After the original approval rejection, the user authorized deployment to
the isolated installation only. Real paths, distinct disk and State inodes,
the UUID, stopped generation, qcow2 check, ESP verification and staging
hashes identified the target. Each deployment passed approval with explicit
path, disk inode, installation, generation and build guards. The running
installation and payload matched staging after each change.

| Generation | Source | Result |
| --- | --- | --- |
| 6 | 6054caaa7 | Verified original fixtures. Retained as dev-home-previous-g6. |
| 7 | 5579b47c9 | Both packages installed with sunpkg. Private state and paired execution worked. Redirection reverted to the TTY. |
| 8 | 954d3efe6 | CLI stream delegation fixed. Endurance exposed intermittent admission failures. |
| 9 | 80c09e73f | Pending waits retain their deadline. Final installed and cold-tested build. |

The isolated guest is stopped after ACPI S5 and a clean qcow2 check.
Generation 6 remains an internal system disk snapshot, with its manifest
and tag record retained as dev/recovery-gen6.json and
dev/recovery-gen6-snapshot.json. The ordinary previous pointer now names
generation 8. Home and State are separate from disk snapshots. The original
and managed bundles, Downloads sources and synthetic probe files remain
in the isolated Home. No protected VM command, reinstall or push occurred.
The protected disk and State inode and mtime samples matched the baseline.
No complete KV store or unrelated state was read. A prior raw-store check
was rejected before execution. All persistence evidence here comes from
the measured fixtures through their scoped APIs.

## Implementation and limits

The shared Windows profile parser recognizes the exact additional
declaration `bundle-read,private-state,stdio`. The string confers no
authority. The original Compute41 and Compute43 installations keep their
generation 6 loader digest. The new path list and loader digest are
separate build inputs. The copied backing check in Spawn gates eligibility
for slots 2 and 3. No Windows parsing moved into the kernel. A measured
launcher checks the absolute package and executable spelling and all
manifest and PE bytes, then uses NOREPLACE and RW to RX. The fixed PE
entry reserves Win64 shadow space and calls the runtime with a package
marker. It does not import a Win32 DLL.

The seal checks single-task ownership, UID, PTY generation, live Account
membership and the KV endpoint owner. Managed code may use identity, exit,
yield, monotonic time, bounded standard streams and a four-word private
object request to that endpoint. General opens, mappings, thread creation,
other IPC and resealing remain closed. The new loader is still packaged
inside a user-writable installation. Measurement, one-way syscall
restriction and private mappings do not provide a separate launcher VM,
scrubbed memory, physical descriptor removal or a general installation
proof. A mutable replacement must never receive the managed grant.
The test path is unsuitable for arbitrary PE files.

### Files and Registry

* C: selects the installed program. Only the trusted initializer reads its
  inputs. Runtime code and the PE callback are mapped privately.
* D: maps %APPDATA% and %LOCALAPPDATA% to the private selector.
  The only data operation tested by the fixture is an eight-byte
  Data/marker.bin object in KV. No general VFS file API, cache,
  private directory tree or separate runtime data root is implemented.
* T: maps %TEMP% and %TMP% to per-instance memory. The fixture creates
  and removes marker.bin. It has no native filesystem directory.
* H: and %USERPROFILE% convey no authority. No direct user document grant
  was tested. SunShell wrote Documents/prism-01a.txt and verified keep-01A
  across user removal and reinstallation of Managed53 and cold boot.
  Lookup failed with exit 1 during removal. Ring 3 VFS retains authorization.

The existing sunlight-kv loop handles read, create-if-absent and
compare/exchange. It requires the protected State backend and writes
through the existing VFS log at `/state/sunlight-kv/kv.store`.
The kernel reports UID and the sealed four-word package digest only to
the embedded KV owner for its live pending peer and live session. KV
constructs `private-object:<uid>:<digest words>:<slot>`. The ordinary
namespace checks reserve that prefix for KV. There is no client-supplied
key, path or user selector. Package revisions currently create new keys.
The native service serializes individual operations only. The client
has no transaction spanning multiple records.

Slot 1 holds data. Slots 2 and 3 encode Number and Sequence for
HKCU Software&#92;Fixture as DWORD and QWORD with a fixed schema. The
callback requests initialization, a conditional update and rereads.
It uses Registry and a borrowed KeyView for enumeration, short-buffer
checks and typed output. Slot 4 is unused. RegistryFormat remains virtual
and read-only. No approved native settings mapping, raw HKEY table,
reusable Registry Manager transport or privileged write is implemented.
Both packages reported data_new and reg_new on first use and false on
subsequent successful runs. Their different expected marker and Number
values, 51 and 53, were checked in the callbacks. Each successful callback
also created Sequence if absent, attempted a conditional update from 1 to 2,
and verified 2. That proves the post-update value only. Number independently
proves Registry persistence because its create-if-absent result was exposed.
The native owner checks the application namespace. Typed interpretation
and the virtual HKLM write denial are runtime checks. Only borrowed views
were exercised. No independent HKEY lifetime or cross-key atomicity claim.

### Streams and lifecycle

The kernel restricts reads to fd 0 and writes to fd 1 or 2 with 1–4096
bytes per transfer. The filter recognizes the attached TTY, directional
pipes and inherited service files. Native descriptor rights and stream
owners still apply. The callback reports the inherited cwd, arguments
and timing intervals. It writes a start marker to stderr and UTF-8 output
to stdout. The echo mode performs one bounded read. Binary mode writes
a four-byte sample followed by the normal report. Hold mode yields for
1.5 guest seconds to allow overlap. The process returns the callback
status through group exit. No console renderer was added. Windows screen
buffers, input event records, control handlers and complete pipelines
are unsupported. The reported intervals include checks and IPC. The
console interval measures the first stderr write. The original CLI passed no standard slots to Spawn, which rebuilt TTY
defaults. The corrected CLI explicitly forwards slots 0–2 for the declared
managed profile, retaining the empty environment. Desktop callers keep
their existing defaults.

Generation 9 separated stdout and stderr into different files. The binary
file began with 61 00 ff 62. A zero-byte file supplied EOF. Interactive
input arrived in two reads across two invocations, so the echo probe
demonstrates short reads without guaranteeing a complete line. A blocked
read cancelled with Ctrl+C returned 130 and reaped cleanly. The cold
pipeline preserved cold-input, the completion record and its Unicode check
mark. Paired commands share one PTY and use a real pipe. Independent
simultaneous PTYs and full cross-runtime pipeline semantics remain open.

## Measurements and regressions

[Serial extract](PRISM-PROCESS-01A-gen6.log) covers the initial verified
boot only. Compute41 and Compute43 were admitted, sealed, completed and
reaped in separate VMs. Both released 275 frames and 12 page tables with
zero descriptors at reap. The original exit-42 thread and owner also
reaped with zero open descriptors. Tasks stayed at 41, fds at 117 and
private memory at 72,937,472 bytes. Heap increased by 73,448 bytes across
the three cold probes. The two measured admissions took 39.41 and 27.42 ms,
with startup at 35.26 and 37.15 ms. The previous 100-sample medians were
33.62 and 39.65 ms. Two baseline observations cannot estimate a change
or a tail. Mapped bytes are samples, not peak resident memory.

### Defects and concurrent qualification

On generation 8 the interrupted loop reached 302 spawn requests. Four
failed before admission, two writers lost their readers and returned 93,
and Ctrl+C terminated the last pair with 130. All 298 admitted processes
were reaped. The spawn retry path treated a still-pending monotonic sleep
like an interruption. Generation 9 reparks that case with the same deadline
and budget. A completed interruption still fails closed. No VFS receipt or
new grant spans the wait. The final boot recorded 42 pending replays,
including 41 in the endurance workload, with no failed launches.

| Generation 9 series | Requested | Admitted | Callback starts | Expected exits | Reaped | Open at reap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mixed pairs, first session | 1,282 | 1,282 | 1,282 | 1,280 | 1,282 | 0 |
| Mixed pairs, second session | 320 | 320 | 320 | 320 | 320 | 0 |
| Sequential Managed53 | 300 | 300 | 300 | 300 | 300 | 0 |
| Same-package pairs | 20 | 20 | 20 | 20 | 20 | 0 |

Both begin markers preceded either completion in every successful pair.
The producer held its callback for 1.5 guest seconds and the reader
echoed the producer's report through the pipe. This shows overlapping
execution and successful data transfer. The fixed entry calls back into
the measured runtime. It does not show simultaneous arbitrary PE instruction
execution. Managed thread creation stays denied.

The [SSH lease](../../services/sunlight-sessiond/src/ssh_shell.rs) is
30 minutes from session establishment. After 640 pairs it expired during
pair 641. Both tasks exited 129 and released all descriptors and frames.
The PTY was destroyed. Session count went from one to zero, tasks from
41 to 40 and fds from 117 to 114. Reauthentication restored the normal
shell and another 160 pairs passed. The two first-to-last spawn intervals
were 1,773.63 and 408.81 seconds, totaling **36 minutes 22.44 seconds**
excluding reconnect time. Endurance PASS applies to cumulative active
time across that enforced boundary. No single uninterrupted 30-minute
session was qualified. The lease policy was unchanged.

The first sustained pair series grew scheduler slots and sampled heap
by 18,416 bytes between the initial shell and the later warmed shell.
Across the second segment, total used memory was unchanged, 4 KiB shifted
from shared to private, and heap dropped by 16 bytes. Sequential and
same-package runs each began and ended with 41 tasks, 117 descriptors,
73,965,568 private bytes, 5,004,320 heap bytes and no grants or receipts.
Each managed reap released 285 user frames and 12 tables.

### Timings and regressions

No host build ran during the generation 9 benchmarks. TCG latencies in ms
use lower median and nearest-rank p95. Admission starts at executable
acquisition and excludes catalog lookup and pre-acquisition contention.

| Fixture | N | Admission median / p95 | Startup median / p95 |
| --- | ---: | ---: | ---: |
| Prior generation 6 Compute43 | 100 | 33.62 / 53.20 | 39.65 / 54.93 |
| Generation 9 Compute43 | 100 | 47.35 / 71.51 | 49.25 / 77.56 |
| Generation 9 Managed53 | 300 | 58.02 / 97.07 | 40.59 / 61.52 |

The same-boot control was also slower to admit than the historical run.
Median authenticated acquisition took 43.39 ms for the 57,904-byte
Compute loader and 54.53 ms for the 98,864-byte managed loader. This
difference accounts for most of the same-boot admission gap. The historical
control drift remains unexplained. No verification or mapping was removed.
Initial mapped bytes rose from 73,728 to 114,688 and the seal and retirement
samples from 1,126,400 to 1,167,360. Native stack reservation remained
512 pages with four seed and two guard pages. True peak RSS was unavailable.
Storage, Registry and first stderr write each had median 0 and p95 10 ms
at 10 ms resolution. A zero sample cannot distinguish sub-tick latencies.

The final guest passed Compute41, 100 Compute43 launches, original exit 42,
extra argument rejection 76, GNU 1,536 KiB stack under a 2 MiB limit,
four GNU and four native worker joins, and btop 1.4.5. Cold verification
authenticated UID 1000 in 16.19 seconds. Seven managed processes including
two pairs reaped with zero open descriptors. Downloads launch returned 126.
The six installed bundle manifests, loaders and PEs matched stopped
generation 7 readback before and after the cold run.

Host suites in the ledger overlap. The terminal group ignored eight cases,
VFS three and registration two. Allocator coverage included realloc,
coalescing, alignment, reuse and dynamic regions. Prism Shell profiles,
Chronos packaged guests and console pressure passed hosted tests. Native
sunpkg inspected the installed Chronos shell. No native desktop login,
graphical Prism or Chronos session, or full UAC transition matrix ran.

Installed org.7-zip.7za 26.07 still declares the private environment and
bundle-read Windows console profile. Offline readback matched the previous
manifest, loader and executable digests. The inspect example reproduced
the [inventory](PRISM-CORE-02A-imports.json) byte for byte. It has 2,387
DIR64 relocations, 15 of 145 imports recognized and zero bound. Its
loader and package lack managed admission, private storage, Registry
and console grants. It was never executed.

## Reproduction and remaining work

Use the installed generation 9 and verify its ledger identity before
repeating guest tests. For a separate build use source 80c09e73f and
preserve the installed loader pins. The generator rebuilds loaders with
the local libc, so compare generated hashes before any replacement.
Do not install regenerated bundles over the measured copies.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-prism-core-02"
test -f "$SUNLIGHT_VM_DIR/dev/installation.json" || exit 1
tools/vm/dev.sh status
bash tools/build_prism_process.sh
export SUNLIGHT_COMPUTE_SHA256=8548aba39009ec7fcbfffdcd3497eaad92a4d32a710117237345f685f5eb04cf
export SUNLIGHT_COMPUTE_PATHS=/home/user/Applications/Compute41.sunapp/Program/windows-loader:/home/user/Applications/Compute43.sunapp/Program/windows-loader
export SUNLIGHT_MANAGED_PATHS=/home/user/Applications/Managed51.sunapp/Program/windows-loader:/home/user/Applications/Managed53.sunapp/Program/windows-loader
export SUNLIGHT_MANAGED_SHA256=58d9558460d0ac726d15efb0d6fe8b479434c2faecfa609c7f016b3ba355beef
tools/vm/dev.sh build
host=x86_64-unknown-linux-gnu
cargo test --lib --target "$host" -p compat-windows -p sunlight-state-storage -p sunlight-libc --features compat-windows/process-fixtures,file-ops,dynamic-heap,global-alloc -- --test-threads=1
cargo test --lib --target "$host" -p sunlight-kv
cargo test --target "$host" --manifest-path tools/prism-test/Cargo.toml
python3 tools/test_vfs_registration_host.py
```

For repeat checks, start the isolated guest with tools/vm/dev.sh start
--headless, verify and enter tools/vm/dev.sh ssh using the same exported
directory. Both fixtures are installed. Run individually in SunShell.

```sh
sun-exec managed51 cold
sun-exec managed53 cold
echo cold-input | sun-exec managed51 echo > prism-cold.txt
cat prism-cold.txt
sun-exec managed51 hold | sun-exec managed53 echo
sun-exec managed51 hold | sun-exec managed51 echo
sh -c 'for k in 1 2 3;do for i in 1 2 3 4 5 6 7 8 9 0;do for j in 1 2 3 4 5 6 7 8 9 0;do sun-exec managed53;done;done;done'
```

For endurance use the same nested loop with eight outer repetitions and
the mixed pipeline as its body. Count completed pairs through the terminal
and serial records. Reauthenticate after normal session expiry and run
the remaining iterations. Exit SSH, stop cleanly, cold start and verify
again. Compare existing records and reap counts before final shutdown.

Before PRISM-WIN32-01 address the clean launcher boundary, durable
installation lineage, retained filesystem grants and approved settings
mappings. Later work can cover generic CRT startup, stream and argument
adapters, exception handling and authorized import resolution. No new
Win32 import coverage was attempted here.
