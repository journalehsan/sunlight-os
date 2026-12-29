# SUNSCENE-01B.1 native evidence

See the [report](../sunscene-01b.md) and [ledger](../sunscene-01b-results.json). The number in each filename is guest RAM in MiB. PNGs are full QMP screendumps from the VirtIO device named scene. Start, middle and end are representative early, middle and EOF views. The capture times are approximate. Serial traces provide the counts.

## Reproduction

Use an independently provisioned Alpha SSH installation with Home, KVM, two vCPUs and VirtIO at 1280×720. The recorded installation ran the dirty sources identified in sources.sha256 plus the temporary native instrumentation in probe.patch. The patch is for the native build only. No instrumentation is required in the working tree after recording. Compare version files and verified boot IDs before comparing traces.

1. Copy the two ledger derivatives to the new Home volume as first-light.avi and blue-world.avi. Include truncated.avi with only the first 1,024 Blue World bytes. Check the names carefully because the provisioner also supplies a different Blue World.avi.
2. Sign in as user. In Files, use Ctrl+L to visit /home/user/Videos. Select a clip and press Enter. Check the path in the open record. Close Scene before activating the next file.
3. For the picker, use the same user's SSH shell to copy each file to /tmp with its basename. Compare the full copies with cmp. Open Scene from Run, press O, navigate up from /root to / and enter tmp. Select the AVI and press Enter. Repeat First Light three times, waiting for Replay each time. Select the truncated file, then recover with Blue World.
4. Use Space to replay, pause and resume. Drag the top border while playing. Use S to stop, then Space and S for each cycle. Exercise replacement with O during playback. Close with Alt+F4 during playback and Ctrl+Q during pause. Check detachment, process exit, reaping and desktop state. Use dev.sh stop and confirm VFS settlement and S5.

## Serial fields

native-*.log contains selected original lines in order. All SQ times use guest monotonic milliseconds. The guest clock advanced in 10 ms increments. Fields after the event name are listed below.

| Event | Fields |
|---|---|
| open | time, PID, path |
| paint | view entry time, PID, state, decoded, published, dropped, PTS ms, client width, height |
| display | time after redraw, PID, window, visible active compositor with successful damage submission (1) |
| paused | update time, decoded, PTS ms |
| heap | time, live allocations, requested bytes, high-water allocated bytes, failed allocations, backed capacity bytes |
| fds | time, open slots from a 0–255 dup/close census with no session, or −1 on error |
| sys | observation time, telemetry sequence, free physical bytes, unique shared bytes, active tasks, machine CPU basis points, graphics bytes |
| proc | observation time, PID, CPU basis points, private bytes, shared bytes, threads |
| close / detach | time, PID, plus window for detach |

The desktop reads existing telemetry snapshots. CPU is in basis points of whole-machine capacity. The first sample can include pre-play activity. Samples can skip publisher generations. DEV-MEM and DEV-RESOURCES are separate kernel counters. Do not equate their shared totals with sys. The injected boot allocation rollback check precedes the desktop and is excluded from playback failures.
