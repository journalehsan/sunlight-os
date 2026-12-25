# SunlightOS security authority contract — Phase 0

Audit date: 2026-12-25. Source baseline: `f583ee9cb` plus the working
tree. [SUNLIGHT-SECURITY-ROADMAP-01](SUNLIGHT-SECURITY-ROADMAP-01.md)
is audit input. The matrix records existing enforcement; the decisions
and final proposal below do not describe shipped behavior.

## Clock evidence boundary

- **Current source:** [Clock operations](../architecture/clock-operations.md)
  describes the correction already in the checkout. Kernel `ClockPeer`
  derives the caller from live IPC and the active Account session. UAC
  decides which review is required. Managed `timed` alone can step UTC
  and obtain `OPEN_TIMED`. VFS checks the exact `/state/timed.cfg` path
  on the trusted state mount, including during resolution. `timed`
  writes and syncs the one-byte value before applying it to the scheduler.
- **Hosted evidence:** source fixtures cover clock CLI parsing, schedule
  suppression while disabled and NTP validation. They do not exercise live
  `ClockPeer`, authenticated VFS open, persistence or prompt input.
- **Earlier native evidence:** installed and running generation 19
  (`8174204a66eb`) rejected the first state write. The console prompt
  did not echo; Escape cancelled, wrong credentials returned error 10,
  and approval stepped UTC to `1798186900`. Explicit NTP restored
  `1798186934`, with automatic sync on, UTC zone and no RTC update.
  SSH refused interactive review; direct forced NTP was denied.
- **Unknown:** native behavior of the correction. The
  [shutdown record](../architecture/shutdown-generation-19.md) identifies
  staged build `dc9917736548`; a built payload is not an installed
  result. The source adds SSH eligibility for a recognized SSH worker
  origin and service-backed stdin/stdout under `ssh_dev`; that check
  does not demonstrate a working remote prompt. No corrected schedule
  write, reload or SSH authorization is established. The later SSH Account
  read failure is a separate observation. Generation 18 remains the
  recorded rollback, with restore untested.

## Authority and enforcement matrix

