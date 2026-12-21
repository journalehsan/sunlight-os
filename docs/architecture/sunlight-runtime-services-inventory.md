# SunlightOS runtime service inventory

The [native guest tree](../../target/fs-hierarchy-02/current-runtime-tree.txt), [seed file index](../../target/fs-hierarchy-02/seed-file-inventory.json), [executable-mode join](../../target/fs-hierarchy-02/seed-executable-mode.json), and [resolver index](../../target/fs-hierarchy-02/resolver-inventory.json) cover distinct installation contracts. A marker can have execute mode while the ELF lives in another artifact. A resolver path can launch with no inode. The indexes retain exact spellings, artifacts, and feature guards. Phase letters refer to the [dependency audit](sunlight-fs-hierarchy-02.md).

**Direct** means kernel boot maps ELF bytes without pathname lookup. **Embedded** means exact absolute path selects linked image bytes through the current spawn interface. The seed is embedded or supplied via SUNRES01, independently of the resolver. **File** means an actual payload reached through VFS and its loader policy. Unless a row identifies a filesystem object, the identified runtime state is in process memory, IPC, SHM or device mappings and there is no identified durable file. For entries marked **libexec**, the proposed destination is /usr/libexec/sunlight/ plus the current basename. Proposed paths are conditional on transport and authority parity.

## Kernel boot and init

| Phase and authority | Current entry → source artifact | Dependencies and authority | Configuration, runtime and persistent data | Restart and destination |
| --- | --- | --- | --- | --- |
| A, kernel PID 1 | No inode, init → sunlight-init, Direct | Original bootstrap/spawn grant, nameserver and VFS root handshake | Registry in RAM, Limine boot options and fstab through StorageCtl | Boot instance, retain direct image |
| A/B, kernel PID 3 | No inode, vfs_server → sunlight-vfs-server, Direct | Root namespace, boot provenance, delegated requester credentials, scoped mount/block leases and kernel transport | Embedded or module seed, tmpfs root, protected FAT /boot, optional trusted /state and admitted mounts | Boot instance, retain direct image |
| A/E, kernel PID 4 | No inode, tty_server → sunlight-tty-server, Direct | Boot framebuffer and trusted TTY role, tty endpoint, input/UAC/session handoff | Login background, TTY rings, session/tab state | Boot instance, retain direct image |
| B, init | /bin/storagectl → storagectl, Embedded and seed marker | Root readiness, storage registry, protected FAT publication and root embedded StorageAdmin classification | /etc/fstab, boot mount options, mount incarnations | Waited one-shot, keep boot spelling |
| C, init | /sbin/timer_server → sunlight-timer-server, Embedded | Kernel timer/notification interface, time endpoint, exact root path gets initial nice | In-memory timers | One init pass, retain |
| C, init | /sbin/sunlight-kbd → sunlight-kbd | PS/2 IRQ/raw events, tty/deviced, authenticated USB snapshots, embedded keyboard identity | Keys/modifiers in memory | One pass, input group libexec |
| C, init | /sbin/sunlight-mouse → sunlight-mouse | AUX raw events, tty/display/deviced and optional niced, embedded AUX identity | Pointer state in memory | One pass, input group libexec |
| C, init | /sbin/sunlight-usb-mouse → sunlight-usb-mouse | xHCI PCI/MMIO/DMA and controller reservation against USB storage, keyboard/deviced/tty, embedded USB identity | Controller and HID snapshots in memory | One pass, input group libexec |
| C, init | /sbin/sunlight-swapd → sunlight-swapd | Exact swap-admin provenance, kernel pool interface | Compiled policy and kernel zram state | One pass, retain |
| C, init | /sbin/deviced → deviced | Kernel inventory, deviced endpoint and authenticated publishers | Event queue and device registry in RAM | One pass, libexec |
| C, init | /sbin/sunlightd → sunlightd | Exact init/path manager grant, active generation, tracked spawn, sunlightd registration | Built-in units, /state/sunlightd/enabled-services and staged .tmp, supervision and /var/log/<unit>.log | Bounded restart after exact reap, retain |
| C, init | /sbin/networkd → networkd | deviced/net/resolved, network discovery provenance, DHCP/configuration | Interface, DHCP and route state in memory | One pass, network group libexec |
| C, init | /sbin/resolved → resolved | resolved IPC, networkd configuration and net clients | Resolver memory state, /etc/resolv.conf and /etc/hosts are separate system/client inputs | One pass, network group libexec |
| C, init | /sbin/powerd → powerd | ACPI power and profile interface, powerd endpoint | Active profile and readings in memory | One pass, libexec |
| C, init | /sbin/thermald → thermald | Kernel thermal interface, powerd dependency and thermald endpoint | Cooling profile and samples in memory | One pass, libexec |
| C/E, init | /sbin/audiod → audiod | Hardware PCI/MMIO/DMA, ES1371/HDA, audiod and audiod.capture | Mixer, buffer and capture grants in memory, app-owned media and recordings | One pass, libexec |
| C/E, init | /sbin/sunlight-display → sunlight-display (native std) | Exact display role, compositor and framebuffer/GPU authority, input, display_server, optional GPU compositor | Window/input/lock state and shared graphics | One pass, desktop group libexec |
| C/E, init | /sbin/mezzo → mezzo | Exact lock role, display_server, sunlightd, UAC/presenter | Lock and presentation bindings | One pass, desktop group libexec |
| C, init | /sbin/pty_server → pty_server | pty, trusted caller resolution, kernel rings, authenticated tabs and entropy | Ring owners and generations | One pass, libexec after console/terminal parity |
| C, init | /sbin/net_server → net_server | net, kernel frame transport, smoltcp, deviced/networkd/resolved and VFS | Interfaces and connections in RAM | One pass, network group libexec |

