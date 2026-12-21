# SUNLIGHT-UTILS-UX-01A.1 — Native filenames and tmpfs scale

The legacy native directory API now rejects names it cannot represent. Tmpfs no longer reallocates its whole directory index whenever a file is added. In the ordinary KVM2 release, empty-file cycles qualified through 512 files. The 1,024- and 4,096-file requests still hit the service heap limit. The full native long-name ABI and UX-01B remain gated.

See the [filename audit and proposed ABI](sunlight-filename-contract.md), [machine-readable results](sunlight-utils-ux-01a1-results.json), [local evidence](../../target/utils-ux-01a1/README.md), and [previous milestone](sunlight-utils-ux-01a.md).

## Filename boundary and correction

On the FAT path, `Fat32::read_dir_raw` yields the original ASCII LFN. The first clip was the conversion in [VFS](../../sunlight-fs/src/vfs.rs) to `VfsDirEntry`, before the service serialized the 80-byte row. Two distinct 65-byte FAT files with the same 64-byte prefix were enough to demonstrate the ambiguity. The service also contained a redundant clipping expression. The corrected constructor checks length, encoding and NUL before copying, and FAT and tmpfs readers propagate the failure. The service publishes no partial page on error, and stops after filling the requested page so it does not validate a row belonging to a subsequent page. Earlier successful pages still stand.

The wire row, C structure, pathname syscalls and page bounds are unchanged. The service reports `ENAMETOOLONG`; old and new Rust clients already recognize its native raw `ERANGE` mapping. Native C directory functions report `ENAMETOOLONG` rather than EOF. There are no larger production buffers. The legacy API still cannot enumerate past an unrepresentable row. This is an independently safe correction while a versioned listing and pathname ABI are designed.

| Fixture | Native release observation |
| --- | --- |
| Tmpfs nested path, 1, 31, 32, 63 and 64 bytes | Create with marker, exactly one matching enumeration row, reopen/read, stat, rename with absence check for the source, marker copy and delete pass. Variants use ASCII, Persian, mixed text, supplementary Unicode and hidden names with spaces, punctuation and long extensions. Single-byte cases necessarily use ASCII and other lengths use ASCII filler where needed. |
| Tmpfs, 65, 127 and 128 bytes | Create rejected; subsequent operations were not attempted. |
| Tmpfs nested pathname, 254, 255 and 256 byte leaves | Path or component rejected. These nested paths do not isolate a 255-byte component from the 256-byte C string ceiling. |
| FAT, 1, 31, 32, 63 and 64 byte ASCII leaves | On preseeded disposable FAT, exact row, relative open/read and stat pass. |
| FAT, 65 bytes | Legacy listing fails without emitting a clipped alias. Exact open/read and stat pass; the shared-prefix pair returns different markers and the shortened prefix returns missing. The existing `cp` applet copies the exact 65-byte source and the exported byte matches. |
| FAT, 127, 128, 254 and 255 byte ASCII leaves | Previously representable on the raw FAT walk; legacy list now rejects. Relative native open and stat also fail in these nested locations; the adapter uses a 128-byte filesystem-local retained path buffer. The 256-byte FAT ASCII leaf was not seeded because it exceeds the backend limit. |
| External FAT Persian, mixed and supplementary fixture | Legacy listing returns the FAT short aliases. The host media tool does not round-trip the supplementary input as intended; this sample does not qualify surrogate-pair handling. FAT Unicode create/rename/delete are not qualified. Native writable mutation on that media was not requested by the fixture. |

The max-width test checks UTF-8 byte length, separately from character count. A 255-byte UTF-8 native name and a 255-code-unit FAT name are different targets. The [contract](sunlight-filename-contract.md) describes both and why widening only `ls` or the IPC name field cannot qualify either.

## Tmpfs ownership, capacity and measurements

The exact old release and mixed fixture reproduced `ENOMEM` at 203 top-level entries. The original binder/producer and files were replayed on a private media copy. A separate instrumented image with the original index reproduced the same failure class at 218 top-level entries: the VFS process requested 34,272 bytes for growth of the contiguous metadata vector (34,328 bytes with allocator bookkeeping). The arena had 84,856 free bytes in aggregate, but the largest block was 34,104. The Rust allocator needs the new allocation while the old vector is still live. File creation made by the freestanding probe does not allocate its own heap or write payloads. It closes every successful open before creating the next file. The different stop indices are expected from allocation history and guest scheduling; only the old-image exact replay reproduces the historical index.

The [chunked index](../../sunlight-fs/src/tmpfs.rs) reserves 16 metadata records at a time, leaving existing records in their allocations during growth. It returns an empty tail chunk to the service allocator, preserves enumeration and index order on removal, and keeps the same inode, open handle and mount quota semantics. The outer vector retains a small directory of chunk descriptors; those are reused. At fill there can be fewer than 16 unused records. There is no change to the allocator, VFS heap size, tmpfs quota, scheduler or authorization.

