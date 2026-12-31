# Copied VFS file channel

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

Repeated refusal can retain a dispatched release until exact registration
retirement. Queue expiry, FD reuse and caller death cannot certify release.
An asynchronous syscall result cannot attest to an orphan write or barrier.
Withdrawal invalidates the epoch. A drained transport alone cannot authorize
a new writer after loss of a committed owner.
