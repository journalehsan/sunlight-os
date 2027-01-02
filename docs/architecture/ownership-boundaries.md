# Kernel and user-space ownership

[Heap attribution](HELIOS-STACK-01B.md) keeps layout accounting in the
kernel and records collection capacity at the owning subsystem. Diagnostic
serial snapshots confer no new process authority. Ring 3 retains timer,
network, terminal and filesystem policy.

[Executable backing](GEEKBENCH-01B.md) keeps execute permission, locked
capture and snapshot lifetime in Ring 3 VFS. The kernel authenticates
each copied reply, owns a single NX staging window above the kernel heap
and constructs private images. Large staging payload frames release on
finish or abort. Upper-half page tables remain available for reuse.
The GNU interpreter remains responsible for later library selection.
A retained mmap description alone does not seal a dependency graph.

[Orderly power transitions](SHUTDOWN-LIFECYCLE-01.md) keep Desktop drain
policy in powerd, generation checks in sessiond and window ownership in
Display. The kernel retains the claimed transition across the existing
storage call and selects reset or S5 only after required settlement.

[Installed boot](BOOT-STORAGE-01.md) maps kernel transport readiness to
Ring 3 mount publication. Init owns the required-storage admission decision.
The isolated close fixture runs before user tasks and has no production
readiness authority.

[VFS authorization](VFS-AUTH-01.md) maps scheduler credentials, descriptor
tables, retained directory authority, Ring 3 permission checks and request
settlement. Storage administration requires UID 0 and explicit StorageAdmin.

[Credential transitions and concurrent ownership](VFS-AUTH-01A.md) records
standard stream lifetime, retained seat policy and native correlation limits.

[VirtIO block failure qualification](STORAGE-FAULT-LAB-01.md) maps device
completion, lease settlement and the limits of backend event evidence.

[Storage errors and containment](STORAGE-ERROR-01.md)
Ring 3 checks FAT lookup health before treating a name as absent. Terminal
device failure may retire DMA while a lease remains fenced.

[Storage completion and cache ownership](STORAGE-CONTRACT-01.md) traces
the active copied VFS path. Ring 3 owns filesystem ordering and health.
The kernel authenticates lease operations, retains DMA and checks typed
completion. QEMU owns the effective virtual write cache.

[VFS-CANCEL-01](VFS-CANCEL-01.md) follows a detached SYNC through
kernel receipt, Ring 3 owner drain, lease release and controller idle.
The [accounting addendum](VFS-ACCOUNTING-01-addendum.md) closes accounting.
Native device and post-barrier cancellation timing remain open.

[VFS-ACCOUNTING-01](VFS-ACCOUNTING-01.md) maps physical task tables,
copied publications, Ring 3 tokens, mount pins and controller obligations.
Sessiond requests runtime creation and retirement. VFS owns the tuple
capacity and tmpfs names. Home settings directories stay in the namespace
after logout. [Mount identity](VFS-MOUNT-ID-01.md)
keeps the eight active slots in the Ring 3 owner. Its per-slot cursor
survives retirement. Exhaustion is terminal for that slot in this registry.
Only the copied service binds a local mount ID to its registration epoch.

[VFS-LIFECYCLE-01B](VFS-LIFECYCLE-01B.md) makes persistent CLOSE receipt
refusal terminal for the copied service. Ring 3 exits and the kernel
withdraws the exact image. The existing per-parent recovery latch lives
in the device lease authority across transport retirement. Ring 3 consumes
handle pins and fences failed MINIX orphan staging. Final-close admission
and MINIX-04 have separate evidence requirements.

[VFS-LIFECYCLE-01A](VFS-LIFECYCLE-01A.md) describes bounded CLOSE receipt
retry and the boot-local quarantine for a committed VirtIO parent after owner
loss. The lease authority retains physical exclusion across controller drain.
Ring 3 owns filesystem health, inode cleanup and orderly unmount.

[VFS-LIFECYCLE-01](VFS-LIFECYCLE-01.md) separates kernel release admission
from service-owned teardown. The [file IPC contract](../ipc/vfs-file-channel.md)
retains terminal work across caller exit. The controller retires DMA and the
lease authority records uncertain outcomes. Only Ring 3 decides filesystem
mutation policy. MINIX-04 remains blocked.

[MINIX-03A](MINIX-03A.md) keeps link inspection, no-replace publication,
open descriptions and mount reference checks in the Ring 3 VFS. The native
syscall boundary authenticates the caller, retains directory receipts and
copies bounded results. Writable MINIX remains experimental and opt-in.

