# Physical Memory and Allocation

- **Document ID:** `WOK-MEM-001`
- **Domain:** Memory Management and Virtual Memory
- **Subdomain:** frames, heaps and ownership
- **Short description:** Explains how physical memory is tracked and allocated.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Physical frames, allocators, kernel heaps, user pages, ownership, fragmentation and exhaustion.

## Main content

Physical memory is divided into addressable units, commonly pages or frames. An allocator tracks which units are free, reserved or owned by a subsystem. A kernel heap allocates smaller objects from a managed region, while page allocators supply mappings and large buffers. Allocation policy must account for metadata, alignment, fragmentation and failure paths.

Ownership matters when memory is shared with a device, another process or a service. The owner must define who may read or write, how long the memory remains valid and how release is acknowledged. A successful allocation does not imply that a later mapping, DMA transfer or user copy will succeed.

## Definitions and terminology

**Physical frame:** a unit of machine memory. **Page:** a virtual or physical memory unit, often the same size in a mapping context. **Heap:** an allocator for variable-sized objects. **Fragmentation:** unusable free space caused by allocation shape. **Pin:** a lifetime guarantee that prevents reclamation or movement.

## Practical examples

A DMA buffer can be allocated, mapped for the device, used until completion and then unmapped. Releasing it immediately after submitting the request creates a use-after-free at the device boundary.

## Related concepts

Virtual memory; DMA; paging; reclaim; swap; memory safety.

## Source references

- Intel SDM: https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html
- AMD64 Architecture Programmer’s Manual: https://www.amd.com/en/support/tech-docs/amd64-architecture-programmers-manual-volumes-1-5
- Linux memory management documentation: https://docs.kernel.org/mm/

## Limitations and uncertainty

Allocator names and page sizes differ by platform. Source counters or mapped leaves do not automatically prove available memory or reclaimable memory.
