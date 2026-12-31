# MINIX-03B evidence

The [report](../MINIX-03B.md) and [gate register](../MINIX-03B-results.json) separate the installed generation 2 candidate at `bea87de2f` from earlier experiments. Run `sha256sum -c SHA256SUMS` here to check the receipts. Disk images, full serial logs and build products stay outside Git. Text excerpts retain original identifiers and may omit unrelated lines and trailing whitespace.

## Isolated installation

- [Preflight](preflight.txt) records host space, deployment and media checks. [GPT](test-gpt.json) identifies the test extent. [Build](build.txt) includes the ordinary check and opt-in release hashes. [Version](native-version.json) compares expected, installed and running payloads.
- [Launch](qemu.argv) records the QEMU arguments with the fixture's inherited lock FD. [QMP](qmp-preflight.json) records disk identities and cache flags. This fixture has no network. Do not apply these launch arguments to a daily-use installation.
- [Generation 1](generation1.txt) documents the destructive Shell fallback on disposable inputs. Its [census](generation1.json), [preflight](gen1-preflight.txt), [version](gen1-native-version.json), [launch](gen1-qemu.argv), [QMP](gen1-qmp-preflight.json) and [monitor](gen1-mixed-monitor.jsonl) are independent of final counts.

## Installed generation 2

- [Native excerpts](native.txt) include serial line numbers for workload checks, Shell results and shutdown. [Census](census.json) lists owner snapshots and grouped counters with varying lease and mount identifiers removed from repeated samples. [Monitor](mixed-monitor.jsonl) contains host process and cumulative QMP samples. The register uses last minus first.
- [Settlement totals](settlement.json) and [per-child records](sync.tsv) are the summary and tabular rows from the [settlement parser](../../../tools/minix/settlement.py). Empty request or reply cells indicate absent observations. To reproduce locally from the repository root, run `python3 tools/minix/settlement.py target/minix03b/serial-orderly2.log docs/architecture/minix-03b-evidence/native-version.json`. The parser checks the payload and correlates exact retirements, exits, replies and parent verification. The original serial SHA-256 binds the line references.
- [Security](security.txt) includes the cold boot, privileged read controls, UID 1000 session and stopped comparison. [Desktop](desktop.txt) includes the separate session, process names, numbered samples, final offline checks and three identical partition digests.
- [Offline](offline.txt) covers MINIX, system qcow2 and the FAT32 ESP. [Readback](readback.json) records raw path bytes, metadata and content hashes. [Linux](linux.txt) records the independent reader and disposable write copies. See [verification modes](../../../tools/minix/verify.sh) and the [Linux checker](../../../tools/minix/verify.c). The original partition is local at `.minix-03b-vm/media/orderly2.img`.

## Host image probes

The [probe script](../../../tools/minix/qcow-publication.sh) creates synthetic qcow2 samples under local `target/qcow-probe.*` directories. [Live copy](qcow-live-copy.txt) compares before and after explicit flush. [Abort](qcow-abort.txt) uses `--abort-probe` with changed data. [Inflight](qcow-inflight.txt) uses `--inflight-probe` to stop the disposable writer inside the explicit flush coroutine. These probes cannot reconstruct the historical termination sequence. No checker repaired an original.

## Hosted and historical results

- [Final core](hosted-final.txt) records the [hosted replay](../../../tools/minix/rw.sh), fault matrix digest, FD harness and configuration reruns. The [earlier replay](hosted.txt) contains timing, integration variants and related suites. [Utilities](utils.txt) records separate failures and stalls.
- [Heap](heap.txt) and [layouts](layouts.txt) separate hosted allocation deltas from target-specific sizes.
- [Historical checks](historical.txt) cover retained 03A receipts and local raw partitions under `target/minix03a`. The two prior installation containers were absent from the recorded temporary paths. The final replay produced an identical [659-row matrix](../minix-03a-evidence/faults.tsv).
