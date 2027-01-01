# Copied VFS file channel

[Shutdown and restart](../architecture/SHUTDOWN-LIFECYCLE-01.md) share
SettleShutdown when retained storage requires it. Dispatch follows release
of service descriptions. A successful reply still requires a vacant device
inventory before either transition. A queue deadline does not release a
final-close obligation.

## First request after boot

[Installed boot qualification](../architecture/BOOT-STORAGE-01.md) documents
the first copied OPEN deadline. The scheduler tick at publication must
exclude isolated boot work. Run the lifecycle fixture before spawning
init. Retain the five-second queue budget and the separate ownership rules
for dispatched mutations and final CLOSE.

## Mount identity

[Mount lifecycle](../architecture/VFS-MOUNT-ID-01.md) keeps the packed
64-bit filesystem handle inside Ring 3. File operations continue to use
the registration, authenticated caller and service token. StorageCtl
inventory and withdrawal use a distinct u64 with the service bit, 31-bit
epoch and nonzero 32-bit local ID. Validate the entire word with
`local_mount_id` before selecting a backend. Never use a device ID,
preparation cookie, slot or inode alone as a mount reference.
The raw compatibility OPEN route still rejects unrepresentable handles.
No wire version changed.

## Related qualification

[VFS-AUTH-01](../architecture/VFS-AUTH-01.md) traces issuer, table owner,
service token and registration separately. Path operations carry captured
credentials. Descriptor-only operations use existing reference authority.
Correlate replies by registration, complete caller identity, operation and
request ID within one boot.

[Explicit synchronization](../architecture/STORAGE-ERROR-01A.md) covers
writable MINIX SYNC and DIR_SYNC. Each requires a fresh volume barrier
even after completed writes. A later refusal on a fenced mount cannot
establish failure of a newly submitted command.

[Storage errors and containment](../architecture/STORAGE-ERROR-01.md)
A failed read publishes no payload. A failed first write or barrier returns
errno 5 on the copied path. A positive prefix advances the cursor only by that
count. Native EIO is signed -9. A late CLOSE acknowledgement can follow an
owner sweep.

## Storage completion

[STORAGE-CONTRACT-01](../architecture/STORAGE-CONTRACT-01.md) follows
ordinary accepted writes and sync through the serialized lease call. A
request ID can cover several block commands. A validated reply precedes
live consumption, and a detached receipt owes no wake. The opt-in observer
changes no frame or capability and cannot identify cancellation cuts.

## Cancellation and completion

The [native observation matrix](../architecture/VFS-CANCEL-01A.md) defines
the evidence available for each boundary. A SYNC retirement and detached
receipt share caller PID, incarnation and request ID. The authenticated
registration and lease epoch provide boot context. Neither record identifies
an outstanding device command or the final required barrier. Keep the
service result, caller delivery and resource drain separate.

The [lifecycle contract](../architecture/VFS-CANCEL-01.md) distinguishes
queue expiry, service acceptance, storage completion, publication and
settlement. A failed publication can also be marked replied. Check the
failure state and exact receipt before assigning a service outcome.
Dispatched is a single-delivery control bit, not a device progress signal.
Ordinary read paths do not universally set it.

An accepted SYNC survives the queue deadline. Issuer retirement detaches
it and holds back file-owner retirement until completion or withdrawal.
An authenticated detached reply consumes the slot without resuming a
caller. Check the subsequent service drain and controller settlement
independently. A persistent SYNC requires its backend barrier. Caller
death cannot establish rollback, durability or permission to replay.

## Accounting boundaries

Count a shared descriptor table once at its owner. Count dormant worker
slots separately. A token can have several proxy references. One
publication may be both detached and outstanding. In the privileged
inventory, detached and unreplied CLOSE counts are projections of the
file slots. Never add them to the slot total. Release after issuer exit
can still owe a reply. Authenticate the exact operation, caller and epoch
before giving settlement credit. See the [ownership matrix and measured
checkpoints](../architecture/VFS-ACCOUNTING-01.md).

## Dispatch and release

The scheduler serializes descriptor handoff. The capability broker authenticates
the endpoint. The registration runtime owns publication storage, not filesystem
objects. NEXT and REPLY share one reserved scratch frame for the synchronous
dispatcher. Only the exact registered service may acquire it. File control
rechecks the endpoint, caller and epoch. A failed acquisition returns an error
without consuming the queued request. Do not extend this design to parallel
dispatch without reserving independent scratch storage and reviewing ordering.

Ordinary publication and transfer use 64 entries. The separate 64-entry tail
can only hold kernel-origin final releases. The active epoch's live description
rows and pending releases bound ordinary FD installation. A final release
exchanges one row for an obligation under scheduler serialization. The
request ID allocator preserves headroom for terminal work. OPEN compensation
uses its own slot. Credentials, namespaces and storage leases do not transfer
to the closer. Late close acknowledgements never resume a client.

Queued cancellation can prevent execution. Accepted mutations survive caller
retirement until reply or generation loss. A timeout alone cannot release DMA
or prove rollback. Registration withdrawal does not recover media. See the
[ownership matrix and qualification gaps](../architecture/VFS-LIFECYCLE-01.md).

## Final-close delivery

[Lifecycle 01A](../architecture/VFS-LIFECYCLE-01A.md) records the ownership
matrix and admission limits. NEXT writes CLOSE directly into the reserved
scratch frame. Failed copyout reopens delivery only for the exact canonical
request. Once executed, the service may resubmit the same encoded CLOSE
receipt once on refusal. This retry neither looks up the token again nor
performs another backend close. Only the exact outstanding request accepts
a terminal result. Compensating releases still require success or bad handle.

After a second refusal the copied dispatcher exits with code 1 before
pulling further work. The kernel retains the charge until exact withdrawal.
Queue expiry, FD reuse and caller death cannot certify release. A failed
continuation remains consumable by the exact issuer after withdrawal.
Related callers cannot adopt a retired failure. Stale registration identity
cannot authorize new work. No completion or retry goes to a replacement.

An asynchronous syscall result cannot attest to an orphan write or barrier.
After committed VirtIO owner loss the lease authority denies both new binds
and grants to existing sessions for this boot, even after transport drain.
See [Lifecycle 01B](../architecture/VFS-LIFECYCLE-01B.md) for recovery,
allocation denial and qualification limits.
