# SUNLIGHT-WISEOWL-PERF-01 — native idle attribution

**PARTIAL.** Brain meets the idle target. Whole-machine CPU is much higher than
the CPU charged to Wise Owl. The final installed desktop with both running
Wise Owl daemons stopped used 23.66% host and 22.97% guest. With Brain ready
and no UI the corresponding samples were 23.60% and 22.98%. These are
different boots of the same release, not evidence of a 0.06-point saving.

[Measurements and gates](sunlight-wiseowl-perf-01-results.json). Raw local
evidence: `target/owlperf/`. Disposable managed installations only. No dev
disk, firmware or snapshot operations. No scheduler, priority or timer
policy changes.

## Attribution

INST-1A's owlcheck.py reads host /proc/PID/stat. Its six-second samples
(owlmetrics.log and idle3.log) were **whole QEMU**: 99.66/99.83/99.83
and 24.16/25.33/24.00 percent for desktop/open after chat/closed. Brain
was already running on the desktop. The 10 ms change removed a runnable
yield loop but each timeout still led to two empty lifecycle probes and
another timed receive. Continuous primary traffic skipped both probes.

On the original installed release, rates.jsonl shows receive generation
59209 → 60304 in 12.009 guest seconds, 56.62 ms charged CPU. That is
91.2 arms/s and about 52 µs charged per arm including all other Brain work.
Two probes per timeout implies about 182 probes/s in an empty interval;
the probe count is inferred, not separately traced. No conversation was
submitted. Ordinary 12 s baseline phases charged Brain 0.59–0.68% idle.
Neither this expense nor the console explains the other ~23 points.

Brain now registers the three names against one owned inbox. A checked
indefinite receive handles queued and future messages without an independent
check-to-sleep gap. Lifecycle labels are dispatched before BrainOp decoding.
Since an ordinary sender can reach the inbox, the kernel's validation of the
sender badge, live trusted role and generation is mandatory before adapter
access. Body fields cannot select the role. Restricted name lookups remain;
the names now share queue capacity and no longer provide queue isolation.
The supervisor handles service termination. Registration/receive failures
exit instead of spinning. No background model work or maintenance deadline
exists in the normal daemon loop. The idle process shows zero charged
runtime delta and zero receive deadline arms. This bounds aggregate work;
it is not a separate lock, VFS or inference profiler.

The UI still wakes for the standard 200 ms Display poll. In inventory.txt
the 20.06 s idle interval advanced UI call and receive generations by 100
each; Brain's last-run tick stayed 3670 and its call generation stayed 18.
The console checks transport and card expiry on Tick; a tick alone need
not repaint. No instrumentation establishes exact redraw, retry, queue
depth, logging, contention or VFS operation counts. Do not attribute
system VFS or Display runtime exclusively to this client. Future work:
measure per-client Display work, split actual commits from snapshots, and
profile the services-off desktop before optimizing other owners.

## Native comparison

**Same-boot control (pair.jsonl, pair.log).** Repeated on the final 1 CPU,
2 GiB installation with 30-second idle windows. Guest / host: ready
22.130 / 22.610, open 21.963 / 22.441, post-chat 22.676 / 23.116,
closed 21.973 / 22.503, both daemons stopped and reaped 21.947 / 22.352.
Post-chat increment **+0.729 / +0.764 points**; closed +0.026 / +0.151.
This meets the engineering targets in this run, not a fleet-wide bound.
Twenty more turns: first 132.68 ms, median 123.83, p95 184.65.

Installed Alpha, BIOS, KVM, VirtIO, no networking, 1 vCPU/2048 MiB unless
specified. Percent of one CPU; four-core guest busy is summed, never averaged.
Read-only QMP memory sampling used release symbols and Rust type layouts
from the matching feature set (layout.log). Validate process names and PIDs
against serial. Process CPU is delta of closed cpu_runtime_ns intervals
over guest elapsed time. Reaped rows can remain in the vector; use serial
to establish exit. Guest busy is elapsed less halted time per idle clock,
using the open halt start or last monotonic tick for busy samples. Reads
are sequential, not atomic; tick quantization, pending charges, QMP and
concurrent host work limit precision. Host CPU uses QEMU user + system
ticks over host monotonic time. Samples are observations, not confidence
bounds. Builds differ in packaged code; the original ISO was the exact
INST-1A artifact, not a rebuild of current HEAD.

