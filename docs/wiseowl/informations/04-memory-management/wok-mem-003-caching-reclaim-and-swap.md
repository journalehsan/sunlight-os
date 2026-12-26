# Caching, Reclaim and Swap

- **Document ID:** `WOK-MEM-003`
- **Domain:** Memory Management and Virtual Memory
- **Subdomain:** memory pressure
- **Short description:** Explains why caches and swap affect observed memory use.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Page cache, anonymous memory, reclaim eligibility, writeback, swap, compression and accounting.

## Main content

Caches use memory to avoid repeated work and can often be reclaimed. Anonymous memory contains process data and may require swap or compression before its physical frames can be reused. Reclaim must respect mappings, pins, dirty state, device ownership and synchronization. A page marked present is not necessarily permanently resident, and a low cache count is not proof that the system is healthy.

Swap extends the set of pages that can remain logically available; it does not create free physical memory without work. Reclaim and swap-in can increase latency and I/O. Measurements should state whether they describe logical allocations, resident frames, compressed pages, storage usage or host-side virtual machine behavior.

## Definitions and terminology

**Page cache:** memory holding file-backed data. **Anonymous memory:** memory not directly backed by a file. **Reclaim:** returning usable memory by evicting or moving contents. **Swap:** backing anonymous or other pages outside physical RAM. **Dirty page:** modified content that must be written or otherwise preserved.

## Practical examples

A clean file page can be discarded and read again. A dirty anonymous page needs a valid swap or equivalent backing policy before its frame is reused.

## Related concepts

Virtual memory; filesystems; I/O; performance; memory pressure; durability.

## Source references

- Linux swap documentation: https://docs.kernel.org/admin-guide/mm/swap.html
- Linux memory management documentation: https://docs.kernel.org/mm/
- SunlightOS storage/memory audit: [`filesystem-boundaries-and-roadmap.md`](../../../storage/filesystem-boundaries-and-roadmap.md).

## Limitations and uncertainty

Reclaim policy is highly implementation specific. A swap device or compressed pool may exist without proving that every page class is eligible for reclaim.
