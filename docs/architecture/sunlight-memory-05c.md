# SUNLIGHT-MEMORY-05C — resource read performance

December 20, 2026. **Keep the resource module opt-in.** Three matched
comparisons show regressions in some random large reads and concurrent
reader workloads. Seed contents and reader settlement passed the tested
paths; the 180.62 MiB resident saving remains intact. Eager native main
stacks remain the independent default.
See the [results ledger](sunlight-memory-05c-results.json) and
[raw guest evidence](../../target/memory-05c/).

## Evidence carried forward

[05](sunlight-memory-05.md) independently identified three physical
copies of the embedded seed. [05A](sunlight-memory-05a.md) corrected
pinned accounting and moved immutable block verification to archive
admission. [05B](sunlight-memory-05b.md) qualified original-VFS
ownership, supported mutation (including aliases and truncation), the
exercised operations in 12 applications, and practical repeated 4 KiB
parity. The module saved **180.62 MiB** of resident backing. The
PDF-enabled demand-stack and module desktop settled at **337.17 MiB**.
The 512 MiB guest exercised six native applications, captured audio
playback, returned to its established memory baseline, and reached S5.
The 05B ledger keeps unsuccessful attempts and distinguishes the
historical live-destination replacement failure from the supported
mutation result. Supervised VFS replacement remains independently
unsupported by both profiles.

| Evidence | Finding and limit |
| --- | --- |
| 05 eager matched stream | Wallpaper/MP3/Git stream throughput with the old per-block checksum module was 11.10/11.45/8.12 MiB/s vs. 15.19/13.82/12.07 embedded. This is a historical regression in that module and workload. Demand-stack and other image comparisons are separate. |
| 05A replay and two-reader test | At 4 KiB sequential, embedded / old module / corrected module had medians of 315/402/340 µs and P99s of 768/1,242/939 µs, from 128 calls per cell. Wallpaper stream direction varied across cohorts; the PDF-enabled cohort did extra work. One overlapping two-process receipt per profile establishes progress and closure, not a throughput or tail tolerance. |
| 05B frozen release reads | Two pairs at 1,024 calls per 4 KiB pattern support practical repeated-read parity. The nominal 64 KiB call had a worse archive P99 in both repetitions, but each call delivered only 4 KiB, with 256 calls per arm. Random and reopen tails changed ordering. Full wallpaper, MP3 and Git streams did not reproduce that direction in the first matched pair. |
| 05B host provider and native trace | Aligned wallpaper provider work rose from about 0.17–0.19 to 0.99–1.06 µs; a typical unaligned provider read was about 1.84–1.94 µs with the archive. This isolates the existing archive index, access and decoding cost. In admitted 4 KiB native traces, queue residence dominated the median and the largest ready-to-consume interval came after reply. The trace affinity and earlier fallback boots do not isolate instrumentation cost. |
| Coverage needed in 05C | Full 8–256 KiB application reads, first-read and full-resource cases, matched repeat distributions, 1/2/4/8 readers with identical and distinct resources, mixed sizes and access patterns, unchanged-image memory and focused desktop workloads. |

## Matched configuration and acceptance rule

05C A is the frozen ordinary embedded release from 05B. 05C B is the
existing optimized archive, named C in 05B. The old per-block checksum
module is historical only. The inputs manifest verifies the ELF and ISO
hashes, original archive, disposable BOOT and MEDIA masters and native
probe. Both arms use PC BIOS KVM2, 2 GiB, VirtIO GPU 2D at 1280×800, the
ordinary damage-only compositor and event-driven VFS, and eager main
stacks. The harness uses the same host CPU mask and admits TSC plus LAPIC
one-shot only. Early periodic clock rejection, harness failures and
successful guests have separate receipts. No current concurrent source
edits were folded into the frozen benchmark artifacts.

