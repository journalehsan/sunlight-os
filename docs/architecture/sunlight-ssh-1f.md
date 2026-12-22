# SUNLIGHT-SSH-1F — native russh dependency integration

The locked ring profile compiles and links as a native SunlightOS ELF.
The smoke application uses an in-memory EOF stream; it starts no SSH
listener and exchanges no SSH messages with a peer. See the
[results ledger](sunlight-ssh-1f-results.json) for independent build,
guest, regression, and interoperability results.

The smoke and TCP regression suite passed on both KVM and TCG, as did
the separate missing-rand fixture. The guest runner observed exit 0 and
resource settlement for every case. The secure mapping's pressure and
targeted eviction tests remain unrun; protocol interoperability is SSH-1G.

The starting points were [SSH-1E](sunlight-ssh-1e.md),
[SSH-1D](sunlight-ssh-1d.md), [SSH-1B](sunlight-ssh-1b.md), and the
[original dependency matrix](sunlight-ssh-1.md#dependency-matrix).

## Dependency matrix

This is the normal/build feature closure for `x86_64-sunlightos`, not
the list of all packages Cargo locks for other platforms or tests.
The [inverse feature trees](sunlight-ssh-1f-evidence/final-inverse-tree.log)
show why features are enabled. The new
[`Cargo.lock`](../../tools/ssh-russh/Cargo.lock) was derived from the
[`ssh-runtime` lock](../../tools/ssh-runtime/Cargo.lock): the new profile
removes the unused default AWS-LC graph and substitutes two pinned path
patches. It reuses the existing Mio, socket2, and Tokio sources and versions.

| Dependency or platform | Native result and scope |
| --- | --- |
| russh 0.66.2 | `default-features = false`, `ring` only. Links real library code and runs client configuration and early EOF handling. No peer, authentication, transport negotiation, or optional cipher/key feature qualification. |
| russh → russh-cryptovec 0.66.2 | `default,ssh-encoding`. The original Unix branch references `nix 0.31.4` (`mman`) even though that dependency is inactive here. The native branch uses a dedicated resident mapping. It keeps zeroization on shrink and clear, wipes capacity before releasing a superseded or dropped allocation, and fails closed on allocation/unmap failure. |
| russh → ring 0.17.14 → getrandom 0.2.17 | ring features `alloc,default,dev_urandom_fallback`; getrandom `custom,default`. The executable registers the documented 0.2 custom callback. The target uses that callback alone; the Cargo fallback feature does not introduce a device or CPU fallback here. |
| russh → getrandom 0.4.4; russh → rand 0.10.5 → getrandom 0.4.4 | `default,std,sys_rng,wasm_js` on the shared instance. The native std wrapper selects `getrandom_backend="custom"`; `__getrandom_v03_custom` is the symbol consumed by the *pinned 0.4.4* custom backend. Both versions call native libc `getrandom(buffer, 0)`, which checks kernel entropy readiness and asks the existing `rand` service. Both fail closed. No third getrandom version resolves in this profile. |
| ring 0.17.14 C/platform support | Uses upstream pregenerated x86-64 ELF/SysV assembly and freestanding Clang C with upstream `RING_CORE_NOSTDLIBINC`. The global stack guard is seeded once from secure entropy before calling any ring C; its failure handler exits the whole process group with status 127. The native TCB's Rust key table is incompatible with a Linux `fs:0x28` canary. Consumers must provide the two symbols and perform this startup step before using the provider. The existing kernel leaves OSXSAVE off; ring's upstream CPUID detection therefore excludes AVX dispatch. |
| libc and threading | No active registry `libc 0.2.192` dependency in the application graph, though it remains in the platform-inclusive lock. Neither native Tokio nor ring depends on a Unix pthread runtime here. Native libc and the std overlay supply process startup/exit, allocation, memory operations, per-thread state and synchronization. The pinned native std source has its own lock and libc 0.2.185 version. |
| AWS-LC default profile | **BLOCKED**. `aws-lc-rs 1.20.0 → aws-lc-sys 0.48.0` still stops at missing `pthread_rwlock_t` in the stock C build. A supported native C ABI, including audited pthread/rwlock, initialization, and entropy backends, remains unqualified. |
| Tokio 1.55.0 → Mio 1.2.6 / socket2 0.6.7 | Tokio features `bytes,default,io-util,libc,macros,mio,net,rt,socket2,sync,time,tokio-macros`. russh selects `net,rt` on non-Wasm targets even with a caller-supplied stream; russh-util 0.66.0 selects macros. Native networking stays on the current-thread I/O driver, with TCP operations on the owner task. No `rt-multi-thread` or UDP support is required by this fixture. |

The stock SSH-1E graph reproduced the getrandom 0.2.17 and 0.4.4
unsupported-target errors, the cryptovec missing-`nix` errors, and the
AWS-LC C compiler failure. Once the entropy and buffer compile errors
were fixed, the next ring link exposed missing ChaCha20 assembly and
`__stack_chk_fail`. The final ELF has no interpreter, dynamic section,
or unresolved symbols. ELF OSABI 0 is the repository's normal native
SysV marking; the guest's native process lane verifies execution.

## Platform patch inventory

| Location | Change |
| --- | --- |
| [kernel mmap](../../kernel/src/process/mmap.rs), [region ledger](../../kernel/src/process/region.rs) | `MAP_NATIVE_LOCKED` reserves zeroed, eager, private RW/NX pages before the caller writes secrets. A 1 MiB per-address-space quota includes rounded pages; ordinary allocation errors and rollback apply. Dedicated VM regions never merge, cannot be displaced or reprotected, and can only be fully unmapped. Linux compatibility does not expose this flag. |
| [kernel swap](../../kernel/src/memory/swap.rs) | Locked regions are not enrolled as reclaim candidates. The shared swap-out path also refuses their pages before writing ZRAM; targeted fixture fill is restricted to ordinary anonymous mappings. |
| [native libc mman](../../sunlight-libc/src/mman.rs) | Narrow allocation/unmap bridge. Null on failure, no ordinary-heap fallback. Generic `mlock`/`munlock` for existing allocations is still unavailable. Residency covers these buffers, with upstream provider, Rust stack/heap, and OS-wide secret storage remaining separate concerns. |
| [CryptoVec patch](../../tools/ssh-russh/patches/russh-cryptovec-0.66.2.patch) | Wires the native allocation lifecycle into the existing zeroization path; upstream host memory lock behavior is retained. |
| [ring patch](../../tools/ssh-russh/patches/ring-0.17.14.patch) | OS RNG target and ELF/freestanding C settings only. The patch does not change algorithms, instruction detection, or provider validation. |
| [smoke application](../../tools/ssh-russh/src/main.rs) | Registers both entropy callbacks and stack protection glue, tests concurrent entropy with four joined native threads, provider AEAD and invalid-tag rejection, CryptoVec growth/clear/drop, allocation policy and quota recovery, russh early disconnect, and Tokio shutdown. |
| [replay helper](../../tools/ssh-runtime/mio_matrix.py) | Adds opt-in QEMU network restriction and networkless replay. Existing defaults are preserved. |

## Reproduction

Requires the pinned Rust toolchain, Clang (for freestanding ring C),
cached pinned crates, Limine and QEMU. On a cold crate cache first fetch
the unpatched SSH-1E lock with `cargo fetch --locked --manifest-path
tools/ssh-runtime/Cargo.toml`. The patch staging script checks each
registry archive against its original lock checksum and applies the two
local diffs under ignored `target/ssh1f/vendor`.

```sh
bash tools/ssh-russh/prepare.sh
SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom bash tools/build_native_std.sh \
  build --release --locked --offline --manifest-path tools/ssh-russh/Cargo.toml \
  --target-dir target/ssh1f/app
SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom bash tools/build_native_std.sh \
  build --release --locked --offline --manifest-path tools/ssh-runtime/Cargo.toml \
  --features mio-probe,native-entropy-probe --target-dir target/ssh1f/network
bash tools/build_native_std.sh build --release --locked --offline \
  --manifest-path tools/tokio-tcp/Cargo.toml --target-dir target/ssh1f/tokio
python3 tools/native-c/guest.py --isolated-release --net --restrict-net \
  --cpus 4 --timeout 300 --cases tools/ssh-russh/cases.json --out target/ssh1f/positive-tcg
python3 tools/ssh-runtime/mio_matrix.py target/ssh1f/positive-tcg target/ssh1f/positive-kvm \
  --restrict-net --cpus 4 --memory 2048 --timeout 300 --expect-exits 0 0 0 0 0 \
  --marker '[SSH1F] configuration, stream EOF, current-thread shutdown PASS'
python3 tools/native-c/guest.py --isolated-release --without-rand-service \
  --cpus 4 --timeout 180 --cases tools/ssh-russh/denied.json --out target/ssh1f/denied-tcg
python3 tools/ssh-runtime/mio_matrix.py target/ssh1f/denied-tcg target/ssh1f/denied-kvm \
  --no-network --cpus 4 --memory 2048 --timeout 180 --expect-exits 0 0 \
  --marker '[SSH1F] entropy unavailable: both backends and ring fail closed PASS'
```

Use fresh guest output directories on replay. QEMU gets no disk and no
host forwarding. The positive guest uses restricted user-mode networking
for the existing TCP probes. The rand-negative guest has no NIC.

Hosted check: run `cargo run --release --locked --offline --target
x86_64-unknown-linux-gnu --manifest-path tools/ssh-russh/Cargo.toml`.
Relevant hosted regressions: `cargo test --offline --target
x86_64-unknown-linux-gnu -p sunlight-net -p sunlight-ipc -p sunlight-libc --lib`.

## SSH-1G entry criteria

1. Use the same locked ring profile, both entropy callbacks, stack
   guard startup, isolated guest, and the current-thread TCP owner task.
   Inventory and independently build any additional SSH features proposed
   for interoperability.
2. Qualify the locked page lifecycle under direct and pressure-driven swap,
   including an ordinary-page control and teardown/reallocation under
   pressure. Establish the peak concurrent CryptoVec budget for the fixture.
3. Run an isolated interoperability fixture with disposable keys and explicit
   peer-key verification. Collect independent negotiation, authenticated
   transport data, error handling, disconnect, FD/registration and process
   settlement evidence. Document the actual algorithms selected on both
   ends. No daemon, durable host keys, login, remote shell or forwarding is
   authorized by SSH-1F.
