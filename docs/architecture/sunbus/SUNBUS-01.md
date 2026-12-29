# SUNBUS-01 · Native revision notifications

**Qualification remains partial.** See [the measurement ledger](SUNBUS-01-results.json) for the distinction between hosted broker tests and guest evidence.

## Ownership

```mermaid
flowchart LR
    init[init registry] -->|supervises| sd[sunlightd]
    sd -->|tracked spawn and stop| b[SunBus]
    sm[Session Manager] -->|Account session| tty[TTY]
    tty -->|authenticated activation| d[Display]
    d -->|seed preferences and select| k[sunlight-kbd]
    cp[Control Panel] -->|persist preferences| kv[Account KV]
    kv -->|login preferences| d
    cp -->|configure or select| k
    v[Vortex] -->|select| k
    k -->|revision only| b
    b -->|drain latest| d
    b -->|drain latest| cp
    b -->|drain latest| v
```

All boxes run in Ring 3. Ring 0 already owns IPC, endpoint capabilities, executable provenance and Account session lifetime. The new selectors on ValidateSessionCaller expose those facts to the receiving services. The kernel does no topic routing or layout selection.

The original SunBus accepted arbitrary callback tokens and blocked in one call per subscriber. The replacement uses the same service, crate, nameserver and IPC labels with a version prefix. There is no callback endpoint, shared memory, subscriber worker, new syscall or scheduled polling loop. The existing kernel NotifySend implementation is a stub. A desktop wake therefore uses the established Display event path. This protocol supports pull delivery, not unsolicited wakeup of a sleeping process by the broker.

The keyboard driver owns one live graphical seat and revision. Physical event capture stays separate. Display keeps its translation cache, focus, preedit and protected input. TTY retains its independent console mapping. Control Panel persists preferences in account KV after live acceptance. A failed KV write can leave a live change without persistence. Vortex only caches a snapshot for presentation. Calendar and Tasks still use the existing KV calendar indexes and day readers in Vortex, including legacy task IDs. Notification history and popup IPC retain their existing owners. No migration of those protocols is implied.

## Wire version 1

Use the `sunbus` crate's `Client::default()`. It discovers `sunbus` lazily. `subscribe(Topic::Layout)` and `subscribe(Topic::Configuration)` return `Some(Change::Joined)`, `Some(Change::Quiet)`, `Some(Change::Changed(Event))` or `None` on error. Subscribe again when woken to drain one pending invalidation. `unsubscribe(topic)` is idempotent. Only the producer calls `publish(Event { topic, session, revision })`. Its count is matched slots, including replacements. It does not confirm consumption.

| Label | Register words | Result |
| --- | --- | --- |
| 0x101 SUBSCRIBE | topic | ACK with 1 for a new slot, empty ACK if idle, otherwise EVENT |
| 0x102 UNSUBSCRIBE | topic | empty ACK |
| 0x103 PUBLISH | topic, session ID, epoch, revision | ACK with match count |
| 0x104 EVENT | topic, session ID, epoch, revision | response only |
| 0x105 ACK / 0x106 ERROR | operation dependent / empty | response only |

Only four 64-bit registers cross this ABI. No capabilities accompany requests. Topic IDs are FNV-1a hashes of `keyboard.layout.changed` and `keyboard.configuration.changed`. Both v1 schemas require a nonzero session pair and revision. Unknown topics, versions, lengths and roles fail closed. No layouts, key events, passwords or application data belong in the envelope.

## Authorization and lifecycle