| Phase | Brain before → final | UI before → final | Guest before → final | Host before → final |
| --- | ---: | ---: | ---: | ---: |
| Ready, no UI | 0.643 → 0 | — | 26.38 → 22.98 | 27.09 → 23.60 |
| Open | 0.612 → 0 | 0.053 → 0.058 | 26.30 → 32.27 | 26.85 → 29.02 |
| Active | 0.670 → 0.116 | 1.146 → 1.831 | 28.16 → 35.59 | 29.12 → 36.30 |
| After chat | 0.609 → 0 | 0.049 → 0.060 | 20.64 → 30.49 | 21.12 → 30.98 |
| Minimized | — → 0 | — → 0.049 | — → 25.45 | — → 25.92 |

The final timing run overlapped other VM tests. Direct idle process totals
are below 1%; whole-system incremental cost is **not established** by
subtracting the noisy open and desktop windows. MemoryDB still reports
Access at mkdir; no healthy persistence, index or memory-provider claim.
Brain initializes before login so services-without-UI and ready Brain are
the same state, with separate per-process and whole-system measurements.

Twenty alternating hello/hi turns per profile, waiting for a fresh serial
CONSOLE_UI_CHAT PASS after each Return. Median / nearest-rank p95 changed
from 128.25 / 191.89 to 112.61 / 174.97 ms. First sample increased from
136.44 to 160.84 ms; first-response nonregression is unresolved. This
measures QMP input to host observation of the handler marker, including
polling overhead, not presentation latency. Screenshots sample replies,
not every frame. The first final click missed the composer (finalmiss0.png,
final.err); focused.jsonl starts after correcting focus. No turn from the
miss was counted. These are local greeting turns, not independent new
sessions or general model evaluation.

## Native evidence and limits

Final focused.jsonl: 15 consecutive 60-second post-conversation samples
on 1 vCPU / 2 GiB. Brain accumulated zero charged time and no receive
deadline generations; UI ranged 0.0470–0.0631%. Guest / host after closing
were 22.67 / 23.43%, after reopening 22.52 / 23.18%. PIDs 43 and 45
were reaped. The long soak was not repeated on each profile. Simultaneous
requesters and cancellation were not separately exercised in the guest.

- before3.jsonl, before.log, rates.jsonl: original. First two attempts
  rejected busy snapshots; the sampler then accepted busy clock samples.
  after.jsonl and soak.jsonl are the intermediate Brain-only build.
- controlresizecheck.png and control.log: replacement surface stayed black.
  The console now updates dimensions and requests a draw on Resized.
  liveactual.png and live.log show generations 2/3 at 900×616 and 900×544,
  with repainted controls. livehidden.png and liverestore.png show minimize
  and dock restore. concurrent.png and liverestart.png show Terminal with
  Wise Owl; PID 29 reaped, 48 ready, liveanswer.png confirms a reply after
  reopening. Both services then reaped before liveoff.jsonl.
- inventory.txt: separate installed run because the soak held QMP (res1.txt).
  Managed frames 60640 → 61697 → 61699 → 61699 → 60640. Each daemon and
  UI had three populated descriptor slots (256 × 40 bytes, release_backend
  bool niche at offset 32); UI returned to zero with no receive deadline or
  reply target and serial reaping reported ipc_cleared=0. This is sampled
  evidence, not a global endpoint, SHM or timer inventory.
- grid*.jsonl/log: three other installed profiles; final.jsonl and
  focused.jsonl: primary. reg.log and owlreg1 through owlreg11 logs/JSON:
  ten KVM desktops, alternating CPU/RAM and BIOS/OVMF, snapshot before
  five and restore before six, nine host shutdown requests with session
  settlement, Terminal shutdown on ten, TCG BIOS login shutdown on eleven.
  All reached S5 and stopped. Hosted Brain library: 190 passed (host.log).
- The separate pre-INST-1 debug ISO failure stays BLOCKED as in
  [INST-1A](sunlight-inst-1a.md): headgate.log and matched.log reproduce
  accounting.rs:313 with zero reserved frames before namespace startup.
  The earlier empty serial run remains unexplained. No gate was relaxed.
