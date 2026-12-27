# OWL-MEMORY-01: Explicit recall through MemoryDB

## Scope

This milestone stores only a fact the user explicitly requested through the public Wise Owl console path. `wiseowl-memorydb` is the canonical durable store. No SQL/Turso backend, snapshot store, generic File API routing, transcript persistence, automatic promotion, or new daemon was added.

## Source audit

| Boundary | Confirmed path | Finding |
| --- | --- | --- |
| Public console | `wiseowl-console/src/conversation.rs`, `wiseowl-console/src/transport.rs` | `ConversationPage::submit_input` sends `ConsoleUiRequestWire::SubmitTurn` through `HostConversationTransport`. |
| Brain host entry | `wiseowl-brain/src/bin_parts/wiseowl-braind-host-body.rs` | Host Brain owns the console request and now dispatches only exact explicit personal-memory commands to a typed adapter. |
| Brain native entry | `wiseowl-brain/src/bin_parts/wiseowl-braind-native-body.rs` | Native entry exists, but this milestone does not activate personal durable memory there. |
| MemoryDB service | `wiseowl-memorydb/src/bin_parts/wiseowl-memorydb-host-body.rs` | Host daemon exposes the existing Unix socket and `DbRequest`/`DbResponse` protocol. |
| MemoryDB library | `wiseowl-memorydb/src/database.rs`, `wiseowl-memorydb/src/protocol.rs` | Existing transactions, records, supersession, queries, payload reads and tombstones are reused. |
| Existing retrieval | `wiseowl-index` and normal Brain pipeline | Reviewed knowledge remains separate. Personal records are not indexed or returned as citations. |

The supplied audit implied a personal-memory route already existed between chat and MemoryDB. The source audit found that normal chat used Brain RAM and reviewed Index retrieval only; no explicit personal remember/recall route existed. The implementation adds that narrow route while preserving the existing owners and lifetimes.

## Interface and privacy

`wiseowl-brain/src/personal_memory.rs` exposes typed `Remember`, `Recall`, `Correct`, and `Forget` operations. Brain never receives a path, capability token, handle, or service credential. The host adapter connects to MemoryDB over its existing Unix socket and checks the trusted peer credential. The owner is the peer UID, not a profile name or chat-supplied UID.

Host qualification used a fresh, explicitly isolated single-profile directory. Same-UID multi-profile isolation is not demonstrated, so this result makes no shared-deployment or cross-profile claim. Personal records use `UserProvidedKnowledge` with `User` scope, the trusted owner, `access_class=personal`, and user-confirmed provenance. They are excluded from Index ingestion. Payloads are not logged by the services.

The accepted commands are:

```text
/remember <fact>
/recall [selector]
/correct <old> => <new>
/forget <selector>
```

Ordinary prose is not parsed as a durable-memory mutation. A successful save/correction/forget response is produced only after MemoryDB returns a successful transaction sequence. Connection failure is reported as unavailable; a mutation timeout or EOF is reported as ambiguous and is never replayed automatically.

Logical forget uses MemoryDB tombstones. Historical WAL records, segments and backups are not erased by that logical operation; a fresh active-record query does not return the tombstoned value.

## Host probe

`wiseowl-memorydb/src/database.rs::host_fs_commit_close_reopen_reads_committed_record` uses the real `Database::open_fs` backend with disposable data. It inserts a synthetic record, commits, drops the database, reopens the same directory, and reads the payload and active state.

Command and result:

```text
cargo test --offline --target x86_64-unknown-linux-gnu -p wiseowl-memorydb --features host host_fs_commit_close_reopen_reads_committed_record -- --nocapture
test ...host_fs_commit_close_reopen_reads_committed_record ... ok
test result: ok. 1 passed; 0 failed
```

This proves acknowledged commit plus clean close/reopen and WAL recovery on the host. `FsStore::append_file` calls `sync_all` for WAL appends, but this test does not establish crash, reboot, power-loss, or backup durability. The host path therefore makes no such guarantee.

## Acceptance transcript