All sixteen init list rows use Embedded lookup and bootstrap launch authority without individual sunlightd unit-declared lookup masks. Root, hardware and exact-image checks still apply. The four /sbin seed inodes in the audited image are sunlight-account-broker, sunlight-docserv, sunlight-sm and sunlight-thumbd. Other /sbin spellings above belong to the resolver. The /usr/sbin twins in the resolver index carry no inode unless independently installed. [Boot](../../kernel/src/main.rs) · [Init](../../services/init/src/main.rs) · [Resolver and provenance](../../kernel/src/process/spawn.rs).

## sunlightd units

D units use Embedded lookup, structured spawn IPC, built-in ExecStart and root UID/GID. Declared capability classes restrict IPC lookups. Exact image provenance and operation-specific authorization still apply. Journal paths use /var/log/<unit>.log on the ordinary tmpfs root. Destination is **libexec** for each daemon except the explicitly retained viewer and diagnostic paths.

| Current entry → artifact | Dependencies and IPC | Declared capability classes | Configuration and state | Restart/activation |
| --- | --- | --- | --- | --- |
| /sbin/solar → solar | After net_server, solar, network, VFS and optional KV | network, vfs, kv-store, logging | /srv/http document root, backing follows mount | On failure 3 s, disabled |
| /sbin/timezone_service → timezone_service | tz, VFS and clock | time-sync, vfs, service-lifecycle, logging | /etc/localtime, /etc/zoneinfo and shared zones CSV | On failure 3 s |
| /sbin/timed → timed | After timezone_service, timed, clock, net and random | time-sync, network, vfs, secure-random, service-lifecycle, logging | /etc/sunlight/ntp.conf, samples in RAM | On failure 3 s |
| /sbin/niced → niced | niced, scheduler interface | service-lifecycle, scheduler-control, logging | Compiled protected-role policy | On failure 3 s |
| /sbin/gcd → gcd | GC control clients and scheduler interface | scheduler-control, logging | GC lifecycle and counters in RAM | On failure 3 s |
| /sbin/uac_service → uac_service | uac, credential checks and trusted broker identity | authentication, session-identity, vfs, logging | /etc/{passwd,group,shadow}, /state/sunlight-uac is a reserved seed directory | On failure 3 s |
| /sbin/sunlight-sessiond → sunlight-sessiond | After display and UAC, requires UAC, session-bound child launch | logging, spawn-user, session-lock, vfs | /etc/sunlight/sessions/sunlight-desktop.toml, session.toml, release-generation, /root/.config/sunlight/session-profile.v1.*. /var/lib/sunlight-sessiond is a seed directory | On failure 1 s |
| /sbin/sunlight-sm → sunlight-sm | After/requires UAC, sm, authenticated VFS and block broker | logging plus trusted identity and scoped block grants | Whitelists private /var/lib/sunlight* paths, clients own returned files | On failure 3 s |
| /sbin/sunlight-kv → sunlight-kv | Legacy after/requires SM, persistent variant drops edge and relies on authenticated VFS | Legacy storage-admin and logging, persistent logging, embedded UID 0 KV credential role | /var/lib/sunlight/kv.store and /var/lib/sunlight-kv/broker.store legacy, /state/sunlight-kv persistent | On failure 3 s |
| /sbin/sunlight-clipd → sunlight-clipd | Session-bound callers and lock policy, exact credential role | logging | Clipboard payloads/subscriptions in memory | On failure 3 s |
| /sbin/wiseowl-memoryd → wiseowl-memoryd | After/wants KV and MemoryDB | kv-store, logging, wiseowl-memorydb | /state/wiseowl-memoryd spill and generation | On failure 5 s |
| /sbin/wiseowl-memorydb → wiseowl-memorydb | After VFS and random, requires random, wiseowl.memorydb.v1 | logging, secure-random, scoped VFS state authorization separately required | /tmp/wiseowl-memorydb-boot-epoch, /state/wiseowl-memorydb identity, WAL, segments, index | On failure 1 s, durable start subject to storage readiness |
| /sbin/wiseowl-indexd → wiseowl-indexd | After VFS/MemoryDB, wants MemoryDB | logging, vfs, wiseowl-memorydb | /state/wiseowl-indexd documents, prepared and committed index | On failure 1 s |
| /sbin/wiseowl-braind → wiseowl-braind | After VFS/MemoryDB, wants KV/MemoryDB/index, embedded brain/console role | logging, kv-store, user-session, wiseowl-memorydb | /etc/{hostname,locale.conf,passwd}, release-generation, /state/wiseowl-braind | On failure 2 s |
| /sbin/sunlight-dialogd → sunlight-dialogd (native std) | After display, dialog clients | logging, user-session | In-memory requests/windows | On failure 3 s |
| /bin/vortex-lock-presenter → sunlight-vortex-shell | After/requires UAC, Mezzo requests start, display validates lock slot, special entry mode | authentication, display, session-lock, logging, vfs, time-sync, kv-store | Lock challenge, shared login resources | No restart, disabled, move with Mezzo and Vortex validation |
| /sbin/rand_service → rand_service | rand, kernel entropy interface | logging | Generator/service state in RAM | On failure 3 s |
| /sbin/sunlight-account-broker → sunlight-account-broker | Requires TLS/random, KV caller/namespace and user-session role | network, secure-random, user-session, logging | Private broker.store via KV in trusted /state or legacy /var/lib/sunlight-kv | On failure 3 s |
| /sbin/sunlight-tls → sunlight-tls | Requires KV/random/net, after networkd/resolved, trusted service identity | network, kv-store, secure-random, time-sync, logging | Certificate/KV configuration and private state under /state/sunlight-tls or storage-broker TLS namespace when provisioned | On failure 3 s |
| /sbin/secret_store_test → secret_store_test | After/requires random, host-key interface | host-key-admin, secure-random, logging | Test records through host-key store, disposable media | One-shot disabled, retain development spelling |
| /sbin/sunlight-gpu-comp → sunlight-gpu-comp | GPU compositor endpoint, display/SHM and GPU role | logging, separate compositor identity | Device/SHM surfaces | Always 3 s, compositor gate/attachment distinct |
| /sbin/sunlight-thumbd → sunlight-thumbd | thumbd, Files and sample pictures | logging | In-memory jobs/cache, shared sample pictures | No restart, disabled |
| /sbin/sunlight-docserv → sunlight-docserv | After VFS, docview IPC, native or Helios build, optional gs | logging, user-session | User documents, in-memory jobs, /tmp test fixtures | On failure 1 s in document unit gate |
| /bin/sunlight-docview → sunlight-docview | After docserv in document UI gate, display/session | logging, user-session in gate | User-selected document, app scope | No restart in gate, retain desktop spelling |
| /sbin/block-probe and /sbin/block-denied → block-probe | After SM, positive instance requires SM, exact tracked manager role | block-read vs logging control | Test lease and media | One-shot feature gate, retain development spellings |