* Init retains discovery. Sunlightd starts the broker after sunlight-sm, checks registration against the tracked PID and address-space generation and supervises failure. No desktop service requires SunBus to boot. Explicit stop uses authenticated COMMIT_EXIT and the supervisor's existing termination and reap checks.
* Registration requires the embedded image identity and endpoint ownership. A send capability alone does not authorize an operation. The receiver resolves the kernel badge against the live pending reply target. A slot key includes PID, address-space generation, role, session ID and epoch. The broker revalidates existing slots on authenticated traffic. Dead slots can remain in the static table while idle. They hold no endpoint or transferred capability.
* Only the embedded keyboard service can publish these topics. It is a system service with no personal account membership. The target session comes from Display's TTY-authenticated activation and is checked for active Account credentials by both the owner and broker. A system publisher is trusted to target the right active seat. Session clients cannot select a scope, publish, or activate a seat. Their session comes from live kernel membership. Only Vortex and Control Panel can subscribe within that membership. Display has system-wide visibility of these keyboard invalidations. Only the active service manager may request broker exit.
* The keyboard driver accepts direct reads and revision-checked selections from the enrolled desktop roles. Display initializes the seat, Control Panel and Display can submit configuration. Vortex cannot configure. The snapshot packs 18 preference bytes and one active slot into three little-endian words, with zero padding and a fourth word for revision. A stale mutation fails and the client reloads. The built-in maps are the live configuration set. Custom map transfer is outside this version.

## Delivery and recovery

```mermaid
sequenceDiagram
    participant App
    participant K as sunlight-kbd
    participant B as SunBus
    participant D as Display
    App->>K: select or configure at revision R
    K-->>App: committed snapshot
    K->>B: publish revision R+1
    App->>D: refresh hint
    D-->>App: reply before refresh
    D->>B: subscribe or drain
    D->>K: read current snapshot
    D-->>App: next event poll carries label and revision hint
    App->>B: subscribe or drain
    App->>K: read if reconciliation needed
```

The broker serializes requests in receive order. Each of 64 slots holds only the latest accepted event for one subscriber and topic. Full tables reject new pairs. There is no total delivery order across topics. Configuration and selection may share one revision. A drain takes the pending event before replying, so timeout can lose it. There is no durable log, retry guarantee or exactly-once contract. Repeated publication can produce duplicate indications. Slow readers lose intermediate revisions, never block the publisher and cannot prevent other readers from draining.

A broker restart empties the table. The client discards a failed capability and tries discovery again on activity. Clients join before querying and reconcile directly on join, missing publication or failure. The Display poll carries a two-byte language label and the low 16 bits of the revision to enrolled windows. This wakes the UI even for variants with identical labels. It can alias after 65,536 unseen changes. Clients compare full revisions against owner snapshots. Revisions are local to the keyboard service lifetime. A keyboard process restart requires seat activation again. There is no replay across owner restarts.

Display defers shortcut requests until it has replied to TTY. The keyboard service replies to a mutation before publishing. The broker never calls a subscriber. Direct mutation clients must wake Display after committing. Loss of this wake can leave a stale view until another refresh. During broker downtime the direct read and mutation path remains available. Bounded calls may still fail under load.

## Hosted qualification

The broker tests exercise separate publisher records, four concurrent producers serialized by a mutex, separate roles and epochs, malformed frames, routing, table saturation, coalescing, simulated process replacement, reconstruction of a fresh broker and 1,000 join/leave pairs. Keyboard tests cover stale writes, inactive sessions, foreign membership, rejected configuration and state recovery from a snapshot. These tests substitute peer records for the kernel credential check.

| Host suite | Result |
| --- | --- |
| SunBus release library including timing | 5 passed |
| sunlight-kbd library | 18 passed, 1 timing test ignored |
| sunlightd library and binary | 34 and 23 passed |
| Display with sunlight-ui/app | 132 passed, 6 ignored |
| Control Panel with native-svg | 24 passed |
| Launcher registry tests | 11 passed |
| Vortex with native-svg | 69 passed, 1 failed |

Vortex's existing sidebar telemetry assertion at sidebar.rs:1076 still fails. Plain hosted Display requires the app feature for DamageRegion::publication. The supported test configuration compiled and ran.

The release benchmark loops one million times on the host. A publication overwriting one pending slot took 37.44 ns on average. Publication followed by in-process drain took 40.87 ns per pair, about 24.5 million pairs/s. These timings omit system calls, authentication and scheduling. The fixed table measures 5,120 bytes including 64 slots of 80 bytes each. The broker retains no per-subscriber capabilities.

