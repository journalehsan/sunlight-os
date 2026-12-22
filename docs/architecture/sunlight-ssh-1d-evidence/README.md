# SSH-1D execution evidence

| Evidence | Scope |
| --- | --- |
| `tcg-first` | Initial native attempt, retained ENOMEM result |
| `tcg-1cpu-2048`, `kvm-*` | Same hashed release ISO; native public Mio TCP qualification |
| `matched-tcg`, `matched-kvm` | Same supplemental release ISO; registry replacement, forced exit and cleanup; Mio/socket2/adapter measurements |
| `regression-soak` | Three successful native case exits: socket2, async adapter and Mio after 900 seconds with zero idle WAIT submissions |
| `registration-memory` | Native task memory before and after 65 registrations; service TCP inventory unchanged |
| `desktop-existing-iso` | Separate ordinary image; DNS/NTP and TLS startup, shell marker timeout |
| `hosted.log` | Hosted sunlight-net, sunlight-ipc and sunlight-libc suites |
| `tokio-net-exact.log` | Native compile-only Tokio `net` edge with no direct Mio probe features |

The QEMU command, guest serial output and build identity files refer to
isolated outputs under `target/ssh1d`. ISO digests identify the embedded
executables; the binary artifacts themselves are not retained here. Read the
case exit and cleanup lines together: QEMU debug exit 33 also occurs when
the fixture completes with an unexpected individual case exit.