The predecessors did not set numerical parity thresholds. The
[predeclared tolerances](../../target/memory-05c/criteria.json) admit
+10% in small and large medians, +15% at P95, +20% at P99, −10% in
throughput (sequential and aggregate), −15% for minimum reader throughput,
and +15% in acquisition latency. The Jain fairness index may fall by at
most 0.05. Idle capacity limits are +0.25 percentage points for VFS and
+1.0 for the whole guest; physical savings must be within 1 MiB of the
prior result with zero conservation error. Compare per-guest ratios and
require independent repetition for a persistent direction. A short,
unmatched or interrupted sample cannot close a gate.

The native probe takes fenced TSC timestamps and emits rows after each
batch. Host-extracted reference bytes were checked against linked seed
hashes; the guest preloads the reference from FAT, times the tested
VFS path, and compares each byte outside the timing interval. Per-read
latency excludes seek and validation; batch throughput includes them.
Each descriptor checks the final short read and EOF twice before close.
The raw-call control issues a syscall with the named request size.
The application-read cases loop over the actual delivered lengths.
Sequential descriptor reuse, aligned and ordinary unaligned random
offsets, repeated offsets, and first reads after 1.5 seconds idle are
separate rows. First-read and full-file repetitions are descriptive:
they cannot establish stable percentiles.

## Read path and stage boundaries

The native service FD path clips the syscall to
[IO_BYTES](../../ipc/src/vfs_rpc/file_transport.rs), 4,096 bytes.
Each native syscall publishes one READ and consumes one reply. A
successful 64 KiB application read therefore uses 16 READ/reply pairs,
128 KiB uses 32, and 256 KiB uses 64. The last chunk of a file may be
short. There is no hidden 256 KiB server READ or protocol negotiation.
Unaligned 4 KiB service chunks can touch two archive blocks; this is
separate from the number of IPC exchanges. A retained VFS description
owns access, the file and its cursor. Reads check the existing tmpfs
handle and overlay, select the immutable seed, and advance the cursor.
The archive uses a retained descriptor slice, computes block offsets
locally and does no per-read path scan or per-block checksum pass.

Source-visible payload stages per full transfer are provider fill,
VFS reply encoding, reply import to kernel, publication storage,
FileCompletion payload materialization, and copy to the client.
These are six movements of the payload, including the provider's
fill or decoding. The copied request and reply frames are each 4,272
bytes; moving them also touches headers and padding. This is a
source-level count of copy sites, not compiler-emitted instructions.
An embedded fill copies a slice; a raw module block copies directly,
a full compressed block decodes into output, a partial compressed block
decodes into bounded 4 KiB scratch and copies the selected bytes out.
There is no provider heap allocation or persistent read buffer. The
shared transport materializes a temporary payload vector and has
bounded request/continuation storage. A 4 KiB aligned chunk needs
one archive descriptor lookup; an unaligned chunk normally needs two.
The exact archive decoder copy traffic depends on its literals and
matches; the bounds above do not count them as fixed transfers.

The bounded trace can join publication, enqueue, service pull, accepted
reply, ready, consume and kernel return by request ID and client
order. Queue residence includes waiting for service dispatch and shared
work. Pull-to-reply includes VFS resolution, archive access and encoding.
Ready-to-consume includes resumption and continuation, after the archive
read. Those aggregates do not isolate individual filesystem and
decompressor stages. Compare old provider-only receipts separately;
time elapsed inside a shared stage does not establish causality.

## Performance results

The operator ran embedded/module, module/embedded, then embedded/module
on independent guests. The first large-read pair uses the same original
timing probe and input image on both arms. Both read sweeps completed and
were reaped, but later harness actions missed a reader setup deadline
and a shutdown launch; those guests do not count as clean concurrent
qualification or as S5 passes. The synchronized pair for that round
is separate. The later pairs share the pipe-barrier fixture and complete
both workloads. All six synchronized guests settle VFS and reach S5.

### Matched application reads