## Installed guest evidence

The first boot used an independent KVM disk, 4 vCPUs, 2 GiB and VirtIO at 1280×720. The installed generation 1 matched staging and the live kernel and resource hashes. The native user SSH PTY and root graphical desktop coexisted. The [first boot excerpt](boot-1.log) shows readiness, three first-event logs, a clean stop and a new process after start. The combined restart was initially refused by the service manager's recovery gate. The desktop remained usable through the outage. Terminal and Control Panel both exited with code zero via Alt+F4. VFS reported settlement before ACPI S5.

These unmodified native screenshots show synthetic QMP input. They do not qualify physical hardware.

![Control Panel selecting Persian with Sun Font shaping](shaping.png)

![Vortex selector showing configured order, active Persian and Keyboard Settings](layouts.png)

![English selected in Vortex with the Control Panel marker synchronized](english.png)

![Super+Space switches to Persian](super.png)

![English and Persian in Terminal with SunBus stopped](typing.png)

### Restart and activation

[Generation 2](boot-2.log) confirmed the service manager restart change. The root
desktop terminated the exact tracked instance through the authenticated exit
request. The manager reaped PID 41 with exit status 0 and verified PID 56 at
generation 122. The manager still enforces the original control permissions.
An SSH user status query succeeded. An unprivileged restart attempt on the
first boot failed and left the original PID running.

![Successful tracked restart in Terminal](restart2.png)

Generation 2 also exposed a race during fast login. Display reported keyboard
activation unavailable, leaving only Vortex subscribed. Display now retains
the original account preferences across failed setup, returns to its event
loop between attempts and schedules up to six retries with delays from 50 ms
to 1,600 ms. Session end cancels retries. Generation 3 repeated fast login,
restored English and Persian from the saved preferences and reported keyboard
owner synchronization. Four excursions to Mouse and back to Keyboard in
Control Panel released and reacquired both subscriptions each time.

### Native delivery and recovery

The [third boot excerpt](boot-3.log) identifies the release, active clients and
service generations. The same private installation was deployed with
`SUNLIGHT_SUNBUS_TRACE=2` and verified with `tools/vm/dev.sh verify`. The
instrumentation is opt-in at compile time. Each trace line contains operation,
client PID, revision, request start and reply time in monotonic nanoseconds.
It records no typed characters, scancodes, account identifiers or session
tokens. The timestamp precedes serial logging. Serial traffic can still
affect subsequent work.

The workload used QMP `sendkey alt-shift 55` with both layouts
enabled. The host waited 180 ms between QMP commands before restart and
170 ms afterwards, in addition to command overhead. [The delivery trace](deliveries.log.gz) preserves the two measured
windows. Count a publish on receipt of ACK and a delivery on receipt of EVENT
in the subscriber. Join acknowledgements and direct reads are excluded.
The end-to-end interval starts just before sunlight-kbd's publish call and
ends when the subscribing process receives the matching revision. It includes
waiting for desktop activity. It excludes drawing, physical input and scanout.
Throughput below is observed under paced UI input, not a saturation benchmark.

After the first window, a root Terminal issued `sunlightctl restart sunbus`.
Sunlightd reaped PID 25 generation 68 with exit 0 and verified PID 61 generation
130. The first subsequent change, revision 523, caused two joins each for
Display, Vortex and Control Panel. Both visible clients reflected Persian
via snapshot reconciliation despite the lost subscriptions. Revision 524
produced three EVENTs for English. A click on the Persian row in Control Panel
produced revision 525 and three EVENTs. None of those clients restarted.

![Synchronized state after the first delivery window](settled.png)

![Persian recovered after broker replacement](recovered3.png)

![Live selection from Control Panel](panel-switch.png)

### Resource observations

Before login, PID 25 accumulated no additional scheduled runtime over 7.19 s.
With the desktop and settings open, PID 61 accumulated no additional scheduled
runtime over 5.71 s and 7.11 s. All three samples used the manager's tracked instance accounting
on explicit status requests. This measures zero charged CPU over those intervals.
It cannot establish a universal zero-cost idle state.