| Requested | Created on final release | Census | Lookup / delete regression |
| ---: | ---: | --- | --- |
| 0, 1, 16, 32, 64, 128 | All | Two match checks per cycle and empty EOF after cleanup | Pass |
| 256 | 256, twice | Two complete manifests plus EOF per cycle | Pass |
| 512 | 512 | Two complete manifests; 12 calls including EOF per traversal | Pass |
| 1,024 | 707 | Create and both full-size census calls reach `ENOMEM` | All created names stat and delete; empty EOF after cleanup |
| 4,096 | 707 | Same bounded failure | All created names stat and delete; empty EOF after cleanup |

The 512-file instrumented sample used 66,560 more requested bytes at the same reply phase than after deletion: **130 requested bytes per file** (112-byte inode/index record and an 18-byte path in this fixture). Backing, including alignment and allocation headers, grew by 100,096 bytes at those boundaries. The instrumented process observed a 227,008-byte lifetime heap peak through 512, and 260,848 bytes across the entire run against its unchanged 262,144-byte arena. At 707 created files, the next chunk request was 1,792 bytes with only 1,416 free, and a 4,080-byte listing reserve also failed. This remaining exhaustion is distinct from the original large contiguous request failing with abundant aggregate free memory. No request exceeds the existing configured quotas; the fixed service metadata heap is narrower than the configured inode ceiling. The 707 count is an observation for this residency and workload, not a published limit.

The final release PMM samples were flat at 618,832 KiB of system-wide used memory before creation, at population and after cleanup. The instrumented series was also flat within its own run. Empty files do not reserve payload pages or page-index segments. The short-name functional probe separately writes and verifies one-byte files before deleting them; it is not the empty-file memory benchmark. Service heap backing at the same post-enumeration boundary stabilized at 126,912 bytes, with 34 live allocations and 95,792 bytes in its largest free block after both failed large populations and after the repeat 256 cycle. The first empty baseline was 125,472 bytes with 34 live allocations; the retained 1,440-byte difference matches growth of the outer chunk descriptor vector. No per-file heap survived those deletions. The instrumentation is retained in evidence only, separate from the final binaries.

Final-release timings are end-to-end syscall batches. At 512, creation took 180 ms, listing completed within one 10 ms clock tick, lookup took 4.80 s and reverse-order deletion took 210 ms. The instrumented 512 traversal took 110 ms with per-page serial logging and ran with a different selected clock source. The two timings are not a paired performance comparison. Lookup measures stat of every pathname; interval includes transport and scheduling, not only index search. No isolated kernel stack high-water or live descriptor counter was measured. The final S5 samples show zero file descriptions and references. The probe output verifies successful closes, cleanup and rereads; those checks do not count every namespace receipt over time.

## Consumer and regression boundary

| Consumer | Evidence |
| --- | --- |
| Native `ls` via SunShell | 64-byte filename and both FAT dot rows exported exactly with status 0; long pair reports error with status 1. Prior 4,096 FAT case rerun through `ls \| wc -l` (4,096, status 0); this is a count, so the prior exact FAT manifest remains separate. |
| Native libc directory functions | C ABI client saw 3 rows including the 64-byte name, errno 0 and successful close. Long pair returned only the two prior dot records, then errno 36 and successful close. |
| Files | Physical Run input opened the supported folder and the overlong-pair folder. Frames show the supported file and “Cannot read folder” for the pair. Both windows detached and the processes reaped. The UI test did not copy a long name or validate the full large directory. |
| Picker/dialogd | Document Viewer opened the picker; a frame and Escape input were captured. Selection of a boundary name was not verified. |
| SunShell completion | Script invocation, pipelines and Terminal foreground were exercised. Pathname completion was not verified. |
| Recursive consumers | Standalone `find` gives the exact supported child and fails on the pair without publishing an alias. That is a focused check, not qualification of all recursive utilities or the single-page paths documented in UX-01A. |
| Helios | On the same release, a stamped Linux client receives both distinct 65-byte FAT names exactly once, reaches EOF and closes successfully. The first probe incorrectly expected native-style FAT dot records; descriptor enumeration intentionally filters them. |

The ordinary embedded release booted the desktop, opened Terminal, ran the probes and reached ACPI S5 after VFS settlement. The FAT guest also closed the first Terminal window, observed detach and reap, then opened a second Terminal for shutdown. No scheduler or timer knobs were changed: `clockevent=auto` selected TSC/one-shot on the FAT guest and the normal periodic fallback on the final scale guest. Host checks: 149 filesystem, 12 file-transport, 7 serialized libc dirent and 3 listing tests passed. Retained earlier failures include a missing harness screenshot directory, a wrong host bin target, parallel libc test errno interference, a native C SDK lock mismatch resolved by an isolated offline build, and the incorrect Helios dot expectation.

| Decision | Result |
| --- | --- |
| Native filename correctness | Accept legacy fail-closed behavior. Hold full 255-byte names and 4,096-byte C paths for an opt-in ABI and backend work. |
| Tmpfs scalability | Accept the bounded fragmentation correction and this 512-file qualification. Keep the higher limits unqualified; no heap or quota increase. |
| VFS consumer compatibility | Partial. Keep the successful cases and explicit errors; finish picker selection, completion and full recursive qualification with the new transport. |
| SUNLIGHT-UTILS-UX-01B | Hold visual modernization. |
| Future SunFS pathname compatibility | Design only. Review the existing 64-byte engine limit and codec/recovery compatibility before advertising larger values. |
