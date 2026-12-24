# SUNLIGHT-FILES-OPS-01: Native file operations

Status: **PARTIAL**. The [results ledger](sunlight-files-ops-01-results.json)
distinguishes hosted tests, native observations, and open gates.

## Ownership

Before this change, Files and Vertex called `sunlight_libc::file_ops::transfer`
inside their graphical event handlers. Copy retained a bounded recursive
plan and performed blocking VFS calls before servicing more input. Errors
attempted path-based cleanup of the final destination. Moves already used
no-replace rename with no cross-filesystem copy and delete fallback.

Files and Vertex now use the same native controller, engine and progress
window. Each owning process supports one worker and three queued requests.
Separate Files processes and Vertex can each have a worker; a cut claim
serializes cut jobs in a session. The worker shares its app's credentials
and file descriptor table. No new service or privilege is needed. The SSH
runtime uses Tokio for readiness-driven sockets. Blocking VFS RPCs remain
blocking regardless of executor; a bounded native worker keeps them out of
the graphical loop. A condition variable waits for pause or conflict input.
Display retains responsibility for focus, geometry and composition.

## Data integrity

The kernel transports two guarded calls and authenticates the caller,
descriptor incarnation and rights. The ordinary VFS owner applies existing
namespace traversal and mutation checks, matches retained objects and the
destination parent in the live namespace, and performs one mutation under
the VFS lock. Protected and special state remains outside these calls.

1. A copy exclusively creates an operation-owned temporary file on the
   pinned destination tmpfs. The open description retains its object
   identity and is marked for cleanup.
2. The worker streams confirmed writes, checks source size/type/timestamps,
   and calls `FILE_FINISH`. This settles live tmpfs writes; it is not a
   persistence guarantee.
3. The VFS commits the exact staged object with no-replace rename. A racing
   destination becomes a conflict. Keep Both tries bounded numbered names
   with the same atomic no-replace check. Skip keeps the original entry.
   Replace is deliberately unavailable, including for directories.
4. Cancellation closes source descriptors and removes only a matching
   incomplete temporary object. Description retirement is the fallback
   on abnormal exit. No cleanup by prefix or path alone is authorized.

The same guarded no-replace operation moves an original object on tmpfs.
An admitted publication may complete before cancellation takes effect.
Published files and directory shells remain; a partial copied tree is
possible and no tree is implicitly removed. Move never deletes a source as
a fallback. FAT can be a source for copy. FAT destination publication,
overwrite, and cross-filesystem deletion remain **BLOCKED** on exact
identity and persistence semantics.

Preparation inventories the tree without retaining a plan, then walks it
again to copy. Work is capped at 64 selected roots, 8,192 nodes, and 32
levels. The streaming file buffer is 4 KiB. Canonical directory checks
reject copying into descendants; the VFS also checks live ancestry for
directory rename. Symlinks are not replicated. Mode handling follows
existing VFS policy. Source comparison is not a snapshot: changes below
timestamp resolution can evade it. Paths must fit the native API bounds;
regular-file canonicalization currently has the legacy input limit.

## Progress and controls

~~~mermaid
stateDiagram-v2
    [*] --> Queued
    Queued --> Preparing
    Preparing --> Running
    Preparing --> PauseRequested
    Running --> PauseRequested
    PauseRequested --> Paused: at a safe checkpoint
    Paused --> ResumeRequested
    ResumeRequested --> Preparing
    ResumeRequested --> Running
    Running --> WaitingForConflict
    WaitingForConflict --> Running: Skip or Keep Both
    Running --> Finalizing: publication admitted
    Finalizing --> Running: next item
    Preparing --> Cancelling
    Running --> Cancelling
    Paused --> Cancelling
    WaitingForConflict --> Cancelling
    Finalizing --> Cancelling: admitted mutation settles first
    Cancelling --> Cancelled
    Finalizing --> Completed
    Running --> CompletedWithErrors
    Preparing --> Failed
    Running --> Failed
~~~

An in-process mailbox contains the operation ID, state, revision, counts,
current path and terminal outcome. There is no per-chunk GUI IPC. Known
totals are set after preparation; final success alone shows 100%. Confirmed
write returns advance logical bytes, including short writes. Bytes written
to an ultimately discarded object count for throughput, not as a published
item. Metadata-only rename has item progress and no byte rate.

The graph keeps 300 samples, with at least 200 ms between samples. It uses
confirmed byte deltas over actual active elapsed time, a bounded adaptive
scale, and gaps for pause. No confirmed writes during active time means
zero throughput. Average speed uses total active time. ETA is based on
remaining known bytes and average speed after enough evidence; conflict
and paused time do not contribute. Compact mode retains history without
repainting the graph. Ordinary successful transfers shorter than 400 ms
avoid opening a window. Errors and conflicts bypass the delay. Details
preference is retained for the owning process, and the presentation uses
that process's theme.

## Clipboard and lifecycle

The clipboard daemon claims one cut item per authenticated session.
Completion must come from the same PID and process generation and carries
a mask in original selection order. Only successfully renamed entries are
removed. Skipped and pending entries remain, and newer clipboard content
is preserved. Uncertain cut history is discarded on the next claim when
the previous owner is dead, to prevent replay.

Files asks for confirmation before closing an active transfer. Confirmed
close clears the queue, wakes the worker, waits for accepted work and
reconciles cut. Closing only the progress window cannot abandon a job;
minimize hides it. Display publishes its existing application shutdown
state to client event polls. The controller can then stop admission and
retire work before VFS shutdown. Deadlines and unmount behavior are
unchanged. The known UI-01A VFS transport panic under injected read
slowdown remains in that milestone's evidence. The initiating application
refreshes on settlement; other open views may need ordinary Refresh.

## Reproduction and rollback

Build with `./tools/build.sh --release target/files-ops-01/qualified`. Run
`tools/test_sunlight_files_ops_01.py` with that ISO and a new output
directory for an isolated state disk and FAT fixture. See the results
ledger for supported arguments, screenshots, and measurement limits.
The normal embedded release build now refreshes `sunlight-clipd` along
with its protocol clients. An intermediate ISO used a stale copy of the
daemon and refused cut claims; the final ISO passed native cut and paste
with the same service identity and authorization.

To roll back the complete feature, boot the earlier UI-01A ISO with fresh
disposable fixtures. For source rollback, restore the caller integrations
and matching controller, engine, clipboard, Display, and VFS protocol
changes together, after all jobs settle. Never remove temporary objects by
matching their names.