3 independent read pairs. Values below are medians of the per-guest
statistics. Full per-guest minimum, median, P90, P95, P99, maximum,
byte counts, sample counts and access patterns are in the raw ledger.

| App read | READ/reply pairs | N per arm | Median µs A/B | P99 µs A/B | MiB/s A/B | Paired P99 change in B |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 4 KiB | 1 | 1,056 | 232.0/188.6 | 618.9/444.7 | 16.2/20.1 | -32.4%, -53.2%, +15.3% |
| 8 KiB | 2 | 1,056 | 726.4/508.1 | 2379.1/1090.7 | 8.9/14.2 | -73.8%, -74.8%, +58.4% |
| 16 KiB | 4 | 1,056 | 907.5/795.6 | 1569.2/1488.9 | 16.3/17.8 | -5.1%, -5.1%, +8.1% |
| 32 KiB | 8 | 1,056 | 1765.6/1548.9 | 2947.6/2670.6 | 16.6/20.0 | +47.6%, -23.9%, +12.2% |
| 64 KiB | 16 | 1,056 | 3518.6/3469.8 | 5111.8/5031.5 | 17.3/17.8 | -15.4%, +12.4%, +25.1% |
| 128 KiB | 32 | 1,056 | 8207.8/6890.2 | 26384.1/10071.8 | 11.3/17.8 | -55.9%, -61.8%, +8.1% |
| 256 KiB | 64 | 1,056 | 14863.8/15005.4 | 27853.8/28721.3 | 15.2/15.2 | -11.7%, -7.3%, +43.8% |

### Synchronized readers

3 independent, guest-matched pairs in the reader matrix.
All readers signal readiness after acquiring and preparing their fixtures.
The parent releases the cohort using native pipes. Preparation is outside
the measurement. Reported overlaps use guest read intervals as well as
each reader's outer time span.

| Workload | Aggregate MiB/s A/B | Paired B change | Minimum-reader MiB/s A/B | Jain A/B |
| --- | ---: | --- | ---: | ---: |
| One reader, same-file control | 21.2/20.8 | +1.4%, -8.1%, -2.4% | 21.2/20.8 | 1.000/1.000 |
| Two, same file | 85.2/76.4 | -9.1%, -15.6%, -18.9% | 42.6/38.2 | 1.000/1.000 |
| Four, same file | 66.0/52.8 | -20.0%, -20.6%, -5.8% | 16.5/13.2 | 1.000/1.000 |
| Eight, same file | 70.8/80.2 | +53.8%, -3.4%, +8.6% | 8.8/10.0 | 0.998/0.999 |
| Four, different files | 82.4/75.9 | +0.2%, -8.0%, -18.8% | 20.6/19.0 | 1.000/1.000 |
| Four, mixed 4 and 64 KiB | 80.8/80.0 | -14.3%, -11.6%, -0.7% | 19.7/17.3 | 0.910/0.912 |
| Four, sequential and random | 79.9/63.2 | -22.9%, -19.3%, -16.2% | 20.0/15.8 | 0.998/0.999 |

The 4 KiB control does not show a persistent slowdown. Sequential
64 and 256 KiB P99 exceed tolerance in the third pair only. The prior
nominal 64 KiB short-read tail does not establish a large transfer
regression and cannot be substituted for aggregated reads. Aligned
random reads do show a repeated effect: 64 KiB P99 was **+23%, +42%,
−6%** and 256 KiB P99 was **−3%, +116%, +41%**. Throughput fell beyond
10% in two pairs for each. Unaligned 8 KiB P99 and the 64 KiB unaligned
P95 similarly miss tolerance twice. Whole-file, repeated-offset and
first-after-pause samples are retained; their smaller counts do not
establish a tail guarantee.

