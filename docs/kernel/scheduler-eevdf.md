# EEVDF scheduling

EEVDF is the boot default. One explicit `scheduler=rr` kernel command-line
token selects the prior adaptive RR policy for rollback. Unknown or duplicate
selectors leave EEVDF enabled. Check the serial `[SCHED] policy=` receipt.
The scheduler has one per-CPU ready queue and current-task record. The old
BORE tiers, alternate core array, aging and churn penalties are gone.

The local picker considers detached, Ready, affinity-compatible tasks with
dispatchable saved contexts and no pending remote stack handoff. Under the
scheduler guard it computes the nice-weighted mean virtual runtime, then
selects the earliest remaining virtual deadline among tasks at or behind
that mean. Queue order breaks ties. New tasks start at the local floor;
migration translates the offset and returning sleepers have at most two
requests of placement credit. An empty eligible set can trigger bounded
work stealing. The first stolen task and bounded strict-nice wake bypasses
can dispatch directly, outside local deadline order.

Requests are two 10 ms ticks. This is a service budget, not a wall-time
guarantee. A priority interruption keeps the unspent portion under the
existing residual floor. Runtime already charged to a previous fragment
is excluded from the next virtual charge. A nice change affects queued
selection and subsequent fragments; a running fragment is charged at its
dispatch weight. Actual CPU accounting remains independent of virtual time.

## Priority and telemetry

From a session permitted to look up niced, use `nicectl status PID` and
`nicectl set PID NICE` (-10 through +10). These operate on a task PID;
they do not implicitly retune all threads of an application. Status reads
the live value even for tasks outside the daemon's configured watchdog table.
For forwarded requests, syscalls 83 and 84 use the live IPC reply target's
UID under the scheduler lock. Non-root callers can only lower priority for
their own UID. The signed result in RAX is preserved; R8 reports success so
nice -1 is distinguishable from an error. The development SSH capability
mask still denies niced discovery.

The daemon samples CPU nanoseconds over elapsed telemetry time, matching
PID and address-space generation to avoid treating a new task's cumulative
runtime as a sample. The telemetry page layout is unchanged. The kernel
build stages both niced and nicectl from the same package.

## December 25, 2026 observations

Three alternating KVM pairs replayed the earlier frozen smoke images with
one vCPU, 2 GiB, host CPU 12 and identical schedbench ELF
`a46ddd3966c5457742c9951da3fa6c816fcc01c3bdaa3815b2567b92d8fd2170`.
Each boot ran four workers for four seconds at equal nice, then four seconds
with mixed nice. Values are reported operations per second. The last column
counts sunlightd spawn receipts from first START to first SAMPLE.

| Order | Equal RR | Equal EEVDF | Delta | Mixed RR | Mixed EEVDF | Delta | Spawns RR / EEVDF |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RR first | 185,298 | 95,710 | -48.3% | 149,930 | 135,759 | -9.5% | 0 / 16 |
| EEVDF first | 161,203 | 98,407 | -39.0% | 141,972 | 136,363 | -4.0% | 1 / 16 |
| RR first | 233,104 | 147,432 | -36.8% | 205,495 | 190,095 | -7.5% | 1 / 16 |

All twelve END records reported success and worker progress. The eight-run
mixed-suite validator correctly rejects these two-run smoke images as
incomplete. Local logs: `target/eevdf-pairs80/`; shorter attempts in
`target/eevdf-recheck/` and `target/eevdf-pairs/` did not finish boot or
measurement. The observed deficit is real for this workload. Startup work,
host build activity and placement were not equivalent. These images predate
the integrated kernel. They cannot establish steady-state scheduler overhead
or qualify the new default's single-core throughput. Repeat after the
autostart queue drains, with the same idle host and integrated ELF for
both policies, before making that claim.

The dispatcher host probe exercises nice share reversal, residual charging,
migration, affinity and rollback. The queue, policy and admission probes
also passed. The aggregate host runner stops at the separate foreground
proof's outdated process model. On the installed four-vCPU development VM,
Top refreshed live CPU data and a local console changed its priority from
0 to +6 to -1 and back to 0. A request for 261 failed without changing -1.
After orderly exit the kernel reaped Top and status failed.
