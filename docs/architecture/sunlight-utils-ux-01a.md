# SUNLIGHT-UTILS-UX-01A — Directory enumeration

**The 49-name defect was in the multicall `ls` consumer. The pagination correction passes native FAT through 4,096 fixture entries. Visual modernization remains on hold:** the native pathname record still clips FAT names over 64 bytes, native tmpfs did not qualify past 128 entries, and resource and consumer coverage remains incomplete.

See the [result ledger](sunlight-utils-ux-01a-results.json), [local evidence index](../../target/utils-ux-01a/README.md), and [UX-00 baseline](sunlight-utils-ux-00.md).

## Exact historical replay

The replay used the original release ISO and a private copy of the historical FAT image. Only the replay script and census helper were added to the copy. The original host fixture, media master, redirected output and report hashes were checked after the run.

| Boundary | Entries | Evidence |
| --- | ---: | --- |
| Files created in the UX-00 host fixture | 1,024 | The retained `f0001`–`f1024` files exist. |
| Actual files on the FAT image | 1,024 | Independent `mdir -b` listing matches the fixture by name. |
| Raw FAT backend | 1,026 | Read-only host traversal of the historical image includes `.` and `..`. The short names appear uppercase. |
| Mounted VFS | 1,026 | Separate host traversal of the same image through `Vfs` matched the raw list in order. |
| Native userspace census | 1,026 | Independent syscall 148 probe matched the raw FAT list in order and received EOF. |
| Historical `ls` read and filter | 51 received; 49 shown | Serial applet receipts for both file and pipe runs. The first page includes the two dot rows. |
| Historical stdout and harness | 49 | Redirected file bytes equal the original UX-00 capture exactly, through exporter EOF. The pipe counter separately returned 49. Status was 0; stderr was empty. |

The first loss is the choice to stop after one successful page. The transport cap explains the page size; the reply is a proper page. The omitted files were never offered to the Terminal, PTY reader or export harness. The earlier UX-00 serial export failure remains separate.

## Architecture and correction

- Both syscalls use the authenticated service route in the production build. [Native libc](../../sunlight-libc/src/lib.rs) marshals a 256-byte path buffer and an 80-byte `DirEntry`. Each record has 64 name bytes, one byte for name length, one byte for type, six padding bytes and an eight-byte size. `ReadDir` (60) starts at zero. `ReadDirFrom` (148) carries an entry index in the fourth argument.
- [Kernel dispatch](../../kernel/src/arch/x86_64/syscall.rs) validates writable user memory, caps at 64 records, then limits the service request to `4096 / 80 = 51` records. The [file-channel IPC](../../ipc/src/vfs_rpc/file_transport.rs) carries the path, offset and count in the request and errno, row count and payload in the reply. The live [VFS server](../../services/vfs_server/src/directory.rs) checks the retained namespace lease and caller identity, then asks [VFS](../../sunlight-fs/src/vfs/anchored.rs) to resolve the directory and check access under the same lock. It reserves at most 4,080 bytes for the reply rows. No reply is published from a failed backend walk; earlier completed pages remain valid.
- The path read restarts the walk and ignores the first `offset` records. It owns no cursor or directory descriptor. FAT walks directory slots in backend order; the memory root walks static plus live entries in its existing order. One zero-count reply means EOF. A short successful page may still have more entries. Repeated path reads can rescan the prefix and are not an atomic snapshot under mutation. Hundreds of pages would magnify the scan cost even though the working buffers stay bounded.
- The [fixed applet](../../sunlight-utils/src/ls.rs) advances by records received, including hidden entries, and streams each formatted row. It uses a 5,120-byte stack page, a 98-byte stack row and a 20-byte decimal scratch buffer. The listing loop allocates no heap and opens no descriptor. It retains the existing option parser, backend order, hidden-file filtering, slash behavior and synthetic long-format text. Native read errors keep the existing stdout diagnostic and exit 1, including errors after prior rows reached stdout. The writer retries short writes and `Again`, rejects zero progress, and keeps the legacy successful producer status when a downstream reader closes the pipe. Other failed writes return 1.
- Native pathname entries still carry at most 64 bytes. Tmpfs validates that byte limit on components. FAT's raw decoder can expose ASCII long names up to 255 bytes and falls back to the short spelling for unsupported LFN encoding. The VFS pathname record slices FAT names at 64 bytes; the edge run demonstrates two distinct 65-byte names becoming the same stdout name. This predates pagination and cannot be recovered by changing `ls` offsets. The existing Helios descriptor interface uses a different variable-length wire record and a per-description entry offset; it has no size field for native `ls -l`. Native C `opendir/readdir` instead uses the pathname API one record at a time, with a 65-byte NUL-terminated name field and local EOF state.
- SunShell dispatches native `ls` to the applet. Script pipes and redirected descriptors carry stdout without needing the Terminal display. Interactive output passes through the TTY foreground ring, SunShell's readiness-based relay, the PTY, and the Terminal grid and scrollback. A screenshot is evidence of display, not a census of PTY bytes.

