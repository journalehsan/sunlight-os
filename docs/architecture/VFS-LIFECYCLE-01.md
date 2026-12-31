# VFS-LIFECYCLE-01

Experimental MINIX v3. Installer defaults unchanged. Starting tree bab879799,
also the tip of the reviewed [03B record](MINIX-03B.md). Its generation 2 at
bea87de2f is historical throughout.

## Closure matrix established before implementation

| ID | Starting blocker | Required closure evidence |
|---|---|---|
| B1 | Last FD disappears before fallible CLOSE allocation and queue admission | Bound release storage independently of ordinary admission. Exercise saturation, allocation failure, simultaneous exits, delivery faults and generation retirement. |
| B2 | Aggregate heap and slot samples omit owners | Reconcile FD, description, backend, IPC, lease and controller lifetimes across all 15 checkpoints. Attribute current desktop deltas. |
| B3 | Dispatch alone cannot locate a cancellation | Rendezvous in service, at outstanding and completed device I/O, durability, reply and final release. Check cleanup and persistent bytes. |
| B4 | Hosted fault outcomes include 119 uncertain cases | Trace read, write, metadata, allocation, directory, flush, sync, close and unmount failures to native results and inspect media independently. |
| B5 | Session denials and stat tests cover only part of authorization | Exercise separate credentials, ownership, stale calls, replies, PID reuse and unavailable generations. Compare rejected-operation state. |

Each row starts BLOCKED for admission. Hosted regressions and previous native
measurements alone cannot close any row.
