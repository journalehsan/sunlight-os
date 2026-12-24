# SUNLIGHT-DEVVM-02 — native development applications

Design before implementation: kernel/build.rs builds services/sunlight-tasks
in embedded-build and copies its static ELF to release. main.rs embeds it
directly, outside SUNRES01. RAMFS exposes a launch marker, not writable
executable bytes. Run resolves /bin/sunlight-tasks; sys_spawn obtains
the embedded slice (also /usr/bin alias), loads private ELF pages and
assigns ServiceInspect by path. Replacing a VFS file or using the non-root
SSH PTY cannot change this selection. Today it takes a kernel relink,
installed update and cold boot. Display detaches windows and the scheduler
reaps the process independently.

Use a single installation of an opt-in dev loader. Provide a bounded
host-owned read-only QEMU shared memory slot, outside the installed disk.
Only the manager holding the private VM lock publishes validated native
ELFs. Copy and hash a stable snapshot at normal spawn, only for explicitly
listed paths; retain the existing loader, credentials and capabilities.
Never patch live pages. Record the loaded digest with PID and correlate
with retirement. Keep one prior choice; invalidate across system changes.
No guest upload endpoint, SSH changes or service replacement.

## Installed workflow and evidence

Generation 5 installed once with dev.sh build, stop, deploy, start --headless,
verify. The installed generation 4 is now dev-previous. Final VM stopped.
Start with ./tools/vm/dev.sh start --headless and log in graphically.

~~~sh
./tools/vm/dev.sh build system-monitor
./tools/vm/dev.sh deploy system-monitor
./tools/vm/dev.sh version system-monitor
# Run sunlight-tasks via Super+R; close old instances normally (Alt+F4).
./tools/vm/dev.sh verify system-monitor
SUNLIGHT_ICON_VIEWER=1 ./tools/vm/dev.sh build system-monitor
./tools/vm/dev.sh deploy system-monitor
SUNLIGHT_ICON_PROVIDER=legacy ./tools/vm/dev.sh update system-monitor
./tools/vm/dev.sh rollback system-monitor
./tools/vm/dev.sh update system-monitor
~~~

Update builds and selects; relaunch separately. Rollback selects the other
validated bank or initial base. Compare version after reopening; verify
requires all live instances to equal the last build. Same-digest deploys
are no-ops. SHA-256 is the content identity. The manager validates the local
ELF, JSON and receipt in vm/dev against the installed recipe. This trusts
the private host account and build tree, not arbitrary packages. The ABI
guard covers IPC, libc Rust sources, linker script and toolchain pin;
use a full update for shared changes. No network transfer.

Only ssh_dev with SUNLIGHT_DEV_INPUTS compiles the hook. QEMU maps
apps.raw as ROM at PCI 00:1e.0, BAR2. Each 4 MiB bank reserves 128 bytes;
offset 32 contains DEVAPP01, ID, length and kernel/ELF hashes. Flush and
read back the inactive bank before switching byte zero. The guest copies
and checks before normal ELF loading. A racing torn copy fails closed.
The digest follows Alpha's deferred VFS publication to the PID. Verification
uses current boot serial publication and retirement, not a memory attestation;
assumes intact logs and trusted guest diagnostics. No exec replacement
tracking. New system recipes reset the window. Recovery without a matching
recipe uses embedded bytes. Additional apps need explicit path, build
recipe and bank registration; only Monitor is enabled.

[Results](sunlight-devvm-02-results.json). Viewer compiled sunlight-icons
and sunlight-tasks; legacy and forced warm rebuild compiled only the latter.
Cold means first viewer configuration with existing dependencies; no empty
cache measurement. DEVVM-01 changed build/deploy/desktop: 57.2/1.80/6.10–6.62 s.
Changed legacy build+activation 3.13 s; cached updates plus Run input and
wait took 2.44–2.75 s before verify. No separate transfer timer. No kernel,
resource rebuild, ISO, shutdown, reboot or desktop restart per application.

Observed mixed viewer/legacy PIDs, verify refusal, normal close, rollback
and relaunch. Ten alternating legacy/Tabler cycles verified one live PID
each, detach and reap. One SSH shell answered free before and after;
1 MB difference unresolved. No disk growth during cycles. Five negative
deploys left the entire window unchanged. Legacy persisted through reboot;
restored ordinary Tabler and verified post-desktop SSH and system hashes.
The final host receipt check was followed by another legacy/Tabler switch
and live verification. No crash injection or exhaustive feature testing.
Native captures under vm/logs/02-{ordinary,applications,processes,procs,svc,about}.ppm;
serial 02-before.log and 02-cycles.log. The initial default scanout
showed boot graphics; use QMP scene head 0. Initial compile exposed the
deferred publication path; corrected before installation.

Changes: AGENTS.md, tools/vm/dev.sh, tools/vm.py, kernel/build.rs,
kernel/src/{main.rs,dev_apps.rs,arch/x86_64/syscall.rs,ipc/vfs_registration/ordinary.rs}
and this report/results pair.
