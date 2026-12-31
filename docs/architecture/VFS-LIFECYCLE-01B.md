# VFS-LIFECYCLE-01B

## Pre-change audit

HEAD was 9f1e952b6 with no subsequent changes. The [01A report](VFS-LIFECYCLE-01A.md),
results and checksum inventory describe generation 2 at 8d52c6586.

| Condition and classification | Live behavior and owner | Missing guarantee and expected terminal state | Evidence required |
|---|---|---|---|
| Committed loss, native gap | Kernel retire_file_registration invalidates the epoch and drops CLOSE slots. withdraw_parent revokes the lease and retains the parent. Service rows die with the image | Demonstrate safe withdrawal, failed pending work, stale FD disposal and exclusion even after transport retirement. Recovery required | Installed committed lease, live handle, caller result, withdrawal, DMA census, denied access and offline inspection |
| Permanent refusal, defect and contract gap | Ring 3 dispatch_file retries once after consuming the token. drain_files breaks one batch. Kernel retains tail credit and compensation can redeliver | Stop service dispatch on exhaustion, withdraw exact epoch and quarantine committed storage | Two identical refusals, one release, no further execution, bounded kernel credit and observed withdrawal |
| Teardown denial, defect and native gap | FD slots and service rows are consumed in place. Tail publication uses reserved storage. MINIX last_close can grow a free list and allocate pending sectors infallibly | Release local pins even on denial. Preserve unresolved orphan and fence if persistent staging fails | Allocator denial during owner sweep, no new close storage, staged failure with no panic or false settlement, post-release census |
