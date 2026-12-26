# Storage I/O, Caches and Flushes

- **Document ID:** `WOK-FS-002`
- **Domain:** Filesystems and Storage
- **Subdomain:** blocks and durability boundaries
- **Short description:** Describes the path from a file operation to storage media.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Blocks, queues, buffering, writeback, ordering, flushes, barriers, errors and device lifetime.

## Main content

Storage I/O usually crosses several buffers and queues. A write accepted by an application may be in a process buffer, filesystem cache, block cache, device queue or durable media. A flush or synchronization operation establishes the guarantee defined by the stack; the word “saved” is incomplete without naming that boundary.

I/O requests need bounded ranges, stable buffers, ownership and completion handling. Timeouts must address devices that may still hold DMA ownership. A retry can duplicate a logical operation unless the protocol has an idempotency or transaction rule. Read-only and writable capability must be checked before a request reaches the device.

## Definitions and terminology

**Block:** fixed-size storage unit. **Writeback:** sending cached changes toward a device. **Flush:** request to complete a defined durability or ordering step. **Barrier:** ordering guarantee between operations. **Idempotent:** safe to repeat without changing the result beyond the first application.

## Practical examples

A filesystem may acknowledge a write after changing memory, then call flush before reporting a durable save. If flush fails, the caller must receive the failure and should not claim persistence.

## Related concepts

Filesystems; DMA; caching; transactions; crash consistency; device drivers.

## Source references

- SCSI SBC and block-storage standards are maintained through INCITS/T10: https://www.t10.org/
- Linux block layer documentation: https://docs.kernel.org/block/
- SunlightOS runtime storage contract: [`runtime-storage.md`](../../../storage/runtime-storage.md).

## Limitations and uncertainty

Durability depends on the filesystem, device, cache settings and failure mode. An orderly reboot test does not prove recovery after arbitrary power loss.