Profile: `/tmp/owl-memory-01c.f0HOMF`; MemoryDB directory: `/tmp/owl-memory-01c.f0HOMF/state/memorydb`; Brain and MemoryDB were terminated and recreated between the restart steps with the same directory. The synthetic transcript was:

```text
id=1  /remember synthetic OWL-MEMORY-01 fact
      Personal memory saved after MemoryDB reported a successful commit.
id=2  /recall synthetic
      Personal memory (remembered user data): - synthetic OWL-MEMORY-01 fact
id=3  /correct synthetic OWL-MEMORY-01 fact => corrected OWL-MEMORY-01 fact
      Personal memory corrected after MemoryDB reported a successful commit.
id=4  /recall corrected
      Personal memory (remembered user data): - corrected OWL-MEMORY-01 fact
id=5  /forget corrected
      Personal memory forgotten (1 record tombstoned).
id=6  /recall corrected
      Personal memory: no matching remembered user data.
```

The cross-process restart sequence used the same real console transport and produced:

```text
seed       -> saved
restart    -> /recall restart synthetic: no matching value after correction
restart    -> /recall restart corrected: Personal memory (remembered user data): restart corrected OWL-MEMORY-01 fact
forget     -> Personal memory forgotten (1 record tombstoned)
restart    -> /recall restart corrected: no matching remembered user data
```

The first post-correction old-value query being empty is expected: correction supersedes/tombstones the old record. The live test was run with:

```text
cargo test --offline --target x86_64-unknown-linux-gnu -p wiseowl-console live_personal_memory_commands -- --ignored --nocapture
OWL_MEMORY_STEP=recall-old ... live_personal_memory_restart_step -- --ignored --nocapture
OWL_MEMORY_STEP=recall-new ... live_personal_memory_restart_step -- --ignored --nocapture
OWL_MEMORY_STEP=forget ... live_personal_memory_restart_step -- --ignored --nocapture
OWL_MEMORY_STEP=recall-missing ... live_personal_memory_restart_step -- --ignored --nocapture
```

With MemoryDB stopped but Brain running, an explicit remember returned HTTP-style rejection `503` with `Personal memory storage is unavailable; nothing was reported as saved.` No successful save was reported. With MemoryDB restored, ordinary `What is an operating system?` returned the normal reviewed-knowledge response and `/recall operating system` returned no matching personal data. The typed route has no handoff into reviewed retrieval or external drafts; no separate external-draft UI smoke was run.

## Status

| Surface | Status | Evidence boundary |
| --- | --- | --- |
| Host console + real Brain + disk MemoryDB | **PASS** | Commit/reopen probe, live console transport, correction, forget, restart, ordinary chat and unavailable-storage checks above. |
| Wayland window | **PENDING** | No separate Wayland window smoke was run in this host qualification. |
| Native Brain/MemoryDB source slice | **IMPLEMENTED; NOT LIVE-QUALIFIED** | Brain dispatches explicit `/remember` and `/recall` before Index retrieval. A one-shot kernel delegation binds the authenticated Console, Brain mediator, active session generation and UID; MemoryDB consumes it only as the kernel-stamped MemoryDB service and stores `access_class=personal` records through dedicated operations. Native build and guest UI/restart evidence remain pending. |

## Follow-ups

Native MemoryD retention (`ttl_ns: None`), cold-spill startup enumeration/recovery, native MemoryDB IPC identity and private `/state` routing, and effective native WAL sync semantics remain separate work. They must be qualified before native activation. These are short-term/native follow-ups and do not change the host personal durable-memory result.

## Native source-slice parity gaps

The native route currently implements only `/remember` and `/recall`. `/correct` and
`/forget` return typed unsupported replies on native while the existing host route
continues to support them. The native recall reply is bounded to one matching
payload per request. Native restart/replay, another-profile denial in a running
Wayland guest, and the real MemoryDB commit ACK from the public window are not
claimed until the installed development VM is rebuilt and exercised. No durable
power-loss or crash barrier is promised by the ACK.