[MINIX-03B](MINIX-03B.md) retains the final-close publication across queue
deadlines and failed copyout. The kernel still owns copied-channel lifetime
and exact caller identity. The Ring 3 owner retains the backend pin, accounts
for inode references and samples the final barrier after lease settlement.
01B subsequently closed final-close admission.

[HELIOS-PULSE-01A](../apps/HELIOS-PULSE-01A.md) keeps the Pulse wire
protocol and cookie verification in the session gateway. Sessiond starts
the embedded helper and provisions the runtime directory through VFS.
The kernel checks the listener role, session membership and Unix credential
records. Only audiod assigns playback leases, queues PCM and accounts for
hardware retirement. It verifies caller incarnation using the pending IPC
reply target and tracks producer liveness across PID reuse.

[SUNLIGHT-AUDIO-02](../apps/SUNLIGHT-AUDIO-02.md) extends the same pending-call
query for audiod with process image, address-space incarnation and Account
session facts. Only the service authorizes mixer controls, manages individual
queues, converts samples and attributes DMA progress. Capture is unchanged.

[SUNMEDIA-SESSION-01](../media/SUNMEDIA-SESSION-01.md) adds a volatile media
directory and command mailbox to the Ring 3 SunBus process. Account members
can discover the endpoint. ValidateSessionCaller reports ordinary application
instances to SunBus. The broker owns authorization and subscriptions, while
players retain media state and execution.

[SunBus](sunbus/SUNBUS-01.md) routes revision notifications in Ring 3.
Sunlightd supervises the broker. The keyboard driver owns live graphical
layout selection and configuration. Display translates focused input and
keeps protected input separate. Control Panel persists account preferences.
The kernel enforces endpoint capabilities and reports live peer provenance
and Account session membership through ValidateSessionCaller.

[Clock operations](clock-operations.md) use kernel-verified session and
IPC provenance. UAC owns review and timed owns UTC and the NTP schedule.

In the opt-in [native RunAs candidate](sunlight-uac-vfs-02.md), UAC
verifies administrator consent and resolves a named target account. The
kernel Account broker binds and consumes the launch ticket and publishes the
child with its assigned credentials. The TTY service owns console input
and VFS retains its normal permission checks.

The opt-in [single-operation VFS consent fixture](sunlight-uac-vfs-03.md)
leaves process identity unchanged. The kernel authenticates the IPC chain and
live Account membership. UAC owns the consent queue and decisions; VFS owns
the protected tmpfs, destination version, and the one filesystem mutation.

The opt-in [graphical reviewer](sunlight-uac-gui-01.md) puts the authorization
surface and input capture in Display. The kernel authenticates the renderer,
UAC peer and existing input service roles; UAC keeps review and credential
verification, and VFS keeps publication and target revalidation.
[UAC-GUI-01A](sunlight-uac-gui-01a.md) gives Display a protected compositor
scene and binds the UAC queue to the enrolled desktop and renderer incarnation.

The [manual desktop SSH profile](sunlight-ssh-2d-1.md) enables a separate
development image. sunlightd launches the worker; the kernel stamps its
service identity and admits UAC's protected authorization read. UAC,
Session Manager and the PTY broker retain policy, session and terminal
ownership. The production profile does not include the worker.

The isolated [SSH shell fixture](sunlight-ssh-2d.md) starts the installed
Session Manager executable as a separate process. UAC rechecks the account
and issues a single-use launch proof; Session Manager owns the Account
session and PTY lifetime. The ordinary multiuser PTY broker owns terminal
state. The SSH worker holds only its PTY master role, and the kernel
admits only the fixed non-root `/bin/sshl` launch through the existing
initial session spawn path. The ordinary startup profile has no SSH listener.

The isolated [SSH session fixture](sunlight-ssh-2c.md) links the Session
Manager's remote registry into the development PTY broker. UAC admits
one connection after key verification. Kernel IPC binds the fixture
processes; no remote process, desktop grant or installed listener is created.

The isolated [SSH authentication fixture](sunlight-ssh-2b.md) uses russh
for proof of key possession, UAC for live account and key eligibility, and
VFS for the protected development policy. Kernel admission binds the
fixture IPC peers and protects storage access. The fixture has no session
creation or installed startup path.