The broker had six mapped user pages and zero shared pages at each sample,
or 24 KiB of mapped private pages at 4 KiB per page. The manager recorded six
private frames and eight page tables on reap. The 5 KiB subscription table
is already included in the running process measurement. No incremental
per-subscription heap or endpoint is allocated.

### Measurements and limits

[Generation 3 identity](version-3.json) matches the staged, installed and
running payloads. The guest used the same installation UUID on all three
boots. The protected disks were not used for qualification.

| Measured interval | Before restart | After restart |
| --- | ---: | ---: |
| Revision range | 4–522 | 526–1,169 |
| QMP shortcut requests | 520 | 650 |
| Acknowledged publishes | 519 | 639 |
| Display event replies | 499 | 612 |
| Vortex event replies | 469 | 576 |
| Control Panel event replies | 519 | 641 |
| Total replies | 1,487 | 1,829 |
| Elapsed seconds | 114.36 | 142.94 |
| Observed replies per second | 13.00 | 12.80 |
| Publish RPC median / p95 | 390 / 801 µs | 327 / 698 µs |
| Publish start to event reply median / p95 | 49.5 / 180.6 ms | 49.3 / 179.0 ms |

The trace contains 3,316 distinct subscriber and revision pairs across 1,160
delivered revisions. No duplicate pair was counted. For each window, elapsed
time runs from the first traced publish start to the last received reply.
Percentiles use sorted samples at zero-based index floor(p × count).
The second window includes six event replies with no matching publisher ACK
trace at revisions 623 and 659. Those six count toward deliveries but have
no latency sample. Revisions 601, 799 and 934 have neither an ACK nor an
event trace. Across both windows the revision ranges contain seven fewer
increments than the number of QMP shortcut requests. These observations do
not establish where input, RPCs or trace records were lost. The table measures
successful replies and does not qualify lossless delivery or a display latency
bound. Clients can skip intermediate states. The [last observed desktop](final3.png)
showed Persian consistently after the second run.

The guest resource samples at ticks 7078 and 19879, and 24579 and 40279,
all show 130 descriptors, two pending and two deferred operations, two
sessions, zero replies, zero receipts and zero grants. The supervisor's
reap record shows zero IPC entries cleared. Control Panel exited normally
and the descriptor count returned to 127. These samples cover the exposed
counters, not an exhaustive capability census. All three shutdowns reached
VFS settlement and ACPI S5. No shutdown repair or investigation of the
historical SUNINPUT-01 storage failure was performed here.

The simultaneous root graphical login and user SSH PTY exercise independent
authenticated sessions. Session Manager exposes a single active graphical
seat. Cross-epoch event rejection was tested with hosted peers. Independent
graphical seats and an instrumented native cross-session subscription denial
remain unqualified. The run did not exercise physical keyboards, live custom
maps, a keyboard driver crash, hardware USB detach or protected UAC input.

## SUNMEDIA-BUS-01 follow-up

The [native media integration](../../media/SUNMEDIA-BUS-01.md) adds
edge-triggered invalidation to the media registry. Keyboard roles, masks,
revision semantics and transport remain unchanged. No callback endpoint or
payload is accepted from a publisher. On a quiet-to-pending transition
SunBus signals the authorized subscriber. SEND signals the owner, TAKE or
removal signals the sender. These are hints. Retain the sequence before
draining and wait only if it still matches. A race with commit causes the
wait to return immediately. Multiple sessions can share one process edge.

The kernel checks the broker service identity and target generation for
signal, provider enrollment and embedded image queries. Sequence and wait
operate on self. On provider exit, the next authenticated call reaps stale
slots before dispatch, including when that call is a listener's JOIN.
After a restart, READY invalidates prior listeners. Clients must rediscover
and reconcile with fresh handles. The media controller role has no keyboard
subscription or publishing rights.
