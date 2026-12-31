# VFS-ACCOUNTING-01 · Detached completion addendum

**Resource accounting CLOSED, 15/15.** The [original](VFS-ACCOUNTING-01.md)
remains a historical 14/15. [VFS-CANCEL-01](VFS-CANCEL-01.md) supplies
the outstanding installed observation on the same generation 2 payload.
This decision is independent of native cancellation timing admission.

## Ordered census for request 224

[Numbered receipts](vfs-cancel-01-evidence/detached.txt) ·
[Joined SYNC](vfs-cancel-01-evidence/summary.json) ·
[Run and shutdown](vfs-cancel-01-evidence/run.txt)

Epoch 1, source 4, parent 3, lease 1, local mount 3. The acquisition
establishes the epoch for this interval. The SYNC lines carry PID,
incarnation and ID. Match all three within the same boot, operation
and live registration. Exclude the earlier isolated Runtime. Its IDs
can overlap. The following are ordered observations from different
owners. Kernel proxy counts and Ring 3 rows measure overlapping resources.

| Serial lines | Observed state |
|---|---|
| 14857–14885 | Mounted baseline including observer, 114 owner FDs, no worker entries, service proxies, stat or file slots, detached requests or CLOSEs. Ring 3 files/descriptions 0/0, heap 193,073 |
| 14887–14901 | Parent opens temporary file. Child inventory 118 FDs, one proxy and reference, heap 193,235. Child open raises service tables to 2/2 and heap to 193,397 |
| 14903–14910 | SYNC 224 dispatched and unreplied at retirement of PID 57 incarnation 106. Proxy rows/refs 2/2 → 1/1. Terminal VM identity 130, exit 137, reaped 44 user frames and eight table frames |
| 14913–14920 | Same detached SYNC settled errno zero. Retention drain releases child row, 2/2 → 1/1 and 193,397 → 193,235. Parent closes token 32, reopens and closes 34. Both acknowledgements successful. Heap returns to 193,073 twice. Parent verified one byte x, unlinked and synchronized directory |
| 14924–15037 | Parent 56 reaped. Child has zero FDs. Two inventories at 114 owner FDs, zero worker FDs, proxy rows/refs, stat slots, file slots, detached and CLOSE obligations. Five broader IPC reply waits also present at baseline |
| 15039–15048 | Ring 3 rows and descriptions zero, four unrelated global handles, no mount handle, inode reference, distinct open inode or path capacity. Usage (0,14,14). No staged payload, orphan or fence. 70 explicit barriers across mount, unmount count 0 → 1. Lease settled with zero pending and mapping users. Heap 192,058, two mounts, budget 383 |
| 21674–21686 | Service settlement and pre-S5 descriptions/refs zero. Vacant parent, no active lease, pending block, transport work, mapping user, retained data, flush or unresolved duty. Controller reserve 20,480 bytes. ACPI S5 |

The detached publication is evidenced by retirement plus the matching
detached-only reply branch. No instantaneous inventory sampled a nonzero
detached counter. Reaping precedes completion here. A missing process
or a later zero on its own would be insufficient. The parent also
synchronized, so byte verification cannot isolate the child's flush.
The temporary file was intentionally removed. Offline inspection verified
cleanup and surviving payloads. Heap comparisons use service requested
bytes, not a global kernel allocation census.

## Accounting admission matrix

| Gate | Status | Basis |
|---|---|---|
| Ownership matrix | PASS | Original owner inventory and lifecycle contract |
| Descriptor accounting | PASS | 114 → 118 → 114 and PID 57 zero |
| Open descriptions | PASS | 0/0 → 2/2 → 0/0 |
| Service references | PASS | Proxy retirement and independent service drain |
| Pending requests | PASS | New correlated detached completion and cleanup above |
| Cleanup obligations | PASS | Release acknowledgements, tail and compensation regression |
| Mount and inode accounting | PASS | No pins, clean usage and offline inspection |
| Controller buffers | PASS | Five retained pages per measured controller |
| Desktop difference | PASS | Preserved 96 + 39 + 69 bytes |
| Current unexplained growth | PASS | 102/102 equal releases |
| Legitimate retention | PASS | Original vector, name and mount analysis preserved |
| Mount ceiling | PASS | Original refusal 385, current consumption within budget |
| Focused accounting endurance | PASS | Preserved 622.106 seconds and 115/115 equal samples |
| Independent integrity | PASS | Original and repeated offline and cold evidence |
| Final-close regression | PASS | 01B plus focused installed and hosted cohorts |

Preserve the original 706 hosted passes, 20 desktop cycles, 80 reaps,
six comparable boots, 14,000 closes, 2,800 pairs, 11,200 injections,
700 child exits and 113 workload remounts. The historical 2,075 bytes
remain unresolved separately. No desktop reinvestigation.