The [authenticated desktop Wayland endpoint](../apps/helios-qt-production-wayland.md)
uses sessiond for service lifetime, VFS for the private runtime directory,
the ring-3 Wayland process for protocol handling, and display for presentation.
The kernel authenticates socket admission against the existing Account session
and embedded service identity.
Display owns physical input routing and native focus, resize, and close
requests. Native clients can opt in to deciding whether to accept each
close request and performing their own teardown; see
[desktop lifecycle shortcuts](../desktop/lifecycle-shortcuts.md).
The Wayland listener polls only its own windows and converts
their native snapshots and lifecycle notifications to client protocol
events. The listener owns the XKB keymap and uses the existing anonymous
file and descriptor-transfer mechanisms to publish it. Native access to
the memfd creation and sizing operations requires the live, authenticated
Wayland service identity.

This source audit was refreshed on December 29, 2026 against the current
working tree. The ordinary build refers to [`tools/build.sh`](../../tools/build.sh#L171)
with its usual options; `kernel`'s default feature set includes the coordinated
VFS candidate (`vfs_c2k2b2_candidate` → `vfs_c2j3a_candidate`). The audit traces
source paths and feature gates. It does not establish which image is deployed,
whether the installed payload matches this tree, or whether production
integration gates have passed.

| Subsystem | Kernel responsibilities | User-space responsibilities |
| --- | --- | --- |
| Core and service management | Scheduling, threads, virtual memory, interrupts, IPC transport, capability enforcement, exact process retirement, and ELF loading. Boot starts `init`, `vfs_server`, and `tty_server` as ring-3 processes. | `init` owns the registry, bootstrap children, and the `sunlightd` lifetime. `sunlightd` owns ordinary service units. The Session Manager owns session children. [Ownership and startup dependencies](sunlight-service-manager-03a.md) |
| Orderly shutdown | Fixed ACPI button acknowledgement, request coalescing, restart admission latch, authenticated file continuation, final storage ownership check, and ACPI S5. | `powerd` coordinates guest and host shutdown. Session Manager authorizes the desktop generation; Display requests orderly application close. VFS owns filesystem synchronization and storage lease release. [Loaded desktop shutdown](sunlight-shutdown-01.md) |
| VFS and filesystems | The kernel starts immutable bootstrap images; routes native and Helios syscall requests; authenticates the VFS registration and caller identity; enforces capabilities, descriptor rights, lifecycle/retirement, page-table mappings and copied user buffers; and owns block transport, extent bounds, fstab/PARTUUID admission and device leases. These are mechanisms and authority checks, not pathname or FAT policy. | `vfs_server` owns the runtime namespace, pathname resolution, namespace mutations, FAT parsing/metadata, authorization policy, open descriptions, synchronization and withdrawal. It validates retained identities as part of the service protocol. [Transfers](sunlight-files-ops-01.md) · [Bootstrap retirement](../filesystems/vfs-early-bootstrap-dependency-retirement.md) |
| System SunApps | The boot policy matches the Applications PARTUUID to its leased extent. IPC supplies the live caller identity. | VFS owns FAT metadata and durable files. StorageCtl provisions missing image bundles. UAC authorizes installation, SM publishes the bundle, and the installer serves caller-scoped catalog snapshots. [Qualification](SUNLIGHT-INSTALL-RECOVERY-01.md) |
| Networking | VirtIO-net and VMXNET3 initialization, DMA queues, and frame TX/RX. The kernel also owns Unix sockets, route netlink, and native IPv4 stream FD placeholders. The Helios socket handler accepts Unix streams and route netlink and rejects `AF_INET`. | `net_server` runs the `smoltcp` TCP/IP stack over the kernel frame interface. Native libc bridges IPv4 stream FDs to that service. `networkd` and `resolved` handle network configuration and resolution. [NICs](../../kernel/src/main.rs#L3195) · [Network stack](../../services/net_server/src/main.rs#L116) · [Libc bridge](../../sunlight-libc/src/net_bridge.rs) · [Helios sockets](../../kernel/src/arch/x86_64/syscall.rs#L10528) |
| Block and USB | VirtIO block setup and transport. A kernel xHCI implementation drives USB mass storage and can reserve its controller against user-space access. | `vfs_server` can operate over leased block devices. `sunlight-usb-mouse` has a separate xHCI implementation using mapped MMIO and DMA for Boot Mouse and Boot Keyboard root devices. The keyboard service merges authenticated USB snapshots with its independent PS/2 state before publishing canonical input. [VirtIO block](../../kernel/src/main.rs#L2347) · [Kernel USB storage](../../kernel/src/usb_storage.rs) · [User-space USB mouse](../../services/sunlight-usb-mouse/src/usb_mouse.rs) |
| PS/2 and terminals | PS/2 initialization, interrupts, raw-byte routing, and per-shell TTY rings. | Keyboard and mouse services decode input. `tty_server` groups numbered shells into [panels](TTY-SPLIT-01.md). SunShell owns prompts and child creation. Session Manager tracks membership until the last shell exits. `pty_server` brokers PTYs. [IRQ routing](../../kernel/src/arch/x86_64/interrupts.rs#L1514) · [TTY rings](../../kernel/src/process/tty_io.rs) · [Init](../../services/init/src/main.rs#L28) |
| Graphics and audio | Boot framebuffer, splash, VirtIO GPU initialization and commands, and VMware SVGA support. Kernel hardware-access primitives include DMA allocation. | `sunlight-display` handles desktop composition and presentation. `sunlight-audiod` drives ES1371 and HDA and mixes audio. [Graphics boot](../../kernel/src/main.rs#L1413) · [GPU calls](../../kernel/src/arch/x86_64/syscall.rs#L16732) · [Audio probe](../../services/sunlight-audiod/src/main.rs#L97) |
| Helios | ELF personality selection, Linux syscall dispatch and process state, synthetic procfs, and Linux ABI handling for signals, futexes, sockets, and FDs. The kernel links `compat-linux`. | Linux applications and runtimes execute in ring 3. Operations such as protected VFS I/O reach user-space services where explicit routing exists. [Kernel dependencies](../../kernel/Cargo.toml) · [ELF classification](../../kernel/src/process/elf_loader.rs#L1030) · [Linux process state](../../kernel/src/process/mod.rs#L78) · [Procfs](../../kernel/src/linux_procfs.rs) |
| Time, power, entropy, and swap | Clock hardware and timer interrupts, ACPI and thermal hardware access, entropy generation, and zram/swap mechanics. | Time, timezone, timer, power, thermal, and random services expose interfaces or implement policy. `sunlight-swapd` sets boot swap policy, with reclaim and swap-in handled by the kernel. [Boot initialization](../../kernel/src/main.rs#L631) · [Entropy](../../kernel/src/entropy.rs) · [Swap policy](../../services/sunlight-swapd/src/main.rs#L15) |

For [native secure buffers](sunlight-ssh-1f.md), the kernel owns the
resident anonymous mapping and enforces its exclusion from reclaim.
User space owns buffer allocation policy, zeroization before release, and
all provider and protocol behavior. Both application getrandom adapters
call the existing ring-3 random service through native libc.

## Ownership checks for new work

- **VFS runtime authority is Ring 3, with explicit Ring 0 mechanisms.** Trace
  boot, native and Helios syscalls, existing FDs, and the block/lease path before
  changing routing. C2K6E's scoped ownership inventory reached zero findings,
  but its own results record production integration as `NOT_RUN`; that result
  does not retire boot admission, transport, syscall routing, mmap, procfs, or
  lifecycle enforcement from Ring 0. [C2K6E](../filesystems/vfs-final-residual-ownership-retirement.md) ·
  [VFS migration](../filesystems/userspace-vfs-migration.md)

  Ring 0 also retains bounded compatibility policy for virtual endpoints,
  synthetic procfs and protected secret-path admission in
  `kernel/src/arch/x86_64/syscall.rs:7637-7712`; those checks must not be
  described as the runtime VFS namespace.
- **xHCI has two controller implementations.** Check both before changing USB
  controller setup, reset, enumeration, or DMA ownership. The kernel path
  supports mass storage and the ring-3 path supports USB Boot Mouse and Boot Keyboard. No live shared-controller transport connects it to kernel storage.
  [Kernel xHCI](../../kernel/src/usb_xhci.rs) · [USB mouse xHCI](../../services/sunlight-usb-mouse/src/usb_mouse.rs)
- **Networking splits transport from hardware.** Extend `net_server` for
  TCP/IP behavior and the existing kernel interface for privileged NIC access.
  Trace libc and Helios separately when changing socket behavior.
- **Helios places Linux ABI handling in ring 0.** Check whether a syscall can
  reuse an existing native mechanism or delegate to the service that owns the
  resource before adding new compatibility state.

Follow the runtime entry point, Cargo dependencies, boot flags, and IPC calls
to find the owner. Directory names alone are insufficient. The top-level
`drivers/` crate is a stub, while actual drivers sit in the kernel, shared
crates, and service binaries. [Driver crate](../../drivers/src/lib.rs)

The migrated KV daemon owns record replay and key ACLs in Ring 3. It uses
VFS-owned private logs on the root tmpfs or the protected FAT attachment.
The kernel supplies embedded-image attestation and file continuation
transport. VFS owns backend selection checks, path access and file
descriptions. [KV storage contract](../filesystems/vfs-persistent-kv-migration.md)

The [private user-data attachment](../apps/helios-git-authorized-user-storage.md)
uses the same management capability, GPT extent validation, authenticated
prepare/publish transaction and lease lifecycle as other StorageCtl mounts.
The boot configuration supplies the PARTUUID, target and UID. The kernel
binds those values to the authenticated request and admitted lease.
`vfs_server` owns publication, UID checks, effective FAT permissions and
withdrawal. The private policy lives on the committed backend and ends
with that incarnation. Protected boot and trusted state use their
existing authorization paths.

The [coordinated caller candidate](../filesystems/vfs-ordinary-caller-routing-retirement.md)
sets ordinary file and stat routing when the kernel publishes a child with
an authenticated retained namespace. VFS owns pathname resolution,
namespace mutations, and open descriptions for those callers. At C2K3,
executable acquisition outside Downloads and some mount observation and
mapping paths still depended on the kernel namespace. The production
configuration continues to use the legacy root.

[VFS-C2K4](../filesystems/vfs-coordinated-production-root-cutover.md)
extends the existing coordinated route to init's ordinary file I/O,
configured first-parent VirtIO handoff, service-only mount inventory,
mutable executable acquisition beyond Downloads, and release private
mapping population. Init waits for required fstab publication before
starting base services. The production route still reaches
`init_kernel_vfs` and `storage::mount`. The exact strict and no-growth
inventories and hardware activation blockers are recorded in the
[C2K4 results ledger](../filesystems/vfs-coordinated-production-root-cutover-results.json).

[VFS-C2K4B](../filesystems/vfs-legacy-mount-observation-retirement.md)
retires direct kernel filesystem observation for Linux mountinfo and
statfs. The kernel owns Linux formatting, process identity and authenticated
transport. VFS owns the committed topology and capacity sample. Production
activation remains gated while legacy FAT construction and private mapping
population remain.

[VFS-C2K4D](../filesystems/vfs-legacy-descriptor-producer-retirement.md)
excludes legacy generic OPEN, runtime FAT attachment and private mmap
population from the coordinated build. These ownership paths remain in
the ordinary build, so the source inventory and production activation
verdict are unchanged.

[VFS-C2K6](../filesystems/vfs-strict-ownership-closure.md) removes the
remaining kernel namespace read for executable acquisition. The kernel
still loads immutable embedded images; mutable acquisition uses the existing
authenticated service route. Strict ownership and guarded boot remain open
gates while the other legacy consumers and early FAT accesses remain.

[HELIOS-QT-14](../apps/helios-qt-runtime-generation.md) adds a local Ring 3
VFS primitive for publishing a sealed tmpfs inode. The VFS owns publication,
name resolution and descriptor retention. Release publication authorization
and generation-specific VM retention are outstanding; no new Ring 0
filesystem or deployment owner is introduced.

[HELIOS-QT-28](../apps/helios-qt-physical-backing-acquisition.md) retains
physical frames behind an authenticated sealed-range hold. VFS selects and
holds the original provider slots. Only the kernel walks the registered
service image's page tables and takes PMM references; the same publication
owns those references and the subsequent acknowledged VFS release.

[HELIOS-QT-29](../apps/helios-qt-vm-backing-lifetime.md) transfers the
acquisition to read-only user mappings. The address-space ledger determines
when the last range disappears; the kernel then drops the retained frames
and queues release on the original registration. VFS still owns the sealed
inode, generation, provider slots and release acknowledgement.

[HELIOS-QT-15](../apps/helios-qt-authenticated-publication.md) connects the
bootstrap init image to sealed publication through the authenticated file
channel. Ring 3 selects the release resource and verifies the staged inode
against its pinned digest. The kernel authenticates the bootstrap caller,
descriptor authority and completion. VM generation retention remains open.

[HW-USB-06](../drivers/hw-usb-06-qualification.md) adds an opt-in initial
controller grant for the Q35 qualification topology. Ring 0 checks boot
dependencies and initial PCI/controller state, excludes the incumbent probe,
authenticates the embedded controller process, and retains the grant's DMA
frames. The Ring 3 owner configures slots and endpoints and runs HID and
read-only Mass Storage over the same event ring. The incumbent Ring 0 storage
path still supplies boot configurations that depend on it.

[HW-USB-07](../drivers/hw-usb-07-qualification.md) adds an opt-in read-only
diagnostic IPC endpoint to the direct Ring 3 USB owner. Ring 0 authenticates
the current IPC caller and its live account session against the original
controller grant. Ring 3 owns per-client device capabilities, BOT requests,
result buffering, data copying and media generations. The endpoint supplies
no VFS block registration path.

[HW-USB-09B](../drivers/hw-usb-09b-qualification.md) moves issuance for this
endpoint to the existing Ring 3 storage manager. The kernel authenticates
the pending client-to-provider-to-manager call chain. The manager owns the
bounded grant table; the provider enforces the resulting scope, retains
completed requests, and continues to own controller and DMA state.

[HW-USB-11B-2A-2](../drivers/hw-usb-11b-2a-2-qualification.md) keeps
terminal xHCI halt, reset, ring validation and mutation outcome in the
original Ring 3 owner. PCI configuration requires Ring 0. On the prepared
single-core Q35/TCG profile, the authenticated owner can use
`UsbStorageClient(OWNER_TERMINAL_FENCE)` during a live registered VFS
call to clear bus mastering or verify the fence for 00:04.0. The operation
cannot enable DMA, release memory or transfer authority. VFS still refuses
shutdown on an unresolved provider DMA obligation.

[HW-USB-11C-4E-4](../drivers/hw-usb-11c-4e-4-qualification.md) records
embedded native application provenance in the existing process record.
Only the loader sees the actual immutable ELF slice at VM commit and only
the scheduler owns the live process coordinates. The internal
`Process::observed_application` sample uses those coordinates under the
scheduler lock. SunApp retains resolution and alias handling in user space.
Shared labels are descriptive. No user-space authority, VFS interface,
service role or filesystem policy changes.

[OWL-UI-02A](../wiseowl/OWL-UI-02A.md) gives the embedded Index daemon
authenticated access to its own subtree on the existing trusted state
volume. The kernel supplies the executable identity and attaches the existing
state authorization only for paths owned by that identity. VFS validates
the mounted backend and the namespace operations. Index owns the qualified
corpus and its operational manifests. MemoryDB owns record persistence,
query results and provenance.

[SUNAPP-REMOVE-01](../packages/SUNAPP-REMOVE-01.md) keeps removal policy and
manifest lookup in Ring 3. The native loader records the bundle directory
key on successful exec and spawn. Only the scheduler can inspect all live
images across sessions. Native syscall 203 returns a busy bit to the embedded
installer and SM. The key grants no access. SM may also authenticate its
current synchronous UAC peer using the session credential query. The account
broker binds a distinct RemoveSystemApp operation to the existing nested
request. The caller retains its VFS credentials for Home mutations. SM alone
performs protected SunApp retirement.

## Media session delivery

[SUNMEDIA-BUS-01](../media/SUNMEDIA-BUS-01.md) keeps the directory, command
slot, subscriptions and visibility checks in SunBus. The kernel alone can
atomically compare an observed sequence and park the caller under the
scheduler lock, wake a specific incarnation and attest which immutable
executable was loaded. The bus_peer operations on ValidateSessionCaller
expose these mechanisms. They transfer no media data. A provider exit
invalidates listeners in its Account session. A new broker announces
readiness to listeners so they can rediscover the endpoint. Applications
retain exclusive ownership of their media controllers.

## Terminal activation

[SUNTERM-03](SUNTERM-03.md) extends Display's existing authenticated
bus peer observation for the embedded Terminal image. Only the kernel
can associate the current IPC reply target with the executable stamp,
process generation and live account session. Display owns the bounded
window queue. Vortex requests activation through SunExec. Terminal and
SunShell revalidate installed metadata and open a normal local PTY. No
filesystem permissions, remote PTY admission or shell evaluation are
conferred by a window activation.

[PRISM-PROCESS-01](../prism/PRISM-PROCESS-01.md) adds an opt-in measured
native Spawn profile. Only the kernel can bind the verified ELF input to
the new task and enforce irreversible syscall reduction across dispatch.
SealComputation accepts four package digest words and a runtime path index.
The pinned Ring 3 runtime owns package validation, PE and ABI policy. No
service grants follow from the digest. The installer and VFS retain their
existing authority.
