# OWL-UI-02 · Wise Owl conversation workspace

## Scope and ownership

The native executable stays at `/bin/wiseowl`. Vortex launches the registered application, Display creates its client-decorated window and handles the actual window operations. The console uses the Rappid Rabbit Horizon layout, shared typography, theme roles, Tabler masks and System Monitor's navigation pattern. Alt+1 through Alt+6 select sidebar actions in order. Ctrl+Q requests an orderly exit. Settings offers System, Light and Dark for this window. A compact sidebar is automatic below 740 px. The menu button toggles it on wider windows.

The only application asset present is `docs/icons/SunlightOS/apps/scalable/wise-owl.svg`. The console uses the shared color atlas at 24 and 48 px. Vortex uses the regular SVG for the dock, search and running-window lookup. Monitor resolves the registry's canonical `wiseowl` name in both legacy and packed builds. The shell's symbolic mapping is explicitly absent. Both palettes retain the regular logo. Search previously attached the wiseowl alias to Welcome.

### Request path

1. The composer uses Sunlight TextEditor and TextBuffer. Enter submits, Shift+Enter inserts a newline. A turn is bounded by 4,000 UTF-8 bytes and 2,048 scalars. The next draft can be edited while a request runs. A failed request restores its draft when the editor is empty. A retry is explicit.
2. Native submission hands one job to one lazily created worker. It sleeps on the native futex between jobs. The UI checks for the single completion on input and on a 16 ms event wait while busy. The idle wait is 1 s with no animated repaints. Window exit signals the worker and releases the UI reference. IPC waits have deadlines.
3. Session Manager supplies the active ID, generation and UID through `accounts::active_session`. The worker binds the first tuple and rejects a change. Generation 50 used the constant 1, which could identify the SSH session. The kernel's native thread creation now carries the already verified console image flag within the same address space. This is required because the IPC reply target is the calling thread. The delegated proof still checks the actual caller, live pending IPC, UID, incarnation and active session. No new syscall, model, retrieval or policy logic was added to the kernel.
4. Brain owns ConsoleUi validation and GroundedChat. Its native retriever talks to Index and MemoryDB. History is local to the current window. New Chat resets the transcript and conversation ID while retaining unsent text. There is no backend history listing. Brain keeps a single active chat context. Interleaved windows have no durable independent history.

### Real capabilities

ConsoleUi v1 returns one complete reply with up to 512 bytes of answer text. The response may carry a document ID and section. No relevant source opens the existing editable copy-only external draft. Escape cancels that draft. Nothing is sent to an external provider.

The strip and Activity page use the same bounded list of 16 public stage and elapsed-millisecond pairs. Waiting describes local submission. Completion, source presence, no source and errors come from real outcomes. Native acceptance is inferred only after a validated response and is never displayed as an earlier server acknowledgement. Elapsed values are sampled at transitions. No prompt or raw model trace is part of the activity record. A future protocol could supply separate retrieval, response-start, delta, cancellation and public-summary events keyed by request ID. This version has no such stream, no stop operation for an in-flight turn and no selectable router or model inventory. Local Brain is a label. No reasoning engine or simulated progress was added.

### Presentation and limits

Up to 128 messages are retained. The transcript caches measured rows, updates incrementally on append, and paints visible rows. Width changes reflow retained text. Wheel and Page Up/Down navigate rows. Following resumes at the end. Drag to select and use Ctrl+C. Copy returns the original message and Copy code preserves interior whitespace. The renderer supports headings, bullet and numbered text, inline code emphasis, fences and shaded pipe rows. It does not align table columns or implement full Markdown. RTL lines are right-aligned with shared font rendering. Mixed-direction caret hit testing is approximate. Soft wrapping of long composer lines is visual, with logical-line editor navigation. The shared app loop repaints the window on invalidation. It has no partial surface commit in this integration.

### Packaging

