# OWL-ASYNC-02 — Linux async daemon migration

## Implemented

- `wiseowl-memoryd`, `wiseowl-memorydb`, and `wiseowl-indexd` now use the
  shared `wiseowl-runtime` Tokio multi-thread runtime, Tokio Unix listeners,
  bounded length-prefixed frames, per-connection tasks, `spawn_blocking` for
  synchronous service/database work, and SIGINT/SIGTERM shutdown handling.
- Index host mode no longer opens an embedded MemoryDB. Its
  `TokioMemoryDbBackend` uses a persistent Tokio UDS connection to the
  independent MemoryDB daemon, preserving transaction ownership and reconnecting
  after a broken connection.
- MemoryDB health responses now include database generation. Generation census
  and verification requests are available over the shared host protocol.
- Linux sockets remain under the private XDG runtime directory with `0700`
  parent directories and `0600` socket files. Peer credentials are read with
  `SO_PEERCRED`; Brain rejects peers from another effective UID and the other
  services derive caller capabilities from the trusted peer UID and configured
  admin UID.

## Topology

```text
Brain ── Tokio UDS ──> Memory (short-term)
Brain ── Tokio UDS ──> MemoryDB (durable)
Index ── Tokio UDS ──> MemoryDB (durable transactions and queries)
```

The native SunlightOS bodies and IPC paths are unchanged. Shared protocol enum
extensions compile on the existing native target.

## Verification

- Host compile: `cargo check -p wiseowl-runtime -p wiseowl-memory -p wiseowl-memorydb -p wiseowl-index -p wiseowl-brain --target x86_64-unknown-linux-gnu` passed.
- Runtime tests: `cargo test -p wiseowl-runtime --target x86_64-unknown-linux-gnu` passed (2 tests).
- Native compile checks passed for MemoryDB, Memory, and Index with
  `--no-default-features --features sunlightos --target x86_64-unknown-none`.
- Disposable multi-process Linux smoke test started all four daemons, verified
  `memorydb health`, `index health` with `memorydb=Ready`, Memory stats, and
  Brain health through their control clients, then sent SIGTERM and observed
  bounded shutdown for every process. Socket mode was `0600`.

## Remaining qualification

The smoke test covered independent startup, real IPC health paths, authorization
metadata, and shutdown. A fixture that performs a durable insert through the
full Brain → Memory/MemoryDB → Index flow, restart-and-read recovery, and
measured latency/throughput/idle-resource series remains for the next
integration-test milestone. Native runtime execution remains subject to the
existing EEVDF divide-by-zero blocker documented by OWL-ASYNC-01.
