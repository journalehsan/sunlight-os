# SUNLIGHT-BOOT-LOGIN-ARCH-AUDIT

[Installed storage admission](BOOT-STORAGE-01.md) traces the later installed
candidate. The early TTY frame can appear before storage admission. Require
the root handshake, successful fstab child and a usable account session
before counting a successful installed boot.

Boot, login, TTY and desktop ownership in SunlightOS

**Source snapshot:** December 25, 2026, HEAD `2347715ad` plus the existing working-tree changes. Line references describe that checkout. This is a source audit of ordinary startup, not a boot trace, installed-image verification or historical reconstruction. No build or guest run was performed.

## 1. Executive summary

The amber splash runs in **Ring 0**. The login screen and full-screen tabbed TTY run in **Ring 3**, in the same persistent process: `tty_server`, PID 4. They share drawing code with the kernel but do not inherit its live splash object.

| Transition | What actually happens | Evidence |
| --- | --- | --- |
| Boot → Login | The kernel prepares userspace processes, finishes the splash and enters the scheduler. TTY draws a new login frame when scheduled. | [kernel/src/main.rs:1191](../../kernel/src/main.rs#L1191), [kernel/src/main.rs:2156](../../kernel/src/main.rs#L2156), [services/tty_server/src/main.rs:1454](../../services/tty_server/src/main.rs#L1454) |
| Login → TTY | The existing TTY process changes modes. Session Manager launches a separate authenticated SunShell. | [services/tty_server/src/main.rs:1765](../../services/tty_server/src/main.rs#L1765), [services/sunlight-sessiond/src/main.rs:860](../../services/sunlight-sessiond/src/main.rs#L860) |
| Login → Desktop | Session Manager starts Vortex Shell. TTY asks the already running Display service to activate the desktop. | [services/sunlight-sessiond/src/main.rs:569](../../services/sunlight-sessiond/src/main.rs#L569), [services/tty_server/src/main.rs:941](../../services/tty_server/src/main.rs#L941), [services/sunlight-display/src/main.rs:11861](../../services/sunlight-display/src/main.rs#L11861) |

Both choices use the same UAC authentication request, Session Manager and kernel Account session authority. The appropriate common boundary is **Ring 3 identity verification behind UAC, session establishment in sessiond, and credential enforcement in the kernel**. The two environments have different presentation and lifetime rules.

## 2. Boot-to-login execution timeline

```mermaid
flowchart TD
    L[Limine] --> K[Kernel _start]
    K --> F[Framebuffer and first splash]
    F --> B[Memory, interrupts, syscalls, SMP, capabilities and IPC]
    B --> P[Queue init, VFS and TTY]
    P --> C[Complete splash]
    C --> S[Scheduler and iretq]
    S --> I[init and nameserver]
    S --> V[vfs_server]
    S --> T[tty_server]
    T --> R[Render login frame]
    R --> N[Register tty endpoint]
    I --> A[Input services]
    I --> D[Display, Mezzo and PTY]
    I --> M[sunlightd]
    M --> U[UAC and sessiond]
    A --> N
    N --> H[Interactive login]
    U --> H
```

The branches show dependencies, not a guaranteed interleaving across CPUs.

1. **Bootloader.** Limine loads the kernel ELF. The linker selects `_start` ([limine.cfg:1](../../limine.cfg#L1), [kernel/src/arch/x86_64/linker.ld:2](../../kernel/src/arch/x86_64/linker.ld#L2), [kernel/src/main.rs:535](../../kernel/src/main.rs#L535)). Earlier firmware or bootloader graphics are outside this path.
2. **First Sunlight frame.** Before PMM or heap initialization, the kernel obtains the Limine framebuffer and passes its address, dimensions and pitch to `SplashScreen::init` in Debug mode ([kernel/src/main.rs:549](../../kernel/src/main.rs#L549)). The constructor creates a framebuffer and calls `redraw` before returning ([sunlight-tui/src/splash.rs:39](../../sunlight-tui/src/splash.rs#L39)). No service or compositor participates.
3. **Progress.** Kernel code updates a local object via `set_progress`, `set_status`, `log` and `redraw` ([sunlight-tui/src/splash.rs:71](../../sunlight-tui/src/splash.rs#L71), [sunlight-tui/src/splash.rs:169](../../sunlight-tui/src/splash.rs#L169)). The values are explicit milestones in permille, not measured elapsed time or service readiness.

| Milestone | Displayed progress | Kernel call site |
| --- | ---: | --- |
| PMM, VMM | 0–20% | [kernel/src/main.rs:583](../../kernel/src/main.rs#L583), [kernel/src/main.rs:652](../../kernel/src/main.rs#L652) |
| ACPI, interrupts, RTC, heap | 25–40% | [kernel/src/main.rs:662](../../kernel/src/main.rs#L662), [kernel/src/main.rs:699](../../kernel/src/main.rs#L699), [kernel/src/main.rs:716](../../kernel/src/main.rs#L716) |
| Syscalls, SMP, capability broker | 50–60% | [kernel/src/main.rs:881](../../kernel/src/main.rs#L881), [kernel/src/main.rs:896](../../kernel/src/main.rs#L896), [kernel/src/main.rs:953](../../kernel/src/main.rs#L953) |
| ELF loader, spawn endpoint, IPC, keyboard IRQ router | 70–75% | [kernel/src/main.rs:1019](../../kernel/src/main.rs#L1019), [kernel/src/main.rs:1036](../../kernel/src/main.rs#L1036) |
| Init and VFS | 80–90% | [kernel/src/main.rs:1047](../../kernel/src/main.rs#L1047), [kernel/src/main.rs:1149](../../kernel/src/main.rs#L1149) |
| TTY preparation and foundation complete | 95–100% | [kernel/src/main.rs:1187](../../kernel/src/main.rs#L1187), [kernel/src/main.rs:1396](../../kernel/src/main.rs#L1396), [kernel/src/main.rs:1891](../../kernel/src/main.rs#L1891) |

4. **Process preparation.** The kernel loads init first, followed by VFS and TTY. For TTY it sets `trusted_tty_session_service`, maps a user stack and framebuffer, passes four framebuffer arguments and queues the process ([kernel/src/main.rs:1195](../../kernel/src/main.rs#L1195), [kernel/src/main.rs:2793](../../kernel/src/main.rs#L2793)). Kernel creation and trusted status do not give the TTY code Ring 0 execution.
5. **Privilege transition.** The kernel draws the final splash, clears its main area and sets the login status ([kernel/src/main.rs:1891](../../kernel/src/main.rs#L1891)). `sched::enter_first_process` selects the first ready process, normally init on the bootstrap CPU, seeds other queues, releases secondary cores for scheduling and activates the address space ([kernel/src/sched/mod.rs:4997](../../kernel/src/sched/mod.rs#L4997)). `Process::init_context` prepares user CS 0x2B and RFLAGS 0x202 ([kernel/src/process/mod.rs:782](../../kernel/src/process/mod.rs#L782)). The actual CPU transition is the `iretq` in `iretq_to_context` ([kernel/src/sched/mod.rs:5052](../../kernel/src/sched/mod.rs#L5052), [kernel/src/sched/context.rs:7](../../kernel/src/sched/context.rs#L7)). Syscall setup and ELF loading alone do not enter Ring 3. This is not a direct call from the splash to login.
6. **First interactive surface.** TTY selects a surface, validates the layout, decodes the login background, constructs `LoginScreen` and renders if the framebuffer is usable. Only then does it create and register the `tty` endpoint ([services/tty_server/src/main.rs:1454](../../services/tty_server/src/main.rs#L1454), [services/tty_server/src/main.rs:1504](../../services/tty_server/src/main.rs#L1504)). First paint, input availability, UAC availability and successful session creation are separate milestones.

## 3. Ring 0 and Ring 3 responsibilities

| Area | Ring 0 | Ring 3 |
| --- | --- | --- |
| Startup | Boot splash, hardware and userspace bootstrap | Init, service startup and nameserver |
| Graphics | Framebuffer mapping and privileged GPU operations | TTY draws login and console; Display composites the desktop |
| Input | Interrupts and raw event transport | Keyboard and mouse decoding, TTY routing, Display focus |
| Authentication | Grant issuance and validation | TTY collects credentials; UAC verifies them |
| Sessions | Account session IDs, epochs, enforcement and process credentials | Session Manager creates and supervises sessions; Mezzo manages locks |
| Terminals | Per-tab I/O rings and process association | TTY manages tabs, drawing and editing; SunShell executes commands |
| Desktop | Authorized process creation | Vortex launches applications; Display owns presentation |

## 4. Process and service topology

All process rows below except the kernel run in Ring 3. Creator means the component requesting launch; the kernel publishes the process. Startup services are intended to remain available across login.

| Component and entry | Creator / lifetime | Dependencies and ownership |
| --- | --- | --- |
| Kernel `_start`, [kernel/src/main.rs:535](../../kernel/src/main.rs#L535) | Limine / system | Ring 0; hardware, memory, scheduling and capabilities |
| Splash `SplashScreen::init`, [sunlight-tui/src/splash.rs:39](../../sunlight-tui/src/splash.rs#L39) | Kernel / boot only | No PID; local object using Limine framebuffer |
| init PID 1, [services/init/src/main.rs:123](../../services/init/src/main.rs#L123) | Kernel / persistent | Spawn capability, nameserver, bootstrap supervision |
| vfs_server PID 3, [services/vfs_server/src/main.rs:107](../../services/vfs_server/src/main.rs#L107) | Kernel / persistent | Storage and filesystem operations |
| tty_server PID 4, [services/tty_server/src/main.rs:1454](../../services/tty_server/src/main.rs#L1454) | Kernel / persistent | Input, framebuffer, UAC, sessiond, Display and shells |
| LoginScreen, [sunlight-tty/src/login.rs:136](../../sunlight-tty/src/login.rs#L136) | TTY / login and return to login | No PID; interaction model inside TTY |
| Keyboard, [services/sunlight-kbd/src/main.rs:97](../../services/sunlight-kbd/src/main.rs#L97) | init / persistent | IRQ FIFO and TTY IPC |
| Mouse and USB mouse, [services/sunlight-mouse/src/main.rs:668](../../services/sunlight-mouse/src/main.rs#L668), [services/sunlight-usb-mouse/src/main.rs:143](../../services/sunlight-usb-mouse/src/main.rs#L143) | init / persistent | Pointer events to TTY |
| sunlightd, [services/sunlightd/src/main.rs:2668](../../services/sunlightd/src/main.rs#L2668) | init / persistent | System service supervision |
| uac_service, [services/sunlight-uac/src/bin/uac_service.rs:280](../../services/sunlight-uac/src/bin/uac_service.rs#L280) | sunlightd / persistent | Account files, SHM, kernel grants |
| sunlight-sessiond, [services/sunlight-sessiond/src/main.rs:1784](../../services/sunlight-sessiond/src/main.rs#L1784) | sunlightd / persistent | Account registration, spawn, VFS and Mezzo |
| sunlight-display, [services/sunlight-display/src/main.rs:9245](../../services/sunlight-display/src/main.rs#L9245) | init / persistent | Graphics IPC, GPU, focus and scanout |
| mezzo, [services/mezzo/src/main.rs:181](../../services/mezzo/src/main.rs#L181) | init / persistent | Lock identity, Display and authentication proofs |
| pty_server, [services/pty_server/src/main.rs:836](../../services/pty_server/src/main.rs#L836) | init / persistent | PTY clients and kernel mechanisms |
| sunlight-account-broker, [sunlight-account-broker/src/main.rs:55](../../sunlight-account-broker/src/main.rs#L55) | sunlightd unit, [services/sunlightd/src/main.rs:962](../../services/sunlightd/src/main.rs#L962) | Provider and account operations; not the observed local login verifier |
| Vortex Shell, [services/sunlight-vortex-shell/src/main.rs:9971](../../services/sunlight-vortex-shell/src/main.rs#L9971) | sessiond / desktop | Display, component readiness and application launch |
| SunShell, [sunshell/src/main.rs:4582](../../sunshell/src/main.rs#L4582) | sessiond initially, then existing shells / tab | TTY IPC, VFS and child processes |
| Desktop Terminal, [services/sunlight-terminal/src/main.rs:3001](../../services/sunlight-terminal/src/main.rs#L3001) | Application launcher / windowed app | Display, terminal model and PTYs |

The kernel Account broker is kernel state, not the similarly named userspace executable ([kernel/src/capability/sessions.rs:118](../../kernel/src/capability/sessions.rs#L118)). Init uses `INIT_SERVICES` ([ipc/src/service_lifecycle.rs:3](../../ipc/src/service_lifecycle.rs#L3)), `spawn_service` and `drain_nameserver` ([services/init/src/main.rs:44](../../services/init/src/main.rs#L44), [services/init/src/main.rs:84](../../services/init/src/main.rs#L84), [services/init/src/main.rs:407](../../services/init/src/main.rs#L407)). It services registration between launches. The UAC and sessiond unit definitions are in [services/sunlightd/src/main.rs:586](../../services/sunlightd/src/main.rs#L586) and [services/sunlightd/src/main.rs:613](../../services/sunlightd/src/main.rs#L613).

## 5. Login, input and authentication

TTY initializes root, the bootstrap account `user`, and a custom username slot. Desktop is the default. Keyboard and pointer handlers update the same model ([sunlight-tty/src/login.rs:136](../../sunlight-tty/src/login.rs#L136), [sunlight-tty/src/login.rs:183](../../sunlight-tty/src/login.rs#L183), [sunlight-tty/src/login.rs:306](../../sunlight-tty/src/login.rs#L306)). The kernel routes raw events. Keyboard resolves `tty` and publishes decoded events by IPC ([services/sunlight-kbd/src/main.rs:105](../../services/sunlight-kbd/src/main.rs#L105), [services/sunlight-kbd/src/main.rs:242](../../services/sunlight-kbd/src/main.rs#L242)). Both mouse services resolve the same endpoint ([services/sunlight-mouse/src/main.rs:687](../../services/sunlight-mouse/src/main.rs#L687), [services/sunlight-usb-mouse/src/main.rs:154](../../services/sunlight-usb-mouse/src/main.rs#L154)). TTY handles local input and forwards desktop events to Display for focused delivery ([services/tty_server/src/main.rs:1171](../../services/tty_server/src/main.rs#L1171), [services/tty_server/src/main.rs:1570](../../services/tty_server/src/main.rs#L1570), [services/tty_server/src/main.rs:1650](../../services/tty_server/src/main.rs#L1650)).

```mermaid
sequenceDiagram
    participant T as TTY login
    participant U as UAC
    participant V as VFS
    participant K as Kernel broker
    participant S as sessiond
    T->>U: Username and password SHM capability
    U->>V: Read passwd and shadow
    V-->>U: Account records
    U->>U: Verify password hash
    U->>K: Request grant for caller
    K-->>U: Bound proof
    U-->>T: UID, primary GID and grant
    T->>S: Desktop or TTY creation with proof
    S->>K: Register Account session
    K-->>S: ID, epoch and verified credentials
    S->>K: Authorized initial launch
```

1. **Collection.** `attempt_login` calls `verify_login` and clears the password field after the attempt ([sunlight-tty/src/login.rs:345](../../sunlight-tty/src/login.rs#L345), [sunlight-tty/src/login.rs:401](../../sunlight-tty/src/login.rs#L401)). The UI handles failure and temporary lock state.
2. **Transport.** `authenticate_password_for_session` uses `AUTH_PASSWORD_SESSION_OP`. The client packs the username into IPC words, shares the password by capability, wipes the shared buffer and frees it after the call. Session authentication requires a valid grant ([services/sunlight-uac/src/auth.rs:56](../../services/sunlight-uac/src/auth.rs#L56), [services/sunlight-uac/src/auth.rs:60](../../services/sunlight-uac/src/auth.rs#L60)).
3. **Verification.** UAC dispatches to `handle_auth_password` ([services/sunlight-uac/src/bin/uac_service.rs:270](../../services/sunlight-uac/src/bin/uac_service.rs#L270), [services/sunlight-uac/src/bin/uac_service.rs:150](../../services/sunlight-uac/src/bin/uac_service.rs#L150)). `verify_shadow_credentials` matches the local passwd and shadow entries, verifies the Argon2 hash and returns UID and primary GID from passwd ([services/sunlight-uac/src/auth.rs:131](../../services/sunlight-uac/src/auth.rs#L131), [services/sunlight-uac/src/auth.rs:231](../../services/sunlight-uac/src/auth.rs#L231)). The verifier is service-based and local.
4. **Proof.** UAC requests `SYS_MINT_AUTH_SESSION_GRANT` ([services/sunlight-uac/src/bin/uac_service.rs:201](../../services/sunlight-uac/src/bin/uac_service.rs#L201)). The kernel checks the trusted authentication broker role and binds the expiring grant to the requester and delivery identity ([kernel/src/arch/x86_64/syscall.rs:2590](../../kernel/src/arch/x86_64/syscall.rs#L2590), [kernel/src/capability/lifecycle.rs:111](../../kernel/src/capability/lifecycle.rs#L111), [kernel/src/capability/lifecycle.rs:202](../../kernel/src/capability/lifecycle.rs#L202)).
5. **Session authority.** Both local creation handlers check the trusted TTY caller. For new sessions, sessiond calls `account_session::register` ([ipc/src/account_session.rs:18](../../ipc/src/account_session.rs#L18)). The kernel checks the manager role, delivery, process identity and expiry, consumes the proof and reserves an ID and epoch ([kernel/src/capability/lifecycle.rs:332](../../kernel/src/capability/lifecycle.rs#L332), [kernel/src/capability/sessions.rs:118](../../kernel/src/capability/sessions.rs#L118)). Registration starts suspended with one initial launch available. Committing that launch activates the session ([kernel/src/capability/sessions/launch.rs:136](../../kernel/src/capability/sessions/launch.rs#L136)).
6. **Process credentials.** The kernel checks session-bound spawn authority and assigns UID/GID to the child ([kernel/src/arch/x86_64/syscall.rs:2379](../../kernel/src/arch/x86_64/syscall.rs#L2379), [kernel/src/process/spawn.rs:1851](../../kernel/src/process/spawn.rs#L1851)). The UI's numeric fields alone do not authorize a launch. The VFS admission identity explicitly has no supplementary group slots ([kernel/src/ipc/vfs_registration.rs:959](../../kernel/src/ipc/vfs_registration.rs#L959)).

## 6. Desktop lifecycle

```mermaid
sequenceDiagram
    participant T as tty_server
    participant S as sessiond
    participant K as Kernel
    participant M as Mezzo
    participant V as Vortex
    participant D as Display
    T->>S: SESSION_CREATE with UAC grant
    S->>K: Register Account session
    S->>M: Establish lock identity
    S->>S: Prepare profile and runtime directory
    S->>K: SPAWN_SESSION_INITIAL
    K->>V: Enter authenticated shell
    V->>S: SESSION_COMPONENT_READY
    S->>S: Transition to Running
    T->>S: Query session state
    S-->>T: Running
    T->>D: SESSION_ACTIVATE
    D->>D: Present desktop
```

- **Request.** `create_desktop_session` sends the grant, request ID, UID/GID, username, protocol version and session kind ([services/tty_server/src/main.rs:834](../../services/tty_server/src/main.rs#L834)). `create_session` validates the caller and manifest, decodes the request and compares new registration credentials with the requested identity ([services/sunlight-sessiond/src/main.rs:910](../../services/sunlight-sessiond/src/main.rs#L910)).
- **Existing desktop.** An identical request ID and UID can receive the existing reply. An eligible same-user reattachment with a new request consumes a fresh grant and can unlock the existing session. Incompatible requests return busy ([services/sunlight-sessiond/src/main.rs:938](../../services/sunlight-sessiond/src/main.rs#L938)).
- **Preparation.** Session Manager establishes lock identity with Mezzo, loads the user profile, derives the desktop ID and generation from the Account reference and requests a VFS runtime directory ([services/sunlight-sessiond/src/main.rs:359](../../services/sunlight-sessiond/src/main.rs#L359), [services/mezzo/src/main.rs:256](../../services/mezzo/src/main.rs#L256), [services/sunlight-sessiond/src/main.rs:1207](../../services/sunlight-sessiond/src/main.rs#L1207)).
- **Launch.** `spawn_shell` normally selects `/bin/sunlight-vortex-shell`; the m53r41 injection selects a probe. Initial and subsequent launches use different session-bound operations ([services/sunlight-sessiond/src/main.rs:569](../../services/sunlight-sessiond/src/main.rs#L569)). Wayland is optional ([services/sunlight-sessiond/src/main.rs:1237](../../services/sunlight-sessiond/src/main.rs#L1237)).
- **Readiness and presentation.** Vortex reports readiness ([services/sunlight-vortex-shell/src/main.rs:170](../../services/sunlight-vortex-shell/src/main.rs#L170), [services/sunlight-vortex-shell/src/main.rs:9829](../../services/sunlight-vortex-shell/src/main.rs#L9829)). Session Manager processes it and enters Running ([services/sunlight-sessiond/src/main.rs:1445](../../services/sunlight-sessiond/src/main.rs#L1445), [services/sunlight-sessiond/src/main.rs:495](../../services/sunlight-sessiond/src/main.rs#L495)). Display defers desktop scanout until activation ([services/sunlight-display/src/main.rs:9402](../../services/sunlight-display/src/main.rs#L9402)). TTY waits for Running and switches only on successful activation; otherwise it retains its surface ([services/tty_server/src/main.rs:1835](../../services/tty_server/src/main.rs#L1835), [services/tty_server/src/main.rs:941](../../services/tty_server/src/main.rs#L941)).
- **Applications and lock.** Vortex routes launches through `launch_app_with_args` and `sun_exec::launch` ([services/sunlight-vortex-shell/src/main.rs:3664](../../services/sunlight-vortex-shell/src/main.rs#L3664), [services/sunlight-vortex-shell/src/main.rs:3764](../../services/sunlight-vortex-shell/src/main.rs#L3764)). The lock presenter reuses UAC authentication ([services/sunlight-vortex-shell/src/lock_presenter.rs:105](../../services/sunlight-vortex-shell/src/lock_presenter.rs#L105)).
- **Return.** Ctrl+F1/F2 change presentation; F2 requires an unlocked desktop. Switching is distinct from logout. A definitive Failed or Stopped status deactivates Display and returns TTY to login. A transient query miss retains the handle ([services/tty_server/src/main.rs:1650](../../services/tty_server/src/main.rs#L1650), [services/tty_server/src/main.rs:2516](../../services/tty_server/src/main.rs#L2516), [services/sunlight-display/src/main.rs:11961](../../services/sunlight-display/src/main.rs#L11961)).

## 7. TTY lifecycle and tabs

```mermaid
sequenceDiagram
    participant T as tty_server
    participant S as sessiond
    participant K as Kernel
    participant H as SunShell
    participant C as Foreground command
    T->>S: SESSION_CREATE_TTY with grant and shell ID
    S->>K: Register and launch initial shell
    K->>H: Start /bin/sshlN
    S-->>T: Shell PID
    T->>T: Initialize ShellTab
    T->>H: Submit edited command via IPC
    H->>K: Spawn foreground process
    K->>C: Run command
    T->>K: Push stdin for shell ID
    C->>K: Read stdin and write stdout
    T->>K: Pull stdout for shell ID
    T->>T: Update console and redraw
```

The system TTY is a graphical Ring 3 console and multiplexer. The persistent renderer, individual shell processes and kernel I/O rings have separate identities.

| Operation | Live implementation |
| --- | --- |
| First tab | `spawn_tab` requests `SESSION_CREATE_TTY` ([services/tty_server/src/main.rs:2987](../../services/tty_server/src/main.rs#L2987)). `create_tty_session` registers the grant and requests an initial launch without the desktop manifest ([services/sunlight-sessiond/src/main.rs:860](../../services/sunlight-sessiond/src/main.rs#L860)). Numbered paths resolve to SunShell ([kernel/src/process/spawn.rs:1996](../../kernel/src/process/spawn.rs#L1996)). |
| Tab state | TTY owns up to ten `ShellTab` entries with shell ID, PID, output and foreground state ([services/tty_server/src/main.rs:110](../../services/tty_server/src/main.rs#L110), [services/tty_server/src/main.rs:1273](../../services/tty_server/src/main.rs#L1273)). |
| Additional tabs | `spawn_tab_from_active_shell` sends `ShellMsg::SPAWN_TAB` ([services/tty_server/src/main.rs:3032](../../services/tty_server/src/main.rs#L3032)). The authenticated shell calls `sunlight_libc::spawn` for another numbered shell and returns its PID ([sunshell/src/main.rs:4400](../../sunshell/src/main.rs#L4400)). No new login grant is requested. |
| Selection and closure | Ctrl+T adds, Ctrl+W closes when more than one tab exists, Ctrl+1–9 and Ctrl+0 select slots 1–10. Pointer hit testing uses the tab layout ([services/tty_server/src/main.rs:3085](../../services/tty_server/src/main.rs#L3085), [services/tty_server/src/main.rs:1959](../../services/tty_server/src/main.rs#L1959)). `close_active_tab` requests process-session termination and compacts the array ([services/tty_server/src/main.rs:3126](../../services/tty_server/src/main.rs#L3126)). |
| Drawing | `build_tab_labels` and `render_active_shell_fb` call the interactive terminal grid renderer ([services/tty_server/src/main.rs:2719](../../services/tty_server/src/main.rs#L2719), [services/tty_server/src/main.rs:2808](../../services/tty_server/src/main.rs#L2808), [sunlight-tui/src/lib.rs:629](../../sunlight-tui/src/lib.rs#L629)). |
| Shell prompt | TTY edits the line locally and submits it via IPC. Long replies can be drained in chunks ([services/tty_server/src/main.rs:2286](../../services/tty_server/src/main.rs#L2286), [services/tty_server/src/main.rs:3235](../../services/tty_server/src/main.rs#L3235), [sunshell/src/main.rs:4421](../../sunshell/src/main.rs#L4421)). |
| Foreground program | TTY pushes input and pulls output using the shell ID ([services/tty_server/src/main.rs:2278](../../services/tty_server/src/main.rs#L2278), [services/tty_server/src/main.rs:2585](../../services/tty_server/src/main.rs#L2585)). The kernel assigns `tty_tab` ([kernel/src/process/spawn.rs:1858](../../kernel/src/process/spawn.rs#L1858)) and maintains 256 ring identifiers ([kernel/src/process/tty_io.rs:18](../../kernel/src/process/tty_io.rs#L18), [kernel/src/process/tty_io.rs:120](../../kernel/src/process/tty_io.rs#L120), [kernel/src/process/tty_io.rs:160](../../kernel/src/process/tty_io.rs#L160), [kernel/src/process/tty_io.rs:191](../../kernel/src/process/tty_io.rs#L191)). |
| Lifetime | sessiond retains the initial shell identity and revocation guard ([services/sunlight-sessiond/src/main.rs:185](../../services/sunlight-sessiond/src/main.rs#L185), [services/sunlight-sessiond/src/main.rs:904](../../services/sunlight-sessiond/src/main.rs#L904)). A shell exit response can reset the UI to login ([services/tty_server/src/main.rs:2341](../../services/tty_server/src/main.rs#L2341), [services/tty_server/src/main.rs:2942](../../services/tty_server/src/main.rs#L2942)). UI reset does not prove all descendants have exited. |

The presence of `sunlight-tty/src/mux.rs` does not establish runtime ownership. The active event loop above owns the tab array. The windowed Desktop Terminal has its own process, Display surfaces, terminal model and PTY path ([services/sunlight-terminal/src/main.rs:10](../../services/sunlight-terminal/src/main.rs#L10), [services/sunlight-terminal/src/main.rs:116](../../services/sunlight-terminal/src/main.rs#L116), [services/pty_server/src/main.rs:836](../../services/pty_server/src/main.rs#L836)).

## 8. Shared appearance versus shared execution

| Property | Splash | Login | System TTY | Desktop |
| --- | --- | --- | --- | --- |
| Runtime | Kernel startup | TTY event loop | Same TTY event loop | Display and Vortex processes |
| Renderer | SplashScreen | Interactive login grid | Interactive terminal grid | Desktop compositor and clients |
| Styling | sunlight-tui palette | Same palette plus login wallpaper | Same palette | Desktop styling |
| Lifecycle | Boot function | Persistent TTY service | TTY plus supervised shells | Persistent Display plus session-managed shell |

The shared framebuffer primitives and palette are visible in [sunlight-tui/src/splash.rs:6](../../sunlight-tui/src/splash.rs#L6), [sunlight-tui/src/lib.rs:661](../../sunlight-tui/src/lib.rs#L661) and [sunlight-tui/src/lib.rs:1247](../../sunlight-tui/src/lib.rs#L1247). TTY decodes its own SIMG resource ([services/tty_server/src/main.rs:38](../../services/tty_server/src/main.rs#L38)) and calls the login renderer ([services/tty_server/src/main.rs:2738](../../services/tty_server/src/main.rs#L2738), [sunlight-tui/src/lib.rs:1216](../../sunlight-tui/src/lib.rs#L1216)). There is no demonstrated single runtime theme service across the three surfaces.

TTY first attempts its own VirtIO backing allocation and scanout, flushing changes via GPU operations ([services/tty_server/src/main.rs:293](../../services/tty_server/src/main.rs#L293), [services/tty_server/src/main.rs:340](../../services/tty_server/src/main.rs#L340)). Otherwise it uses the kernel-supplied Limine mapping. Reusing physical pixels does not imply sharing an address space. Neither login nor the system terminal requires Display to compose its frames.

## 9. Limits and unknowns

- **Concurrency:** sessiond tracks one active desktop and up to eight TTY shell records ([services/sunlight-sessiond/src/main.rs:149](../../services/sunlight-sessiond/src/main.rs#L149), [services/sunlight-sessiond/src/main.rs:938](../../services/sunlight-sessiond/src/main.rs#L938)). Neither the ten UI tabs nor those records prove concurrent isolated local users. Independent graphical seats are not established.
- **Names:** the desktop request packs at most twelve username bytes ([services/tty_server/src/main.rs:845](../../services/tty_server/src/main.rs#L845)). Preservation of longer directory names through lock and presentation is UNKNOWN.
- **Guest:** guest styling refers to the ordinary bootstrap account `user` ([sunlight-tty/src/login.rs:91](../../sunlight-tty/src/login.rs#L91), [sunlight-tty/src/login.rs:447](../../sunlight-tty/src/login.rs#L447)). Ephemeral storage, guest isolation and automatic cleanup are UNKNOWN.
- **Headless:** local TTY is graphical. A separate SSH shell path reuses Account registration under `ssh-shell-fixture` ([services/sunlight-sessiond/src/main.rs:135](../../services/sunlight-sessiond/src/main.rs#L135), [services/sunlight-sessiond/src/ssh_shell.rs:108](../../services/sunlight-sessiond/src/ssh_shell.rs#L108)). Production headless or serial login is not established by this fixture.
- **Runtime:** selected GPU backend, installed service identities, boot timing, cross-core readiness order, descendant settlement on multi-tab logout and concurrent-user isolation are UNKNOWN. The current tree does not establish how every historical release behaved.

## 10. Enterprise authentication implications

These are proposed ownership boundaries, not claims of implemented LDAP support.

| Use case | Implication |
| --- | --- |
| Local accounts | Retain the common verification interface and local passwd/shadow provider. |
| LDAP | Resolve directory identities, stable numeric IDs and memberships in Ring 3. LDAP transport and directory policy do not require kernel implementation. Supplementary group enforcement would require a generic credential model capable of carrying those groups. |
| Guest | Identity policy determines eligibility; sessiond owns lifetime and VFS owns disposable storage policy. A card label cannot confer authority. |
| Administrator approval | UAC should reuse identity verification but separately decide which requester, action and scope to authorize. |
| RunAs | The current handler directly verifies local administrator credentials, checks UID/GID 0 and limits targets to ordinary accounts before requesting a scoped grant ([services/sunlight-uac/src/bin/runas_authorize/mod.rs:16](../../services/sunlight-uac/src/bin/runas_authorize/mod.rs#L16), [services/sunlight-uac/src/bin/runas_authorize/mod.rs:52](../../services/sunlight-uac/src/bin/runas_authorize/mod.rs#L52)). Changing login alone would not enable directory-backed RunAs. Preserve target and command restrictions. |
| Desktop, TTY and remote access | Keep presentation and transport separate from verification. Each authorized client should request the appropriate session through sessiond. Unlock resumes an existing session. |
| Concurrent users | Preserve per-session IDs, epochs and revocation. Multiple desktops would also need explicit session, seat, input and presentation ownership beyond the current single active desktop. |

## 11. Recommended ownership

- **TTY and other authorized presenters:** collect input and offer permitted environments. Keep the desktop versus TTY choice separate from proof of identity.
- **Common Ring 3 identity boundary:** verify credentials and resolve accounts and groups. The existing UAC interface is the starting point; a separate provider process is a future design choice.
- **UAC:** own operation-specific authorization, elevation and RunAs decisions.
- **Session Manager:** establish, supervise, suspend, resume and retire sessions. Coordinate lock identity with Mezzo and runtime storage with VFS.
- **Display, Vortex and SunShell:** own desktop presentation, application launching and command execution respectively.
- **Kernel:** retain early boot presentation and privileged mechanisms for memory, devices, capabilities, process credentials, session enforcement and terminal I/O.
