# Virtual Memory, Paging and Protection

- **Document ID:** `WOK-MEM-002`
- **Domain:** Memory Management and Virtual Memory
- **Subdomain:** address spaces and faults
- **Short description:** Describes virtual addresses, page tables and memory protection.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Address translation, page permissions, page faults, shared mappings, copy-on-write and address-space isolation.

## Main content

Virtual memory gives a process an address space that is translated to physical memory through page tables or an equivalent mechanism. Mapping permissions commonly distinguish readable, writable and executable pages. A page fault can represent an invalid access, a demand allocation, a copy-on-write split or a page that must be brought back from storage.

Isolation depends on both translation and policy. A process should not be able to construct a mapping to another process’s private frames merely by naming an address. Shared memory is intentional sharing with an agreed owner, size, mutability and lifetime. Executable mappings and writable mappings deserve explicit rules because they affect code integrity.

## Definitions and terminology

**Virtual address:** address used by a process. **Page table:** translation and permission structure. **Page fault:** exception raised when a mapping cannot satisfy an access. **Copy-on-write:** sharing until a write requires a private copy. **Guard page:** intentionally inaccessible page used to catch overflow or invalid access.

## Practical examples

Two processes can use virtual address `0x400000` while mapping different physical frames. A read-only shared page can be mapped into both; a write should fault or create a private copy according to policy.

## Related concepts

Protection; processes; loaders; shared memory; ASLR; executable formats.

## Source references

- Intel SDM, paging chapters: https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html
- Linux virtual memory documentation: https://docs.kernel.org/mm/
- System V shared memory specification: https://pubs.opengroup.org/onlinepubs/9699919799/

## Limitations and uncertainty

Page sizes, permission bits and fault handling vary. A mapping visible in a page-table dump does not prove that the application can use it successfully or that reclaim is safe.