The seed includes /etc/sunlight/services/timezone.service. The audited load_units function constructs compiled definitions. A seed file by itself does not establish a live override. [Compiled units and restart logic](../../services/sunlightd/src/main.rs) · [Earlier ownership census](../services/sunlightd-d35-boot-ownership.md).

## Session, application helpers and compatibility

| Current entry → artifact | Authority and dependencies | Configuration, state and lifetime | Proposed destination |
| --- | --- | --- | --- |
| /bin/sunlight-vortex-shell and /usr/bin twin → sunlight-vortex-shell | E, sessiond Embedded, exact child provenance and session epoch, display/TTY, UAC, app registry | Desktop profile, /etc/{hostname,locale.conf,passwd}, wallpaper/icons, user Desktop and Trash, bounded essential component restart | libexec after transport/session parity |
| /bin/wayland → wayland | E/F, sessiond optional Embedded child, session-bound UID/identity and display, optional Helios bridge | Private /run/user/<uid> socket, session lifetime and withdrawal | libexec with socket ABI preserved |
| /bin/sshl, /bin/sshlN, /bin/sh, /bin/ssh → sshl | E, native shell or authenticated TTY/Terminal tab, numbered path grammar selects TTY routing | Shell environment, home/history, TTY/PTY rings, tab/session lifetime | Keep existing shell and numbered path family |
| /bin/sunlight-runner and /usr/bin twin → sunlight-runner | E, display shortcut and app launch, inherits signed-in context, registry then command fallback | Launcher state, one invocation/window | libexec candidate, preserve explicit launch compatibility |
| /bin/emoji-picker and /bin/sunlight-clipman with /usr/bin resolver twins → matching artifacts | E, display or Vortex shortcut, session/display and clipboard authority | UI, clipboard data and font assets, on demand, exit on close | Group shortcut consumers before moving internal spellings, preserve catalog launch |
| /bin/sun-exec, /bin/sun-open and /usr/bin twins → matching artifacts | E/F, public command and app integration, native/Helios launch or file association with caller/session rights | User paths and catalog/association state, one-shot | Public /usr/bin and compatibility, app-private helpers may use /usr/libexec |
| /bin/gs and /usr/bin/gs → DOCUMENT_GHOSTSCRIPT_ELF_BYTES | E/F, optional docserv worker, exact /bin/gs, document_postscript resolver guard | Render input, output and worker scratch, per invocation | libexec after native/Helios backend parity |
| /bin/su1 and /bin/su2 with /usr/bin resolver twins → su1 and su2 | E/F, session-profile/startup development fixtures, caller UID and session binding | Fixture profile and lifecycle, tests own relaunch | Development image, retain fixture names |
| /Applications/*/Program/* and /tests feature bundles → manifest and bundled payloads, File | F, app catalog and VFS loader, per-package native or Helios authorization, Chronos loads DOS files | Bundle resources, defaults, dependencies and licenses, user writes separate, app/window lifetime | Keep /Applications and bundle-relative layout, keep /tests gate-specific |

Terminal, Files, Edit, Control Panel, Chronos, Clip Manager, Wise Owl and Welcome are app clients. Keep their catalog-facing paths through daemon migration. The executable-mode index retains their rows and public utilities. The audit found build targets for install_sunlightos and sunlight-dialog but no ordinary installed entry through the resolver/seed join. An SSH configuration seed does not establish a boot SSH daemon. [Display launch](../../services/sunlight-display/src/main.rs) · [Session launch](../../services/sunlight-sessiond/src/main.rs) · [Document backend](../../sunlight-docserv/src/backends/ghostscript_backend.rs).

## Diagnostics and feature gates

| Current entry and artifact | Launch authority, capability, data and proposed placement |
| --- | --- |
| /bin/freezram, /bin/storage-unprivileged, cpufeat, sunbench, sunlight-api-lab, widget-gallery, sunlight-sunsay and optional native-fp-probe and sunjs | Embedded command or feature gate, inherits caller except exact diagnostic handling for freezram. Storage variant exercises restricted StorageCtl. Uses kernel counters or disposable fixture state. Retain public or gate spelling, omit gate-only artifacts from ordinary profile after consumer audit. |
| /bin/vfs-{lifecycle-parent,c1a-probe,d1b-caller,stat-caller} → vfs-stat-caller, /bin/helios-boot-io, block-probe pair, direct schedbench | Feature-gated init/kernel callers, VFS retained namespace, scoped block or direct boot authority. /tmp/vfs-pins and sacrificial /boot or /mnt resources where applicable. Gate owns lifetime, preserve the current paths in development. |
| /sbin/d1-*, /sbin/d2-*, /sbin/d3-* → sunlight-startup-fixture outputs, /sbin/comp-peer → comp-peer | Feature-gated manager or GPU gate. Test units set capabilities, restart/idle rules and dependencies. In-memory test lifecycle or fixture-owned scratch. Retain development names. |
| /bin/session-launch-probe, /tmp/session-race-probe, /bin/session-racer, /test/launch-bad-elf, /test/exec-r2 and indexed aliases | Feature-gated UAC/kernel launch, session-race-probe, malformed image or exec-r2.elf. Owning fixture enforces launch/session or grant policy. Ephemeral markers only. Retain gate-specific paths. |
| hello-linux, note, yazi, yazi-baseline, helios-probe, helios-probe-runtime, linux-* and Btop/Git/Qalculate and ELF test bundles | F, caller/catalog or feature gate, embedded Linux or file-backed ELF, kernel personality, admitted loader/DSOs and Linux virtual ABI. Home or test scratch according to caller. Keep app paths, Linux-visible ABI and bundle dependencies. |
| ChronosDosShell, ChronosFileLab, DosNavigator and SunlightMines under /Applications | F, Chronos session UI, emulated EXE/COM/BAT, bundle locales and resources. Preserve manifests, program-relative paths and existing emulator file policies. |

Profile membership and the rollout order are in the [architecture report](sunlight-fs-hierarchy-02.md).
