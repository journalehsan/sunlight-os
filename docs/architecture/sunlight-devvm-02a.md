# SUNLIGHT-DEVVM-02A — independent application qualification

2026-12-24 · [Measurements and application identities](sunlight-devvm-02a-results.json)

Use `./tools/vm/dev.sh apps` for selectors, executable and package names,
support and selected override hashes. Run `update files`, close normally,
reopen sunlight-files via Run, then use `version files` and `verify files`
with the same prefix. Rollback affects future launches. Preserve unsaved work.

The private Alpha loader keeps DEVVM-02's checked spawn and PID publication.
Each executable has two 4 MiB banks in one sparse 64 MiB ROM window.
The manager maps just one pair; the kernel checks the slot ID, installed
kernel and copied ELF digest. No guest upload or live page replacement.
Files uses the native SVG builder. Alpha Terminal embeds the font-pilot
scratch output; the initial generic release digest was rejected, then the
recipe was corrected against the embedded artifact and boot record.
Generation 5's single slot remains supported. Full updates advanced the
canonical installation to 9, recovery 8; no recovery exercise.

## Settlement — partial

On generation 6, 100 Run/Monitor closes without deployment retained 409,600
shared bytes, 4,096 page-table bytes and 1,080,384 allocated heap bytes.
On 7 the growing mapping owner was sunlight-kv. Run history reads now
request replies in the caller's key page; the server drops its mapping.
Legacy callers still use the previous protocol. On 8 shared usage stayed
flat but reaped slots accumulated: Vortex discarded Run child statuses.
Stopped the intermediate run after 70 closes. Vortex now collects the
previous child nonblocking before relaunch. On 9 scheduler slots recycled.

After four warm-ups per workload, sampled the next full telemetry line
after normal detach, exit, reap, cleanup and instance removal plus 700 ms
settling (deployment alone has no launch). A: 100 launch/close. B: 100
deploys. C: 100 deploy/launch/verify/close. B/C alternated prebuilt legacy
and Tabler receipts. Released QMP before manager calls after an initial
timeout. C24 interrupted on a harness assertion; reverified the same live
PID 442, closed it and resumed at 25 with the same two hashes. Its deploy
time is unavailable. Some preliminary serial samples were incomplete.

All 18 final checkpoints: 256,081,920 physical bytes used, 99,688,448
private, 3,710,976 shared, 1,806,336 page tables, 42 active tasks and
one window by event balance. Monitor cleanup reported 413/421 frames.
Allocator usage grew by 22,560 bytes in steps across A–C. B was flat.
After mixed coverage three additional shared pages and one page table
remained. No attribution to bounded caches or leak-free claim. Zero
graphics/cache class counters do not measure Display surfaces or every
filesystem cache. See JSON for unavailable counters. No forced reclamation.
Disk allocation stayed 676,016,128 bytes during final qualification;
the window grew on first bank writes, stable through measured B/C.

## Coverage and rollback — pass for launch and identity

All seven independently built, deployed, verified live, closed normally,
and relaunched at their prior digest. Changed builds used package-local
size optimization, Monitor legacy icons or Edit's independent build.
Native captures in vm/logs/02a-*.ppm show Monitor telemetry, Files home,
Calculator keypad, Edit find, Calendar month, Terminal echo and Recorder
ready. Calculator arithmetic, audio capture and saved data were not verified.
JSON times are seconds except guest launch-to-visible milliseconds;
warm means forced package recompile, cached update includes build and
selection, excluding relaunch. Deployment includes CLI and serial parsing.

Isolation passed for live processes and selections. After two focus-related
close misses, explicit Alt+Tab targeting preserved Terminal 747 and an SSH
shell answering pwd across Calculator replacement. PID 752 kept its old
digest; 755 loaded the selected one. Files selection survived. A stray
7 reached Terminal, so the final echo produced a command error. Desktop
and QEMU stayed up. Settings and existing per-app data preservation remain
unverified. Ordinary selections restored (Monitor bank equals base).
Installed Alpha verification passed after desktop startup with matching
hashes and authenticated SSH; other profiles were not exercised.