## Qualification

| Backend or path | Observed coverage |
| --- | --- |
| FAT, native release KVM2 | Exact manifests, backend order, stderr and status at 0, 1, 16, 32, 48, 49, 50, 64, 128, 256, 512, 1,024 and 4,096 fixture entries, plus backend dot records. Empty files, subdirectories with nested children, spaces, punctuation and 64-byte ASCII names. The distinct 65-byte pair exposes the separate pathname ABI limitation. |
| Tmpfs, native release KVM2 | Exact manifests and stdout through 128, including UTF-8, hidden files and mixed lengths. The 256 attempt made 203 top-level children before native `ENOMEM`; the script stopped before stdout export. Larger cases did not execute in that guest. Fixture teardown removed the files it could; directory removal was refused by the probe's unlink path. The guest and its evidence were retained. |
| RAMFS and tmpfs, hosted | Exact backend order for the full requested population sequence plus 8,192. RAMFS is an alias of the same implementation; static seeded enumeration and the mounted VFS call were exercised separately from native dynamic tmpfs creation. |
| Seeded native `/bin` | 131 rows through VFS, matched against `ls -a`. This normal release uses embedded resources. External boot-resource transport was not exercised. |
| SunFS | No ordinary native listing route was used. No SunFS milestone or storage policy was changed. |

The historical FAT fixture now gives all 1,024 names in redirected stdout, the byte-preserving `tee` pipeline, and the `wc -l` pipeline. The early-close `head -n 1` pipeline returned the first name and status 0. The native `-alF` FAT check and missing-path contract passed. The tmpfs large run stopped before its `-alF` case; the focused host test exercised hidden and classified long output, maximal size formatting, a later page error and a failed output sink. Three focused applet tests passed. A wider utility test attempt saw failures and hangs in other applets and did not qualify.

## Consumer boundaries

| Consumer | Relationship and evidence |
| --- | --- |
| SunShell | Same native applet through script pipeline/redirect and Terminal foreground paths; tested in guests. |
| Sunlight Files | Main listing already pages using [`file_ops::read_directory`](../../sunlight-libc/src/file_ops.rs), with an explicit 4,096-record limit. Some auxiliary counts and mount lists use single reads. No UI test was run here. |
| Picker and dialogd | Separate paged collection capped at 96. No GUI picker qualification. |
| Tree and recursive tools | No installed `tree` in UX-00. Standalone `find` and multicall recursive `rm` still have single-page consumers; `cp` in this applet is a separate file copy, and Files' recursive copy plans through the paged helper. No recursive mutation probe was run. |
| Discovery | Sessiond's app census and some Vortex paths have their own fixed reads. The native `/bin` test only qualifies `ls`, not application discovery. |
| Helios | Linux `getdents64` remains on the separate descriptor service path; native pathname pagination does not change it. No Helios consumer was rerun. |

## Performance and settlement

The release evidence used two KVM vCPUs, ordinary scheduler policy and the default event-driven foreground relay. The applet was rebuilt explicitly before embedding because the first kernel build reused a valid but stale ELF. The initial attempt remains under `release-matrix`.

- The 4,096-file FAT case receives 4,098 records in 82 directory operations including EOF. The historical case uses 22 operations for 1,026 records. The service route performs one logical READ_DIRECTORY request per successful call; physical mailbox sends/retries and stdout IPC were not counted. First-page timings were 0–10 ms on a 10 ms guest clock, so a zero sample means the call did not cross a clock tick.
- Three repeat scans without per-name logging took 1.25–1.80 s, approximately 2,277–3,278 records/s. Three redirected command brackets took 2.54–2.99 s. For the historical 1,024-name directory, the single redirected bracket was 570 ms and the Terminal foreground bracket was 220 ms. These were not paired isolated render samples: command brackets include launch, shell work and I/O; caching, redirected file writes and run position differ. The ending screenshot confirms a visible Terminal result, but no direct PTY byte capture or scanout-latency measurement was collected.
- FAT and the edge guest reached ordinary S5 with `descriptions=0 refs=0` and VFS settlement before the ACPI write. The kernel logged reaping the repeated `ls` processes. Peak service allocations, live descriptor polling and quantitative memory recovery were not measured. A static buffer calculation and zero directory descriptors in the applet do not substitute for those observations.

The 49-name correction is ready for review. Keep visual modernization gated until supported name identity and the remaining native backend, consumer and resource checks are resolved.
