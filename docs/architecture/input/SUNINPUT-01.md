# SUNINPUT-01 · Native keyboard input

## Ownership and audit

The kernel's x86_64 IRQ1 handler puts bytes in the existing FIFO. Its test
injection path and a virtual PS/2 keyboard enter through the same Set 1
decoder. There is no separate guest geometry detector. The USB mouse
service already owns xHCI boot keyboards and maps HID usages to the same
positions. It now includes JIS Ro, Kana, Yen, Henkan and Muhenkan. The
keyboard service authenticates USB snapshots, rejects stale generations,
merges physical ownership and maintains the existing USB repeat timer and
LED response. Only this service reads the PS/2 FIFO. No new daemon,
kernel keymap, syscall, font, shaping engine or bidi implementation is needed.

Previously sunlight-kbd converted Set 1 to US ASCII, then sent a physical
word and a second IPC for a printable scalar. Local TTY consumed ASCII.
Display dispatched the two calls independently, allowing a focus change
between them. Terminal's local footer already accepted UTF-8, but the
foreground PTY writer dropped non-ASCII. Terminal control-letter and VT
escape tables, TTY Ctrl commands, Vortex hotkeys, Editor shortcuts and
Wayland keysyms were also inspected. These are command encoders. They
must not produce a second printable character.

The new driver sends one physical make or break. TTY verifies the keyboard
service badge, consumes session chords and routes the physical word to
exactly one owner. TTY translates only on the local VT. Display checks the
TTY badge, chooses its session or protected keyboard and queues raw and
committed events in the same dispatch. Existing modal, overlay, switcher,
lock and window-owner checks remain authoritative. The previous trusted
commit format is still understood. A physical word cannot be a text commit.

The native toolkit continues to deliver Event::KeyPress and Event::Key.
Printable ASCII in a separate-text packet is only a compatibility hint.
Default widget handling suppresses a keypad digit's navigation alias.
Opted-in physical clients still see the position. Text Editor, dialogd and
Control Panel use the existing Unicode and editing paths. Terminal writes
one UTF-8 sequence per scalar to foreground PTYs and retains the Enter to CR
rule. Local TTY tracks UTF-8 boundaries for previous, next, backspace and
forward delete. SSH input, existing PTY byte streams and Wayland compositor
keymaps never enter this translator. The hosted Wayland backend keeps
using the compositor-provided XKB state.

## Wire and configuration

The normalized position uses the existing Set 1-compatible namespace,
independent of language. Bit 57 distinguishes extended keys. In addition
to the established down byte, Shift/Ctrl/Alt/Super bits, separate-text
flag (56) and preedit flag (58), bits 59–62 mean repeat, AltGr, untranslated
physical input and device-state reset respectively. Bit 63 tags one
Unicode scalar. Right Alt becomes AltGr on level-three maps. Control
letters use US physical positions even on non-Latin maps. Existing
Ctrl+Shift+U hex entry remains available. No key contents are written by
the new input code. Terminal tracing counts bytes without dumping content.

Use the sunlight-kbd library with feature `settings` for account settings.
`layout::MODELS` lists Generic, ANSI, ISO and JIS. Set `Keyboard.model`
explicitly. Generic accepts the superset. Geometry restricts lookup of
additional positions and never removes a hardware event. It does not
infer a Japanese language or start an IME. `Keyboard::layouts`, `active`,
`select`, `leds`, `preferences` and `configure` provide non-secret
configuration and inspection. Super+Space cycles and Super+Shift+Space
cycles backward on the authenticated seat. A held switch key advances
only once. The sequence is US QWERTY, UK, German QWERTZ, French AZERTY,
Persian, Arabic, Russian, US Dvorak, US Colemak and optional custom.

The trusted owner obtains UID from the login result. The ordinary and
feature-gated desktop activation now carry session ID, generation and UID.
Display retains its map across VT handoff and resets on account session
replacement or retirement. Login, lock and graphical UAC use a separate
US-only keyboard. Focus changes reset preedit, held state and repeat
ownership. USB detach releases USB-owned keys and cancels preedit.
Software locks are local to the seat. The driver reports physical LEDs
separately, so they may differ after switching seats.

For future settings clients, load the authenticated user's keyboard,
change model, select by ID and save. KV authenticates callers and enforces
the account namespace. `account:<uid>:input:preferences` is six bytes
(version 1, model ordinal, layout ordinal, repeat enabled 0/1, minimum
repeat interval as little-endian u16 milliseconds). Zero preserves source
cadence. This filters typematic input and cannot accelerate the PS/2
controller or the USB 500 ms initial delay and 33 ms cadence. Selection
is live and saving is best effort. External edits are read at next login.
`install_for_account` validates and writes a single custom slot to
`account:<uid>:input:map`. `install` updates an in-memory instance.
A second session cannot redirect live input by naming a UID or a window.

