# BOOT-SPLASH-01: Early Native Boot Splash and On-Demand Boot Menu

## Existing boot flow and limitations

The release image is built from `limine.conf`; `limine.cfg` is a legacy-format
copy and is not consumed by `tools/make_hybrid_iso.sh`. The active Limine entry
is the single deterministic `/SunlightOS` entry, with `KASLR` disabled and the
kernel loaded from `boot():/boot/sunlight-kernel.elf`.

Limine v8 hands the kernel a framebuffer, HHDM, memory map, executable address,
ACPI and other responses. `_start` disables interrupts, initializes serial and
CPU features, then constructs `sunlight_tui::SplashScreen` directly from the
first Limine framebuffer. The splash requires no heap, PMM, userspace service,
GPU driver, or second display initialization. It is now constructed before the
serial-only Limine diagnostics, so it is the first visual operation after the
kernel entry setup. PMM, VMM, ACPI, IDT, heap, input, IPC, and service stages
update the same splash with real stage labels and progress values.

The Limine framebuffer remains the boot framebuffer throughout early kernel
startup. Later framebuffer mappings and display services consume that same
Limine-provided buffer. Panic rendering independently uses the immutable Limine
response, so early boot failures retain a readable framebuffer fallback.

There is no alternate or recovery Limine menu entry in the active configuration;
the menu currently exposes only `/SunlightOS`. Existing fallbacks are the
serial boot diagnostics, the framebuffer panic renderer, and the development
VM's generation recovery path (`./tools/vm/dev.sh recover`). These paths remain
unchanged.

## Limine configuration

`limine.conf` now contains:

```text
timeout: 2
quiet: yes
default_entry: 1
```

The vendored Limine `CONFIG.md` and `menu.c` were checked directly. In this
version:

- `quiet: yes` suppresses normal Limine screen output while retaining panics and
  important warnings.
- `timeout: 2` keeps a two-second early input window. A zero timeout boots
  immediately and cannot expose the menu; `no` disables automatic boot.
- There is no `terse` option in the vendored Limine v8 configuration parser.
- Any key pressed during the timeout aborts quiet autoboot and opens the real
  Limine menu. `Esc` is the documented conventional shortcut for this project,
  but Limine intentionally accepts any key and does not provide a config-only
  way to restrict it to Esc.
- `default_entry: 1` keeps the existing SunlightOS entry deterministic.

No boot entries, kernel command lines, recovery paths, or Limine sources were
changed. The actual menu remains Limine's menu; no kernel-side replacement was
added.

## Native splash initialization and framebuffer lifecycle

The existing `sunlight_tui::SplashScreen` implementation is reused unchanged
for rendering. Kernel `_start` obtains the first `FramebufferResponse`, passes
its address, width, height, and pitch to `SplashScreen::init`, and immediately
renders the Sunlight branding. Subsequent calls only update the existing screen
with actual initialization stages; they do not reinitialize the framebuffer.

The splash is independent of PMM, VMM, userspace, and GPU services. Once the
normal display stack takes ownership, the splash main area is cleared through
the existing handoff path. Panic rendering bypasses console locks and paints
directly through the Limine framebuffer response.

## Keyboard behavior

The early boot-menu shortcut is handled by Limine before the kernel starts.
Press `Esc` during the two-second timeout to reveal the existing menu; any key
also works because that is Limine's supported behavior. If no key is pressed,
Limine boots entry 1 automatically. Kernel `BootKeys` handling is unrelated: it
only toggles the native splash log view after the kernel has entered and cannot
replace the Limine menu.

## Qualification

| Scenario | Result |
| --- | --- |
| Configuration audit against vendored Limine v8 | PASS (source and `CONFIG.md` agree) |
| Normal boot with no input | PASS in disposable ISO/QEMU: packaged config booted directly to the native splash; installed VM remains on the pre-change config |
| `Esc` boot-menu invocation | NOT RUN: QMP pre-OS injection was not reliable enough to claim a menu pass |
| Select default entry | PASS in disposable ISO/QEMU: entry 1 autobooted; persistent VM config remains old |
| Select alternative existing entry | NOT APPLICABLE (only one active entry exists) |
| Earliest supported splash stage | PASS by source inspection and deployed VM capture; splash is first visual kernel operation |
| Limine textual output hidden in normal boot | PASS in disposable ISO/QEMU serial capture and by vendored source/config semantics; installed VM config remains old |
| Framebuffer flicker/reset check | PARTIAL: one deployed VM capture showed the splash without a reset; repeated visual capture pending |
| Panic/recovery diagnostics | Preserved by unchanged panic and recovery paths; runtime check pending |
| Repeated cold boots | PARTIAL: two stop/start cycles reached generation 48 and passed `dev.sh verify` |
| Installed native VM qualification | PARTIAL: kernel/resource payload generation 48 is installed and verified; Limine config requires an installer-image update |

The kernel portion was built and deployed through the existing
`./tools/vm/dev.sh` workflow as generation 48; expected and installed kernel and
resource hashes match, and the guest reached the native splash. The independent
deploy path deliberately does not replace `boot/limine/limine.conf`, so the
installed VM still has the old `timeout: 0` configuration. Full Limine runtime
qualification was partially checked in a disposable ISO/QEMU boot: the packaged
config was extracted and matched, Limine text was absent before kernel output,
and the native splash was visible. Menu invocation still needs a physical or
firmware-level key test; the QMP injection used here did not establish it.
Installing that config into the persistent VM would require an installer-image
update/reinstall, which was not done to preserve the installed development VM.

## Status

Future images built from the changed repository configuration start with the
native Sunlight splash after a quiet two-second Limine input window. Limine's
normal textual output is suppressed by configuration semantics. The early menu
shortcut is supported as `Esc` (with Limine's documented any-key behavior).
Native VM qualification is partial: the changed kernel is verified in the
installed VM, while the changed Limine config remains uninstalled.
