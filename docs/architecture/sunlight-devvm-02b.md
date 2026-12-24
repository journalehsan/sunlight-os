# DEVVM-02B — persistence and heap attribution

2026-12-24 · installed Alpha generation 9, recovery 8. **PARTIAL**.
Local evidence: vm/logs/02b-gen9.log, 02b-*.ppm (scene), 02b-tests.log.

## Heap

The [02A checkpoints](sunlight-devvm-02a-results.json) take precedence over
the prose: deployment alone had one early step. Four warm-ups preceded each.

| Workload | Cycles | Heap start → end (bytes) | Delta |
|---|---:|---:|---:|
| Run / Monitor / close | 100 | 5,002,200 → 5,012,472 | +10,272 |
| Deploy only | 100 | 5,012,472 → 5,014,520 | +2,048 |
| Deploy / Run / verify / close | 100 | 5,014,520 → 5,024,760 | +10,240 |
| Focused Run with Terminal and SSH | 24 | 5,298,608 → 5,300,656 | +2,048 |

**PASS** for the reproduced step. Kernel CAP_BROKER owns TokenHistory.words
(kernel/src/capability/token_history.rs). Matched staging and symbol ELF
.text SHA-256 c5dbbf6a441a0f47ea68f657baaf5f05f6c581bdeb2c4e19105a896dd98bc520.
Read only vector capacity and length via QMP HMP at broker +8/+24
(symbol ffffffff86327150 for this build only). At cycles 0/10/11/24,
length was 5488/5631/5644/5832, capacity 5632/5632/5888/5888. Heap was
unchanged through 10, then +2048 at 11 and still +2048 at 24. Settled
shared 5,869,568, PT 2,007,040, tasks 45; private rose one page.
Transient samples with another task or 4,272 extra bytes were not endpoints.

Reachable, bounded, sustained retention: spare slots accept new identities;
old words remain searchable and cannot be recycled. Each reserve adds
256 × 8 bytes. At 65,536 words (512 KiB), fresh issuance fails closed.
No warm-up plateau; idle also stepped at ticks 86374, 107574, 128974,
150374. No reason to exhaust the broker with 1,000 cycles. **PARTIAL**
historical attribution: 11 chunks explain 22,528 of 22,560 by size,
without historical vector counts. Remaining 32 bytes unresolved. Allocated
bytes alone cannot establish fragmentation or exclude other leaks.

## Native persistence

| Application | Reopen | Update | Rollback | Redeploy | Cold boot |
|---|---|---|---|---|---|
| Files | PASS | PASS | PASS | PASS | BLOCKED |
| Text Editor | PASS | PASS | PASS | PASS | BLOCKED |
| Calendar | PASS | PASS | PASS | PASS | PASS |
| System Monitor | PASS | PASS | PASS | PASS | PASS |
| Voice Recorder | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED |
| Terminal | NOT_APPLICABLE | NOT_APPLICABLE | NOT_APPLICABLE | NOT_APPLICABLE | NOT_APPLICABLE |
| Calculator | NOT_APPLICABLE | NOT_APPLICABLE | NOT_APPLICABLE | NOT_APPLICABLE | NOT_APPLICABLE |

Files showed /home/user/Documents/devvm02b7e31/probe.txt; SSH read
sunlight7e31 plus LF (13 bytes). Edit saved /tmp/untitled.txtdevvm02b7e31.txt
and reopened editor7e31 (10 bytes). Both disappeared on installed cold boot:
home and tmp are volatile. SHA-256 reconstructed from readbacks respectively:
e7376e34b426d2f7b12e34dd2d3cf3a8113ac908f87c2eb9a74d1950627dd8c4,
f7817370e529c7fe289550b8097ab4ff890824e7b6b8db87dd6387d3786e9a76.
Monitor retained the existing System view (account:0:M). No isolated
Recorder capture device or known saved recording fixture; no capture tested.
No durable preferences/history identified for Terminal or Calculator.

**PASS** Calendar devvm02b7e31, 2026-12-24 09:00, event 1, KV value
plus ACL SHA-256 6851cedf52c31bad969b86092750b4cf1a4e31e66b8903b8b50d893daa1f89fb.
**PASS** cleanup: deleted through Calendar, removed only the newly created
zero-length global index via desktop sunlight-kvctl after verifying absence
at baseline. Second reboot: zero events, both indexes absent, nine original
keys, both volatile paths absent. Run recent history changed normally.

**PASS** installation UUID 38c48f7a-43bb-4dc0-ab08-68c4d3eb546f,
staged/installed/running hashes, SSH known_hosts and client public key,
authenticated 1000:1000, unrelated KV records (CRC-checked latest values
and ACLs). **PARTIAL** UAC: passwd/group PTY readbacks matched across both
boots; no independent full policy snapshot. **PASS** concurrent SSH and
graphical Terminal pwd during application coverage; one stale input prefix
caused a command error before successful retry. Sessions closed before reboot.

## Focused regression procedure

1. **PASS** Run tasks, Alt+F4, match DEV-APP PID to process_reaped and
   check settled DEV-MEM and DEV-MAPS. 24/24 collected, KV PID 21 stayed
   at 16 mappings. Use existing prebuilt artifacts; release QMP before CLI.
2. **PASS** Create a unique Calendar event on an empty test date. Check
   KV owner after close and relaunch. Base retained five pages per populated
   launch (16→21→26). Calendar now requests GET_SHM2 in-place and copies
   before release, retaining legacy reply support. Fixed launches 16→16,
   26→26. Host cargo test -p sunlight-calendar --target x86_64-unknown-linux-gnu:
   15 passed. Other legacy clients remain unqualified.
3. **PASS** dev.sh deploy, reopen via Run, verify, rollback, reopen and
   compare version live to base, then deploy again. Update/rollback/repeat
   PIDs: Calendar 874/883/895, Editor 877/886/913, Monitor 880/889/920,
   Files 898/904/909. One busy manager refusal excluded. Restored original
   selections except fixed Calendar cc28f321, verified after both boots.
4. **PASS** dev.sh reboot --headless, verify, login, compare native views
   and KV, remove only test data, repeat reboot and verify after desktop.

**BLOCKED** independent service deployment: application replacement does
not establish service handoff, outstanding IPC settlement or state recovery.
