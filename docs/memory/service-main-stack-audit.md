# Why small SunlightOS services start at 2 MiB

December 19, 2026 · source at `ffd522f02` · ordinary service configuration.

The default kernel immediately allocates 512 private 4 KiB frames for each
process's main user stack. This is the common 2 MiB charge before the
executable, allocator, buffers or shared mappings are counted. The
[2 MiB limit](../../kernel/src/process/layout.rs#L2) accommodates services
with deep startup stacks: the previous 512 KiB limit broke `sunlightd`.
Boot maps the initial stacks for `init`, VFS and TTY directly; normal
[spawn and exec](../../kernel/src/process/spawn.rs#L576) reach the same
[stack mapper](../../kernel/src/process/spawn.rs#L1106).

[Task Manager](../../services/sunlight-tasks/src/main.rs#L710) displays
private, shared and mapped memory separately. [Top](../../sunlight-top/src/ui/table.rs#L91)
uses the mapped total, which can also include shared or device mappings.
Present stack pages count as private RAM even if the service never accesses
them. A reserved virtual range with no present pages does not add to that
charge. Summing mapped memory across processes can count the same physical
backing more than once.

## Existing on-demand option

`demand_main_stack` keeps the native 2 MiB address range, adds unmapped
guards and normally backs just the top four pages (16 KiB) at launch. The
seed grows if the startup arguments and environment need more space. The
kernel backs individual pages as they are accessed, including through
checked user copies. Backing uses zeroed, non-executable pages and remains
resident until VM teardown. Helios main stacks, worker stacks and kernel
stacks are outside this option. The feature remains opt-in.

## Matched boot sample

Built both release kernels with `cargo build --locked --release -p
sunlight-kernel`, adding only `--features demand_main_stack` for the demand
build. Booted separate 2 GiB BIOS guests using QEMU 11.1.4 TCG with two
vCPUs, VirtIO VGA, no network and no writable disk. Both reached session
service readiness and eligible bundle discovery. Both startup tasks below
exited normally; the kernel logged these user leaf frames at VM reaping:

| Startup task | Eager | On demand | Saved |
| --- | ---: | ---: | ---: |
| `storagectl` | 522 (2,088 KiB) | 14 (56 KiB) | 508 frames (2,032 KiB) |
| `sunlight-swapd` | 515 (2,060 KiB) | 7 (28 KiB) | 508 frames (2,032 KiB) |

The totals include the loaded image; the delta matches the difference
between the 512-page eager stack and the four-page seed. Each reaping log
also reports eight page-table frames and zero swap blocks for these tasks.
This measures two short-lived processes, not today's total desktop savings.
The host stack ledger test passed. Build logs, QEMU arguments and serial
logs are in `target/service-ram-audit/`.

The prior [matched stack census](demand-backed-main-user-stacks.md) saved
15,908 physical pages (62.14 MiB) across 32 native process leaders at
document idle. Its historical cases also show why a uniform small cap is
wrong: `sunlightd` alone used a 616 KiB span. Those older runs used a
compressed resource build; their totals should not be applied directly to
the current desktop.

## Before making it the default

Run the existing [Ring 3 fixture](../../tools/tests/main_stack_ring3.S)
through a verified launch path on the demand build. Prove deep and sparse
growth, guard behavior, allocation failure, and reclamation across exit and
exec. Then compare idle, peak and recovery memory across matched desktop
and service workloads. The [previous fixture run](demand-stack-startup-readiness.md)
did not establish demand fixture execution; passing the boot gate here
does not close that gap.

Measure service heaps and mapped assets separately after removing the
common stack charge. TTY and native TLS already select adaptive heap
profiles. UAC and net server still use static arenas; optimizing those
requires service-specific measurements of idle and peak demand.

This audit makes no runtime or build default changes.