**Current source** applies to the authority and enforcement columns.
For clock configuration, “clock peer” means the real synchronous IPC
caller with active, unexpired Account membership, matching live UID/GID,
a live original login participant and the original UAC issuer.
[`ClockPeer`](../../kernel/src/arch/x86_64/syscall.rs#L15847) also
verifies the live UAC → `timed` call at `timed`. The terminal bit
classifies the console or feature-gated SSH descriptor path; arbitrary
descriptor claims in the request do not count. Foreground byte input and
no echo are client behavior. A graphical clock review path is missing.

| Operation and entry | Trusted requester; authentication and approval | Scope, lifetime and enforcement | Existing evidence |
| --- | --- | --- | --- |
| Local login: TTY sign-in → UAC `AUTH_PASSWORD_SESSION_OP` → sessiond `SESSION_CREATE` / `SESSION_CREATE_TTY` | Before login, trusted TTY is the requester; username selects the candidate account. UAC verifies the local passwd/shadow credential and resolves UID and primary GID. No separate administrator approval. | Kernel binds the login proof to UID/GID, the actual recipient and issuer, process incarnation, address-space generation and reply delivery. Deadline is mint tick + 500; proof is consumed at authorized registration or reattachment. Sessiond checks the trusted TTY sender and credentials; kernel registers a session ID/epoch and activates a new session on initial launch commit. Session lifetime is separate from proof lifetime. See [login trace](../architecture/sunlight-boot-login-arch-audit.md#5-login-input-and-authentication). | **Hosted evidence:** [shadow verifier tests](../../services/sunlight-uac/src/auth.rs) and [broker registration and suspension fixtures](../../kernel/src/capability/broker_session_tests.rs). **Earlier native evidence:** generation 18 Other login reached the desktop as `1000:1000` with `/home/user`. **Unknown:** complete descendant settlement and concurrent-user isolation. |
| RunAs command: `runas --user LOGIN /bin/COMMAND ...` → UAC → kernel Account broker/spawn | Opt-in `SUNLIGHT_RUNAS_QUALIFICATION=1`; missing in ordinary Alpha and compatibility. Kernel attests the immutable frontend, real caller, active matching admin session, live participants and primary native console. UAC verifies a fresh local `0:0` password and resolves a named ordinary target. Graphical, nested PTY and SSH command admission are closed. | One delivered launch ticket for that requester, session generation, issuer, exact embedded applet and target UID/GID. The kernel consumes it before construction, validates argument form, and rechecks the 500-tick deadline and session launch revision at publication. Child gets target credentials for its lifetime; VFS enforces ordinary operand access. Parent credentials are unchanged. See [RunAs trace](../architecture/sunlight-uac-vfs-02.md). | **Hosted evidence:** [RunAs ledger](../architecture/sunlight-uac-vfs-02-results.json) records broker and policy checks. **Earlier native evidence:** opt-in disk console passed on KVM and TCG; [later fixture](../architecture/sunlight-uac-vfs-03-results.json) covered ticket replay, expiry, requester exit and issuer restart. Remote refusal was tested in live fixtures; installed SSH was not qualified. |
| Manual UTC: `tzutils --set-utc SECONDS` → UAC `AUTHORIZE` → `timed SET_MANUAL_UTC` | Clock peer plus interactive terminal classification. UAC requires fresh caller reauthentication for a `0:0` requester; otherwise it asks for the UID 0 account credential. The submitted credential approves the requested timestamp. See [UAC policy and verifier](../../services/sunlight-uac/src/bin/clock_authorize/mod.rs). | One operation and value in the live call chain; no reusable token. `timed` checks the chain before dispatch; kernel syscall 97 checks managed service identity and valid UTC range (2000–9999). Only running UTC is stepped; monotonic time, RTC and timezone are untouched. | **Hosted evidence:** CLI parsing and shared shadow verifier fixtures; no end-to-end manual authorization fixture identified. **Earlier native evidence:** generation 19 console approval, cancellation and wrong-password refusal. **Unknown:** corrected SSH flow and lifecycle refusal on a source-matched payload. |
| Scheduled NTP: `tzutils --automatic on/off` → UAC `AUTHORIZE` → `timed SET_AUTOMATIC` | Clock peer. Active session suffices for value 0 or 1; no fresh password or terminal requirement. Settings displays status; that display is not the policy gate. | The live call authorizes a single setting change. The persisted setting survives the caller; later scheduled attempts use `timed`'s own authority. [`timed`](../../services/timed/src/main.rs#L143) and [VFS](../../services/vfs_server/src/directory.rs#L452) enforce the persist-before-apply route and file scope. | **Hosted evidence:** [disabled schedule test](../../services/timed/src/state.rs#L208) and CLI parsing. **Earlier native evidence:** generation 19's first write failed. **Unknown:** successful corrected persistence and reboot readback. |
| Explicit Sync now: Settings or `tzutils --sync` → `timed SYNC_NTP` | Ordinary request: an endpoint caller; `timed` requires no Account identity, password or approval. Forced request: `timed` requires the clock-peer chain; UAC's `AUTHORIZE` handler accepts the exact force flag with an interactive administrator credential. The shipped CLI's force option goes directly to `timed`, so it is refused; an interactive force frontend is missing. | One immediate attempt; no grant or schedule toggle. `timed` owns backoff, sample validation and step bounds; force clears backoff and uses the force bound. Kernel still limits stepping to the managed image. | **Hosted evidence:** NTP validation and client status fixtures. **Earlier native evidence:** ordinary sync and direct-force refusal in generation 19; [controlled NTP qualification](../architecture/sunlight-time-y2038-01a.md) covers time behavior on an earlier payload. **Unknown:** authorized force end to end on the corrected build. |
| Protected Note save: **missing**. Note's existing Save/Save As calls [`save_to_file_atomic`](../../helios-note/src/core/buffer.rs#L185). | Only ordinary process credentials reach filesystem enforcement. Note attempts temporary write and rename and can fall back to a direct write. No protected Note requester, review, approval or grant exists. | Ordinary filesystem and VFS checks still apply. The opt-in [VFS consent fixture](../architecture/sunlight-uac-vfs-03.md) is for a lowercase leaf and up to eight bytes on dedicated tmpfs. It cannot authorize Note. A protected save would need VFS to consume one approval for immutable staged bytes, pinned parent, exact leaf, mount and expected destination identity/version in the same transaction. Redirects, changed targets and a different Save As target require refusal or fresh review; no direct-write fallback on that path. | **Hosted evidence:** Note's ordinary temp-file save tests only. **Earlier native evidence:** opt-in fixture create/replace/mkdir, expiry, replay and stale-target cases, not Note. **Unknown:** native protected Note save; there is no operation to qualify today. |

## Proposed authority decisions

Authority should derive from kernel-authenticated execution identity.
UAC owns credential verification and operation-specific approval;
sessiond owns session lifecycle. The kernel vouches for live provenance
and enforces privileged mechanisms; the resource owner (`timed`, VFS,
or the kernel launcher) enforces scope at admission. UI labels and
endpoint discovery are insufficient. If a required participant or check
is unavailable, deny the protected operation.

| Decision | Current source | Proposed semantics for later adoption |
| --- | --- | --- |
| Stable AccountId and UID/GID | Local passwd/shadow names resolve to numeric UID and primary GID; kernel sessions track numeric credentials and an ID/epoch for the session. No stable AccountId distinct from those values was found. | Give each account a persistent opaque ID that survives rename and credential replacement. Keep UID/GID for process and POSIX storage compatibility. Key policy and audit to AccountId; resolve names through the account store. |
| UID reuse | Numeric ownership outlives processes. Session epochs and process incarnations fence old authority; they do not change inode ownership. | Tombstone retired IDs and reserve their UIDs. Allow reassignment only after explicit, auditable retirement and migration of persistent ownership and bindings, including offline storage. Until then, no UID reuse. |
| Account lifecycle and credential state | Local verification checks a named hash; it does not establish a complete account disable, expiration or lockout policy. A suspended session is a separate kernel state. | Distinguish active/disabled/expired/deleted accounts from valid/locked/expired/replaced credentials. An account shutdown denies every credential and revokes its sessions and grants. A credential lock or expiry denies use of that credential; invalidate approvals derived from it. Require fresh login after password replacement or compromise rather than silently retaining old assurance. |
| Supplementary groups and roles | Account snapshots parse group membership, but effective VFS checks use UID, primary GID and other bits. Administrative checks are operation-specific numeric rules. | Use supplementary groups for resource access and separately assigned roles for administrative actions. Membership alone confers no admin role. Treat group or role removal as an authority change at the next enforced operation. Phase 0 propagates neither. |
| Revocation | Kernel checks session owner, ID/epoch and expiry; suspension drops session Account grants, and revoke/expiry removes the session. Recipient and issuer retirement and exec have grant-specific cleanup. Clock callers are checked at IPC admission; issued child credentials and completed effects are not rolled back. | Scope approvals to their recipient and exact operation, with an explicit deadline and live session/authority check at admission. Lock invalidates outstanding protected approvals; resume does not revive them. Logout, disablement, credential revocation or a relevant role change invalidates affected authority and triggers retirement where needed. Define when retirement completes separately from when new operations stop. |

## One implementation proposal: require the exact manual UTC administrator identity

**Current source:** manual UTC classifies a `0:0` requester as an
administrator, but its alternate approval selects any UID 0 record and
checks the verified tuple only against that record. That also allows a
UID 0 record with a nonzero primary GID to supply the approval. The
[RunAs verifier](../../services/sunlight-uac/src/bin/runas_authorize/mod.rs#L52)
requires `0:0` both in account resolution and in the verified result.

**Proposal:** in UAC's manual UTC path, require the resolved and verified
administrator tuple to be exactly `(0, 0)` for both reauthentication and
approval of an ordinary requester. Keep the existing synchronous call
and timestamp scope. This is a credential predicate change; it needs no
grant, ABI, frontend, VFS or schedule changes.

**Expected negatives:** reject a matching password for a `0:nonzero`
account, a mismatched verified tuple, an ordinary user's own password
as administrator approval, and missing or incorrect credentials. No
manual request should reach `timed` in those cases. Regression cases:
cancelled or unsupported review, direct `SET_MANUAL_UTC`/syscall 97
from a client, stale session or ended call before admission, and a UTC
value outside the kernel's allowed range must leave UTC unstepped.

**Unknown — native qualification required:** on the exact candidate
payload, prove one console UTC step for valid `0:0` self-reauthentication
and one for a regular requester with valid `0:0` approval; exercise the
negative cases above and verify no echo or unintended step, with RTC,
monotonic time and automatic policy unchanged. Qualify the corrected
`ssh_dev` prompt on the supported foreground path (including refusal
with redirected streams or no live session). Separately qualify the
queued schedule fix: authorized on/off, denied unrelated state access,
write/sync failure without applying the new running value, and persisted
readback after restart and reboot. Confirm ordinary Sync now still works
with scheduling off and leaves it off. No native actions were performed
for this audit.
