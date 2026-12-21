# SUNLIGHT-VFS-PATH-01 — Extended filename and pathname architecture

Native VFS now has an additive directory ABI, and the ordinary retained tmpfs route accepts components through 255 UTF-8 bytes. A KVM2 release probe created, listed, reopened, verified, renamed and unlinked these names. The same guest accepted a 4,095-byte pathname and rejected 4,096 bytes of text before mutation. Broader backend and desktop readiness remain gated. See the [filename contract](sunlight-filename-contract.md), [results ledger](sunlight-vfs-path-01-results.json) and [raw evidence](../../target/vfs-path-01/).

## Directory interface

Native syscall 197 takes a NUL-terminated path, destination, capacity in bytes and ordinal offset. The kernel uses file transport operation 36 (`READ_DIRECTORY_V1`) and preserves the authenticated retained receipt, caller identity, scope and resumed path revalidation. The ring-3 owner resolves the path with the existing search/read checks and downloads boundary. It iterates backend names and writes directly into a single reply vector capped at 4,096 bytes. There is no directory-sized allocation. Legacy operations 60 and 148, IPC operation 24, 80-byte wire records and `struct dirent` retain their existing layouts.

| Offset | V1 field |
| --- | --- |
| 0 | Size, unsigned 64-bit little endian |
| 8 | Full aligned row length, unsigned 16-bit little endian |
| 10 | Kind (1 file, 2 directory) |
| 11 | Name byte length (1–255) |
| 12 | Four reserved zero bytes |
| 16 | Exact UTF-8 name, no terminator; zero padding to eight-byte row alignment |

Advance by the number of decoded records; the syscall returns bytes, the service reply carries the record count. An empty success is EOF. A short nonempty page is progress. A positive buffer that cannot fit the first row returns `BufferTooSmall` (service ERANGE), with no records or advance. If only the next record will not fit after progress, the page succeeds and the next request starts at that record. Backend or encoding errors discard the current page; prior successful pages remain visible. The service validates encoding before serialization; the wire decoder checks shape and count before kernel copy-out. Each call observes the current directory under the VFS lock. Ordinal paging has no snapshot guarantee across concurrent insertions, deletions or renames. FAT pathname enumeration retains its backend-provided dot rows; callers skip them where appropriate.

## Path transport audit

| Operation | Ordinary retained native route | Remaining limits |
| --- | --- | --- |
| Open / create | Syscall 40 reads through the NUL within 4,096 bytes using a fallible growable kernel buffer. Existing authenticated OPEN carries up to 4,095 length-counted bytes. Rust `open_v1` and native C open use the same route. | Backend kinds, mount policies and executable/private open routes have independent limits. |
| Stat | Native ingress shares the new read bound. Copied stat context already held 4,095 bytes. Rust `stat_v1` avoids legacy marshalling. | FAT retains its local 128-byte locator cap. |
| Enumeration and traversal | V1 uses the new bound. The retained resolver walks each component and reuses existing search permission and anchor checks. | Legacy listing, chdir/chroot, CWD SDK, realpath inputs, shell argument marshalling and exec retain their own limits. An absolute V1 path does not require a matching longer CWD interface. |
| mkdir / unlink | Routed service mutations use the longer ingress and the existing authenticated mutation envelope. Rust V1 functions accept a borrowed C string. | Absolute Downloads/legacy fallback and older helpers retain their ingress and policy restrictions. |
| Rename | Same atomic mutation and authorization; source and target are validated as separate paths inside one frame. A request over budget fails before dispatch. | Source text + embedded delimiter + target text must fit 4,096 bytes total; arbitrary pairs of maximum-size paths need a separate authenticated request format. |

The variable interface adds no large temporary kernel stack array and no global IPC frame growth. Existing VFS-local canonicalization scratch remains in the service. The Rust V1 caller provides pathname and output storage; `ls` uses a 4,096-byte page and bounded pathname storage. The C V1 stream uses one heap allocation for the private path, page and returned entry. Native C callers opt in to `opendir_v1`, `readdir_v1` and `closedir_v1`. Legacy directory functions continue to report ENAMETOOLONG for a name outside their ABI.

## Backend and consumer decisions

| Gate | Decision |
| --- | --- |
| Extended native filenames | Qualified for V1 on ordinary tmpfs. The suite includes ASCII, Persian, mixed text, supplementary and combining characters, hidden names, spaces and punctuation. Backend-specific gates below still apply. |
| Extended native paths | Qualified for exercised single-path retained tmpfs operations. Full-size rename pairs, CWD, exec and all desktop pathname entry points remain open. |
| FAT | V1 enumerates ASCII LFNs including the shared-prefix pair. Exact open of those 65-byte names returned two separate markers. Longer paths remain subject to the existing 128-byte filesystem-local canonical path/retained handle limit, even when a row can represent the LFN. FAT LFN storage is 255 UTF-16 code units; native byte limits differ. The current FAT decoder falls back to addressable 8.3 names for unsupported Unicode and the writer remains ASCII-only. No FAT codec, alias or writable media admission policy changed. |
| RAMFS / resources | Hosted mounted RAMFS loaded a resource archive with a 255-byte name, listed it through retained VFS and reopened it to read across a resource block boundary. Native module-profile boot was not replayed. |
| Legacy applications | Legacy native C stream and raw ABI passed. A native KVM2 run of the Helios compatibility fixture read the exact pair to EOF through `getdents64`. Representative Linux applications were not replayed. Files, picker and find still use legacy readers. SunShell completion was not qualified. |
| SunFS | Design review only. The current engine admits 64-byte names and enforces its existing traversal limits. The length-counted disk codec is distinct from engine admission. No disk format change or runtime mount integration. |
| SUNLIGHT-UTILS-UX-01B | Hold. End-to-end Files navigation, picker selection, shell completion and display behavior with extended names still need qualification. |

## Evidence and limits

The production-configuration KVM2 guests used ordinary timer defaults and event-driven VFS/PTY paths. The first capture attempt booted but failed on a missing screenshot directory. The next finished through ACPI S5, with zero file descriptions and references before shutdown and immediately before S5. Files window detach/reap and picker visibility were observed; they are not selection or navigation evidence. The first successful guest exposed a stale embedded multicall ELF. The build now refreshes that ELF from source. The rebuilt release printed both FAT names in two listing calls and counted all 4,096 files in 30 calls. The C V1 probe reopened the two names, verified both markers and closed after error-free EOF. The rebuilt syscall probe received an explicit insufficient-buffer result at 24 bytes, then two consecutive 88-byte pages and EOF. The oversized rename pair failed while preserving the source and leaving the target absent.

The 512-entry legacy tmpfs cycle created, enumerated, looked up, deleted and checked the empty directory; the index and arena limits were preserved. Free PMM KiB was unchanged at the three probe checkpoints. That is coarse recovery evidence; it is not peak heap or stack high-water. No peak allocator, kernel stack, or user stack instrumentation was run. FAT 4,096-file enumeration included two dot rows; repeat scans emitted 4,098 rows through both ABIs. V1 used 30 calls including EOF versus 82 legacy calls (141 versus 51 rows per nonempty call on average). V1 took 0.50–0.65 seconds versus 1.44–2.35 seconds over three repetitions per ABI. With the guest's 10 ms periodic clock, first batch measurements were quantized and mostly zero. These are paired guest samples, not a portable performance claim.
