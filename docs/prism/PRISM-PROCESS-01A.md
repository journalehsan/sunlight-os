# PRISM-PROCESS-01A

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

## Outcome — BLOCKED

The [results](PRISM-PROCESS-01A-results.json) cover all 37 gates.
Automatic approval review treated the deployment target as the protected
VM and rejected the command before deployment. The isolated target has
a distinct path, installation UUID and disk inode. It remains stopped on
generation 6. The candidate at 5579b47c9 is staged only. Its two new
bundles are in Home under Downloads/Prism01A, compared byte for byte with
the generated files. Neither package has been published by sunpkg.
No system update, reinstall or push occurred. No VM operation targeted
the protected installation. Its disk and SSH State metadata samples
were unchanged. This check covers inode and mtime only.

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
* H: and %USERPROFILE% convey no authority. No explicit user document
  grant or remove/reinstall lifecycle was qualified. No documents were
  changed. Ordinary filesystem authority still belongs to Ring 3 VFS.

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
Native persistence, concurrent consistency and handle settlement remain
unverified. No simulated settings are counted as native data.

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
console interval measures the first stderr write. No candidate samples
were collected.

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

The ledger lists host suites separately. The terminal group ignored eight
cases, VFS three and registration two. Console conformance and pressure
are hosted. Native Prism Shell, Chronos, btop, GNU stack, pthread,
native worker joins and interactive cancellation have no candidate
results. Neither the 300 launches, pairs, 30-minute endurance nor
post-deployment cold verification ran. No inference about candidate
settlement follows from generation 6.

Installed org.7-zip.7za 26.07 still declares the private environment and
bundle-read Windows console profile. Offline readback matched the previous
manifest, loader and executable digests. The inspect example reproduced
the [inventory](PRISM-CORE-02A-imports.json) byte for byte. It has 2,387
DIR64 relocations, 15 of 145 imports recognized and zero bound. Its
loader and package lack managed admission, private storage, Registry
and console grants. It was never executed.

## Reproduction and remaining work

Use the generation 6 steps in [PROCESS-01](PRISM-PROCESS-01.md) for
baseline commands. Staging now points to the candidate, so do not treat
generation 6 as matching current staging. Build from the candidate revision
with the same isolated installation. Preserve the old installed Compute
bundles, since the current generator also emits rebuilt Compute loaders.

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

After authorized isolated deployment, verify the installed and running
payload before using the guest installer. Run the following in the guest
individually and check exit status and serial retirement for each PID.

```sh
sunpkg install Downloads/Prism01A/Managed51.sunapp --user
sunpkg install Downloads/Prism01A/Managed53.sunapp --user
sun-exec managed51
sun-exec managed53
sun-exec managed51 echo
sun-exec managed51 hold | sun-exec managed53 hold
sun-exec managed51 hold | sun-exec managed51 hold
```

Require distinct first-use markers and existing records on restart and
cold reboot. Correlate each callback start with completion, group exit
and reap before counting concurrent success. Finish the clean launcher,
private filesystem, stable identity and mapping gates before expanding
PRISM-WIN32-01 into generic CRT startup, stream and argument adapters,
exception handling and authorized import resolution.