Wise Owl is outside the independent application loader. The Alpha packaging path now builds the production console before kernel embedding for both profiles. The previous image emitted conversation fixture markers on an ordinary launch. Check the release ELF byte-for-byte inside the staged kernel, compare installed and running hashes via dev.sh, and confirm the OWL-UI-02 startup marker on the live launch. A local Cargo build alone cannot qualify the installed guest.

## Qualification method

- The installed KVM dev disk and SSH identity were reused at 1280 × 720. Generation 50 was the baseline. Its release identity matched staging, yet the running console logged the conversation fixture and a real greeting returned a session mismatch. No successful baseline response or long transcript was available for comparable timings.
- On generation 51 the worker completed a greeting and a knowledge query in the same window. `wiseowl-indexctl stats` reported `roots=1 indexed=0 sources=0 generations=0`. The real no-source reply and external draft were therefore expected. No documents were seeded. Ctrl+Q detached the window. Serial recorded exit code 0 and reaping of both worker 51 and owner 50.
- Host tests used `cargo test --target x86_64-unknown-linux-gnu` with `-p wiseowl-console` (16 passed), `-p wiseowl-brain --test owl_chat` (8 passed), and `-p sunlight-icons` with each of `--features wiseowl` and `--features monitor-owl` (5 passed each). The Brain tests exercise the real qualified corpus and follow-up retrieval. The console tests include offline retry, draft retention, bounds, wrapped selection, Markdown code copy and scroll following. Native feature checks for conversation-v1-test and delegated-session-lifecycle-ipc-v1-test compiled. No fixture was enabled in the qualified build.
- CPU and memory figures are point samples from System Monitor's Applications page. Timing samples use QMP key injection and successive native screendumps at approximately 52 ms intervals. These measure input to visible change, including compositor and capture overhead. They are not isolated rendering benchmarks.

## Installed result · PARTIAL

Generation 52 passed the installed boot and hash checks, including SSH after desktop login. The exact production ELF was present inside the staged kernel. Both launches logged the OWL-UI-02 marker. The [machine-readable results](OWL-UI-02-results.json) list the hashes and individual checks. The guest was returned to its original stopped state.

| Measurement | Generation 50 | Generation 52 |
| --- | --- | --- |
| Idle CPU | 0.0% | 0.0% |
| Private memory | 1.8 MiB | 2.0 MiB |
| Greeting to visible answer | Blocked by session mismatch | Approximately 210 ms, fourth capture |
| Page Up to changed view | No comparable successful conversation | Visible by first capture, about 55 ms |

These are single observations. Memory samples were taken with different transcript states, and the final idle sample preceded worker creation. The figures cannot establish a latency improvement or sustained scrolling rate.

The native checks covered greeting, a multiline Rust ownership question, no-source feedback, external draft cancellation, activity expansion, sidebar collapse, theme switching, selection, clipboard round trips, Page Up, and incoming replies while reviewing prior rows. The title bar dragged, minimized, maximized, restored and closed. Clicking the running owl restored the minimized window. Ctrl+Q and the close button detached the two windows. Serial confirmed reaping of owner/worker pairs 50/51 and 55/59.

The client uses the same maximize glyph in both states. Additional scaling factors, manual edge resizing, a compatibility boot and live service termination were not exercised. A grown editor can retain its previous scroll offset until cursor navigation. A missing symbolic asset, the unpopulated guest corpus and the protocol ceiling limit native qualification. Long formatted responses, code extraction, Persian input and retry behavior have host coverage only. The optional Linux socket transport still performs synchronous requests. The worker integration targets native SunlightOS.

### Native screenshots

[Workspace](OWL-UI-02/workspace.png) · [Conversation and activity strip](OWL-UI-02/chat.png) · [Knowledge question](OWL-UI-02/question.png) · [Activity](OWL-UI-02/activity.png) · [Copied reply](OWL-UI-02/copy.png) · [Review position](OWL-UI-02/review.png) · [Light](OWL-UI-02/light.png) · [Maximized with compact navigation](OWL-UI-02/maximized.png) · [Baseline Monitor](OWL-UI-02/baseline-monitor.png) · [Final Monitor](OWL-UI-02/monitor.png)
