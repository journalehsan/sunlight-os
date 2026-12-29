# Reproduction on the private audio guest

From the repository root, confirm the installation and staging identities before start. The normal VM directory must never be selected.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-helios-pulse-01" SUNLIGHT_DEV_SESSION_AUDIO=1
tools/vm/dev.sh status
tools/vm/dev.sh version
# For a diagnostic rebuild only
export SUNLIGHT_MEDIA_AUDIO_TRACE=1
tools/vm/dev.sh build
# After desktop logout and SSH exit
tools/vm/dev.sh stop
tools/vm/dev.sh status
tools/vm/dev.sh deploy
qemu-img snapshot -l "$SUNLIGHT_VM_DIR/dev/disk.qcow2"
tools/vm/dev.sh start --headless
tools/vm/dev.sh verify
tools/vm/dev.sh version
tools/vm/dev.sh ssh
```

Managed deploy verifies the old payload and creates a previous-generation snapshot before writing. Retain the old serial log and version receipt. Recover the previous installation only while stopped with the corresponding managed receipt. The Home volume is independent. A changed input guard requires a rebuild. Unset SUNLIGHT_MEDIA_AUDIO_TRACE to measure the ordinary configuration.

On the scene head log into Guest. Open Run with Super+R and enter melody-mina. Wait for the collection, tab four times, Down twice and Space. Wait for the album, Down twice and Space. Confirm The Dawn We Made. Keep Melody focused for the no-mixer case. Start an independent managed SSH PTY. Issue each command individually after the prompt returns. The PTY's Account session cannot see the graphical streams.

```sh
audioctl stress 2 1800
audioctl stress 1 420
audioctl stress 3 420
audioctl stress 7 420
audioctl exercise 48000 2 1 100
audioctl stress 2 42200
```

For the UI matrix repeat the short runs with speaker open, Sound visible and both visible. Use Tab then Space in the popup for the Sound deep link. M switches the panel view. Use desktop Run for producers that need to appear there. Child rates alternate 48000 stereo and 44100 mono. Each page contains 1024 source frames. Ensure the faster child has at least 42188 pages for 900 seconds of simultaneous playback. Check actual start, completion and failures of both children. The diagnostic PCM comparator excludes periods with non-fixture data.

Use the existing QMP helper for guest input and native capture. The managed mouse is relative. Verify the pointer over the speaker and the closed dark Control Panel background before running the historical crop check. Keep these coordinates specific to 1280×800. Stop if the crop ceases to discriminate. Run from a separate host shell with the same SUNLIGHT_VM_DIR.

```bash
set -euo pipefail
test "$SUNLIGHT_VM_DIR" = "$PWD/vm-helios-pulse-01"
tools/vm/dev.sh verify
d=$(mktemp -d "$PWD/target/audio03a/cycles.XXXXXX")
audio_qmp() { python3 tools/voice_recorder_qmp.py "$SUNLIGHT_VM_DIR/dev/qmp.sock" "$@"; }
for ((i=0; i<200; i++)); do
    audio_qmp button
    for ((attempt=0; attempt<12; attempt++)); do
        audio_qmp shot "$d/frame.png" scene
        sample=$(magick "$d/frame.png" -crop 180x30+625+144 +repage -format '%# %[fx:mean]' info:)
        echo "$i $attempt $sample" >>"$d/samples"
        if awk -v n="$i" -v v="${sample##* }" 'BEGIN{exit !(n%2 ? v<0.15 : v>0.17)}'; then
            echo "$i $sample" >>"$d/confirmed"
            break
        fi
        sleep 0.3
    done
    test "$attempt" -lt 12
done
```

Use serial DEV-MEM and DEV-RESOURCES for task and descriptor counts. Close each application normally. If ACPI refuses desktop settlement, list sessions with sunlight-sessionctl list and use sunlight-sessionctl logout on the confirmed test desktop ID. Verify stopped, exit SSH, then retry managed shutdown and confirm S5.

For generations 18 and 19 unset SUNLIGHT_MEDIA_AUDIO_TRACE and export
SUNLIGHT_AUDIO_MIXER_PREVIEW=1 before building. In the actual popup or
focused Sound mixer, F9 toggles a local light palette and F10 toggles
the Persian strings and direction. These preview shortcuts are absent
by default. They do not change the rest of the session or persist.
Switching a system language pack was unavailable on this installation.
Use the scene capture head, not a reconstruction of the widgets.

For regression reruns on the host use the workspace toolchain.

```sh
cargo test --offline --locked --target x86_64-unknown-linux-gnu --no-fail-fast -p sunlight-audiod -p sunlight-audio -p melody-mina -p sunlight-media -p sunlight-ipc -p sunlight-compat-linux --lib
cargo test --offline --locked --target x86_64-unknown-linux-gnu --no-fail-fast -p sunlight-control-panel -p sunlight-vortex-shell --features native-svg
cargo test --offline --locked --target x86_64-unknown-linux-gnu --no-fail-fast -p sunlight-pulse --features hosted
```

The last group needs permission for local Unix sockets. For the native
protocol check, use interactive managed SSH and the installed executables
in /home/user/Applications/Pulse17.sunapp/Program. Run pactl info,
pactl list short sinks, then paplay /home/user/Downloads/fixture.wav.
Check the release receipt in the serial log along with audioctl status.