Both readers in the two-reader case and all readers in the four- and
eight-reader cases finished with exact contents, independent positions
and repeat EOF. The same-file two- and four-reader throughput and the
mixed-size four-reader throughput breached tolerance twice. The mixed
sequential/random result fell **16–23% in all three pairs**. Minimum
reader throughput followed the aggregate in that group. Jain index
does not show a persistent fairness loss; low throughput can affect
all readers similarly. The one-reader and eight-reader same-file
controls did not show a persistent aggregate slowdown. Do not infer
linear scaling from either backing: the VFS pulls and handles requests
serially while several callers can overlap their waits. The FAT probe
acquisition timings measure native file snapshot/spawn and overlap
earlier workers; they are separate from bundled GUI launch and
provider decoding. Measured CPU windows are per group and include setup,
waiting and closing; they do not isolate the active reader interval.

### Tail attribution

The first diagnostic images with reference-file preloading filled the
65,536-entry trace. Those captures and an earlier clock rejection are
retained. A focused pass omitted the reference preload, relied on the
separately byte-checked primary workloads, and still checked lengths,
cursor progress, EOF and closure. Each trace joined all 768 payload
transactions for 48 aligned random 64 KiB reads and another 768 for
12 aligned random 256 KiB reads, with no missing tracked edges. These
short traced batches characterize observed samples and do not supply a
second tail qualification.

| Random read · trace interval median per 4 KiB transport | A | B |
| --- | ---: | ---: |
| 64 KiB · queue residence | 239 µs | 125 µs |
| 64 KiB · pull to reply | 40 µs | 19 µs |
| 64 KiB · ready to consume | 46 µs | 20 µs |
| 256 KiB · queue residence | 223 µs | 129 µs |
| 256 KiB · pull to reply | 36 µs | 19 µs |
| 256 KiB · ready to consume | 44 µs | 20 µs |

Of the slowest traced 256 KiB read in A (39.63 ms), 26.91 ms was
summed queue residence, 5.49 ms ready to consume and 3.11 ms pull to
reply. In B (14.64 ms), the corresponding totals were 10.49, 1.49
and 1.21 ms. The trace ledger retains request IDs for these joins.
The traced B direction reverses the uninstrumented slowdown in two
of three release pairs. The change spans publication, queue residence,
service and post-reply continuation; it does not isolate archive
decode or measure an independent trace tax. Host vCPU runnable waits
were captured over outer invocation windows; they cannot be assigned
to individual tail samples. The trace identifies where time elapsed
and shows run-dependent scheduling. It does not assign all of the
production difference to host interference or shared VFS.

The focused four-reader archive capture joined all 1,792 payload
transactions, 448 per reader. Median queue wait ranged from 125 to
174 µs per chunk; median pull-to-reply was 39–40 µs. The slowest
32 KiB app read took 12.61 ms: 10.73 ms was after client-ready and
before consume, 1.31 ms was queue residence and 0.30 ms was service
execution through the recorded reply marker. The other arm did not
start after its inherited launcher and boot inputs became unavailable,
so this is one-arm attribution. Client-ready-to-consume includes
resumption and continuation; the trace does not consistently expose
a separate client dispatch. The shared serialized service and the
archive provider cost are real, but there is no evidence to justify
an additional module change or to waive the production regressions.

## Memory and release decision

The frozen ordinary release uses **146,947 managed resident PFNs
(574.01 MiB)** with no pin. The eager opt-in release uses **78,788
managed resident PFNs + 21,921 pinned PFNs (393.39 MiB)**, a net saving
of **46,238 PFNs (180.62 MiB)**. The settled samples return to their
respective baselines after reader and launcher closure; the pin and VFS
private backing are stable. VFS private backing is 23,577 PFNs embedded
and 856 with the module. The embedded RAMFS image carve is 22,719 PFNs;
the module has no image carve. The accounting delta is zero in both
domains. Depending on the guest, an intermediate closed-reader sample
still includes launcher/terminal state; it does not represent a new
persistent resource copy. Temporary stack scratch, client buffers and
allocator payload use are distinct from resident backing.