## Layout source and format

The host exporter in services/sunlight-kbd/layouts uses the
[libxkbcommon keymap compiler](https://xkbcommon.org/doc/current/) 1.13.3
with xkeyboard-config 2.49, evdev rules, pc105 model, no options and an
explicit system include path. Run `./services/sunlight-kbd/layouts/regenerate.sh`
then inspect the binary diff. IDs us, gb, de, fr, ir, ara, ru use default
variants. The ir symbols describe ISIRI 9147 with upstream extensions.
Dvorak and Colemak use the corresponding us variants. The exporter
samples keysyms as Unicode with Shift, Mod5 and Lock masks so that Caps
semantics are data, including non-Latin letters. Upstream data notices are
retained in layouts/COPYING. The host library uses MIT/X11-family licenses
and is not linked into the guest. The inspected Linux shared object needs
libc, occupies 387240 bytes on disk and uses a 3.9 MiB installed XKB tree.
Direct integration into the freestanding Rust services would require a C
runtime, map source access and state/compiler allocation. Native cross
compilation of that library was not attempted. Its full state machine,
Compose and key types are richer than this bounded table lookup.

SKM1 is exactly 1229 bytes. The four magic bytes precede a 0/1 right-Alt
level-three flag. Each of 51 positions has eight 24-bit little-endian
scalars indexed by Shift + 2×AltGr + 4×Caps. Zero means no commit.
Positions in hexadecimal are 02–0d, 10–1b, 1e–29, 2b–35, 39, 56, 73,
7d. Wrong length, version, flag, surrogate, out-of-range scalar or
nonzero control invalidates the entire map. The nine tables total 11061
bytes per linked full translator. Custom files require no kernel rebuild.

Unsupported cases include general XKB actions, geometry-specific firmware
remaps, Compose, IMEs, multiple-scalar outputs, dead-key sequences including
German acute/grave/circumflex and French circumflex/diaeresis, and
Colemak's Caps-to-Backspace action. Dead keysyms without a scalar leave
only the physical event. The existing Pause prefix is consumed without
synthesizing Ctrl or Num Lock. Local TTY byte storage does not add glyph
coverage or bidi rendering to the console. Terminal grid rendering is
independent of footer editing.

## Desktop integration

Normal event poll word 3 reserves its upper 32 bits for the little-endian,
zero-padded ASCII layout label of an active, unisolated desktop. The additive
default App::keyboard_layout_changed callback lets Vortex show the label
beside its clock. Existing applications need no new handler. The local TTY
has its own label. Password surfaces show US. The first native pass exposed
missing glyphs in the Terminal prompt and picker. Generation 2 uses the
existing Sun Font advanced widget path for those fields and settings search.
There is no change to Editor document layout or to the shaping algorithm.

## Qualification on 2026-12-29

**Partial.** See [machine-readable results](SUNINPUT-01-results.json) for
both payload identities, measurements, tests and open issues. Only the new
KVM guest on loopback port 22291 was installed, booted and deployed for
these tests. Its directory is ~/.local/share/sunlightos/suninput-01-20261229
and its private evidence subdirectory holds captures and logs. A build
started earlier for the recovery guest was cancelled before deployment.
That invalidated its host staging receipt. No previous guest was booted or
reinstalled.

These are unedited 1280×720 native scene captures from generation 2.
QMP sendkey generated synthetic keyboard events through emulated devices.
No clipboard injection or assignment supplied the test string. Start with
US and type Hello, switch twice with Super+Space to DE, type Grüße using
physical left bracket and minus for ü and ß, then Right Alt+Q for @.
Switch once per language for français, سلام دنیا, مرحبا and Привет.
The application stays open. Use Super+Shift+Space to go back.

![Text Editor after live layout changes](SUNINPUT-01-editor.png)

![Terminal prompt after the same key sequence](SUNINPUT-01-terminal.png)

![Ctrl+F in Control Panel with Persian input](SUNINPUT-01-panel.png)

![Ctrl+S in Editor followed by Persian filename entry](SUNINPUT-01-dialog.png)

On generation 1, append a second line with mixed English and Persian.
Select the last four Persian letters with Shift+Left, copy, move to End,
type a space and paste. Backspace, Left and Delete removed that temporary
copy. Ctrl+S opened Save. The picker required a second confirmation for a
new ASCII filename because it could not check for an existing file.
Interactive SSH showed the saved text. After shutdown the Home file
Documents/suninput.txt matched the following 96 UTF-8 bytes with one LF
between lines and no final LF.

```text
Hello Grüße @ français سلام دنیا مرحبا Привет
SunlightOS سلام دنیا
```

The guest accepted keyboard login, Super+L, lock authentication in US and
restored DE on unlock. On generation 2 Ctrl+F1 opened login, a separate
TTY login and two layout switches produced zy@ from Y, Z and AltGr+Q.
Ctrl+F2 returned to a US desktop where Y produced y. TTY exit returned to
login. Alt+F4 closed Editor, Terminal and Control Panel with exit code 0
and process reaping. USB admission and detach appeared twice in serial.
An unexpected workspace change followed the first detach. A second
USB attach, typing and PS/2 fallback produced the expected ps2usbps2.
This leaves the first transition unexplained.

Generation 2 passed dev.sh verify before and after the application tests.
The login Shutdown action and ACPI failed with VFS errno 16, including
after application and session settlement. SSH public-key access failed
after shutdown began. The VM remains running at login. There was no forced
stop, live disk readback or reinstall. The second save lacks independent
byte verification. Preserve this state for storage diagnosis.

## Measurements and scope

Run cargo test with --target x86_64-unknown-linux-gnu for the packages
listed in the results. For the timing sample add --lib --release -p
sunlight-kbd measure_translation -- --ignored --nocapture. On an i7-1260P,
one million normalized Persian make/commit/break pairs took 39.75 ms
and one million in-memory selections took 3.67 ms. No polling or heap
allocation is required by lookup. Persistence uses existing KV shared
memory on changes. Build export.c with -O2 -DBENCHMARK_XKB -lxkbcommon
and run it with arguments ir and an empty variant. The full XKB state
update and lookup took 93.77 ms CPU for a million pairs. Its process
peaked at 2452 KiB including compiler and libraries. These different
operations and clocks provide context only. A Rust state occupies 1320
bytes excluding static maps. Neither microbenchmark includes display
or KV IPC.

A single local TTY key was visible in a capture completed within 58 ms
of starting the host QMP command, including tool and screenshot costs.
A desktop Run capture still lacked the next key at the first sample
(290 ms command round trip), then showed it later. No desktop latency
percentile is established. Idle desktop QEMU used 106 ticks at 100 Hz
in 5.007 seconds, about 21.2% of one host core and 681152 KiB RSS for
the entire VM. No isolated idle CPU delta was measured.

GNU size text-column differences against pre-existing release outputs
are estimates because the cache was not a controlled baseline. The
keyboard driver shrank by 1978 bytes, Display grew by 20984, TTY by
23384 and USB by 176. Enabling existing advanced rendering in the Alpha
Terminal increased its text column by 1153272 bytes between generations.
No extra always-running service was installed.

All nine maps regenerated byte-for-byte. Hosted tests cover both sides of
modifier release, lock states, keypad/navigation, model restrictions,
invalid maps, scalar output, session separation, repeat filtering and
account ACLs. The Vortex sidebar telemetry assertion failed in the
combined run and in isolation. Its source is unchanged. The graphical
UAC path was compiled and covered by hosted Display tests only. Physical
hardware, a live Wayland compositor, different concurrent native users,
custom account installation, persistence across reboot and a full
shortcut matrix remain unqualified. The RTL check was visual plus
logical-byte comparison, with no new shaping tests or conformance claim.


### SUNINPUT-02 read-only shutdown follow-up

The preserved guest at `~/.local/share/sunlightos/suninput-01-20261229` was still running when inspected. The SSH identity configured for port 22291 was rejected, so no additional live guest inspection was possible. No signal was sent to QEMU and no guest or disk state was changed. The captured settlement trace reports zero open descriptions and references, zero pending blocks, no transport work, zero mapping users, no pending flush, and no retained data. It reports two committed active storage leases (parents 1 and 2) and errno 16. The 20 KiB retained-DMA figure comes from the kernel inventory's fixed estimate and does not prove outstanding DMA. The logs do not name the lease owners or show which attachment settlement operation refused. A matched pre-SUNINPUT-01 shutdown trace was not available. The root cause therefore remains unresolved; no VFS or synchronization behavior was changed.

The sidebar telemetry assertion `telemetry_missing_before_first_sample_is_unavailable` remains a pre-existing isolated failure from SUNINPUT-01. The unexpected workspace change after the first USB detach also remains unexplained.