Independent frozen owner-array and page-table walks reconcile both
VMs at desktop and after exercise. All 21,921 module PTEs map the
expected contiguous PFNs outside the managed pool, are read-only and
NX, and retain their identity across the checkpoints. In a separate
four-reader diagnostic with reference preparation, captured peaks
were 169,338 and 123,100 tracked PFNs (661.48 and 480.86 MiB); PID 3
private counts remained 23,577 and 856. The peaks include guest
probe buffers and process pages, and the diagnostic image has its
own baseline. They are sampled values, not a continuous allocator
high-water measurement. The bounded provider scratch introduces no
additional permanent copy.

| Gate | Decision |
| --- | --- |
| 1. Large-request performance | Does not pass. Repeated random-read latency and throughput breaches. Sequential tails vary by pair. |
| 2. Concurrent resource access | Correctness and settlement pass the synchronized reader workloads. Multiple throughput gates fail. |
| 3. Resource module production readiness | Hold. The application-visible regressions are reproducible; the marginal archive cost and shared scheduling delays need separate attribution. |
| 4. Default activation | Keep embedded; opt in with `boot_resources` and the matching SUNRES01 module. Keep eager native main stacks as the independent default. |
| 5. Final ordinary release memory | 574.01 MiB settled for the verified frozen ordinary release. No new default-enabled build was eligible. |
| 6. MEMORY-04 kernel accounting | Ready for settled physical accounting and independent pinned-domain attribution. No unconditional instantaneous peak claim. |
| 7. MEMORY-06 diagnostics | Ready for bounded queue/dispatch and copy diagnostics. The evidence authorizes no scheduler, polling, cache or transport change. |

## Native smoke and remaining coverage

Both ordinary-profile smoke images booted and reached S5 with clean
VFS settlement. The receipts show Calculator input, Files navigation,
Tasks Monitor and the Light Lens image path, with those applications
reaped. Terminal was visible and accepted input; its dedicated close
witness in these smoke runs was incomplete. The six timed synchronized
guests independently reaped their launcher and readers before S5.
The AV resource probe byte-compared the complete FAT-backed MJPEG AVI;
this is a file-read control separate from video presentation and the
module's immutable data. The current smoke run did not verify video
presentation or an overlapping PCM playback and resource read.
The two audio captures had no nonzero samples. The previous native
application, audio and 512 MiB results remain separate qualification.
The MiniType open still returns ENOENT through the unpopulated
`/usr` traversal in both backings; existing GUI font rendering uses
linked resources and does not qualify a streamed font.

The initial smoke harness could not type a pipe through QMP and left
incomplete commands. The corrected GUI replay and the focused
embedded four-reader trace stopped before boot: the inherited runner,
ordinary release ELFs/ISOs and original boot master had become
unavailable under `target/memory-05a`, `target/memory-03` and
`target/memory-02b`. The verified input hashes, completed 05C captures,
failed launch logs and prior report ledgers are retained. No new image
was substituted for the frozen comparison. Complete the blocked
smoke and paired concurrent attribution from the identified artifacts
or a fresh matched cohort in a later milestone. The throughput and
random-tail failures already establish the production hold.

## Verification scope

Current host checks pass 147 embedded filesystem, 149 module filesystem,
194 IPC, 13 telemetry, 11 kernel accounting and 65 media/application
tests. The generated archive exactly matches the deployed 89,785,609-byte
file. Both VFS library configurations pass 108 checks and reproduce the
historical `boot_root_seed_precedes_registration_and_writable_service_publication`
failure. This counts the host reproduction separately from native boot,
file service settlement and S5.

No cache, extra permanent resource copy, scheduler or VFS policy is
introduced by the diagnostics. The existing partial-block scratch
placement experiment in 05B did not improve the unaligned path.
The qualified 512 MiB evidence carries forward as an independent test;
there is no new runtime memory implementation requiring that matrix
again. The ordinary embedded selector remains the compatibility path
and eager stacks remain independently selected.
