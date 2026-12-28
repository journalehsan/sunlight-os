# SUNAPP-AUTH-AUDIT-01 — Independent installer, capability and lifecycle audit

**Disposition: PARTIAL.** The current source has an operational per-user installer in `sunpkg`; it does not have an operational SunApp installer service or system-wide publication contract. Preserved native evidence proves successful per-user Git installation in disposable generation 64 and protected generation 61. The recovery milestone fixes the confirmed exit-status race by marking remote SSH shell children as retained waiters; delayed SSH EOF/channel close still requires native reproduction after rebuilding the disposable guest.

This audit is read-only with respect to the protected VM. Generation 60 was not booted, deployed, repaired, or modified. Preserved generation 61 and disposable generation 64 logs were used as evidence.

## Findings

| ID | Finding | Classification |
|---|---|---|
| F-01 | `sunpkg` performs local per-user installation directly through ordinary authenticated-user VFS operations. | CONFIRMED |
| F-02 | No operational SunApp installer service is registered. `ipc::sunapp_install` is only a versioned wire type and tests. | CONFIRMED |
| F-03 | `sunpkg --system` and remote system install fail closed because the UAC-bound installer contract is absent. | CONFIRMED |
| F-04 | `sunlight-sm` is a protected-path storage broker, not a package publisher; its whitelist excludes both application scopes. | CONFIRMED |
| F-05 | Per-user Git installation, execution, and persistence passed in preserved native evidence. | CONFIRMED |
| F-06 | Per-user failed-transfer cleanup is incomplete: a failed copy can leave a staging tree and the next attempt refuses the abandoned transaction. | CONFIRMED from source; native cleanup qualification NOT_RUN |
| F-07 | Dynamic application registration is not implemented by the install path. `sunpkg list` scans directories; no installer registration service is called. | CONFIRMED |
| F-08 | In the final Gen61 boot, the shell exited code 0 and the scheduler reaped it before Session Manager's nonblocking observer recovered the status. | CONFIRMED |
| F-09 | The SSH channel remained open until the verifier disconnected; the exact close/EOF cause after the lost status is not proven. | UNKNOWN; lifecycle race is SUSPECTED as a contributor |
| F-10 | The final Gen61 SSH failure was caused by FAT/State corruption. | UNKNOWN; current boot evidence does not support that cause, and the prior State incident is separate |

## Actual architecture and call paths

```text
local bundle
  -> sunpkg CLI (sunlight-utils/src/sunpkg.rs)
  -> NativeFiles::install
  -> install_native(User, source)
  -> resolve source + inspect Manifest/payload
  -> account::home_path + getuid + owner/type checks
  -> mkdir ~/Applications
  -> copy_tree_no_replace(source, .sunpkg-staging-<bundle>)
  -> rename_no_replace(staging, <bundle>.sunapp)
  -> dir_sync(~/Applications)

signed repository bundle
  -> Repository::install
  -> trusted time + signed index/release + streamed artifact
  -> repository transaction extraction
  -> package validation
  -> install_native(User, extracted bundle)

system request
  -> sunpkg parser
  -> immediate "UAC-bound installer service is not present"
  -> no UAC grant, SM request, publication, or registration

retired path
  -> services/install_sunlightos
  -> compile_error!("Phase 6 simulation retired; no native guest installer is available.")
```

`sunlight-sm` registers `sm` and accepts controlled read/write/mkdir/remove requests, but only under its static protected-path whitelist. Its service unit has `Capability=logging`; `sunlight-kv` receives `storage-admin`. Kernel service-capability assignment gives `StorageAdmin` to root `storagectl`, not to a user `sunpkg` process. There is no installer endpoint in the service table and no call from `sunpkg` to `sunapp_install`.

The intended `InstallRequest` state machine (`Requested` through `Registered`/`Completed`) therefore documents a future boundary, not an active implementation. Previous reports that described both scopes as stubs are superseded for user scope by the current `install_native` implementation; system scope remains unavailable.

## Capability and token audit

The active user path does not use a UAC/SM capability token. Authorization is the authenticated process identity plus ordinary VFS credential checks, with the destination derived from the authenticated home rather than accepted from the command line. Consequently token issuer, recipient, delegation, expiry, and revocation are **N/A** for that path. The process and file descriptors still have normal process lifetimes, but there is no transaction lease or restart recovery record.

| Operation | Caller identity | Issuer / recipient | Rights and scope | Lifetime / revocation | Result |
|---|---|---|---|---|---|
| Read local source bundle | authenticated user UID | kernel/VFS credentials; no capability token | read source path; source is canonicalized and inspected | process/file-descriptor lifetime; normal close | PASS in native Git install |
| Create user staging directory | authenticated user UID | kernel/VFS credentials; no token | create only under owned `~/Applications` | no transaction lease; abandoned stage persists on failure | PASS for success; cleanup gap confirmed |
| Write staged payload | authenticated user UID | kernel/VFS credentials; no token | ordinary mkdir/open/write through user-owned destination | descriptor lifetime | PASS in native Git install |
| Synchronize user publication | authenticated user UID | kernel/VFS `dir_sync`; no token | `~/Applications` directory | call-scoped; no recovery journal | PASS in preserved native run |
| Publish user bundle | authenticated user UID | kernel/VFS `rename_no_replace`; no token | same-parent no-replace rename into owned home scope | call-scoped; no revocation API | PASS in preserved native run |
| Failed-install cleanup | no separate owner/service | none | no automatic rollback or reconciliation in `install_native` | stale staging remains until explicit removal | CONFIRMED source gap |
| System-wide source/stage/write/sync/publish | would require authenticated installer identity | missing UAC grant and installer recipient | `/Applications` operation-specific rights absent | no grant lifetime or revocation contract exists | BLOCKED by missing capability contract |
| Application registration | none | no registration service/API call | no registration right or transaction state | no rollback on failure | NOT IMPLEMENTED |

Generic UAC/VFS consent facilities elsewhere in the tree do not prove installer authorization: no current caller requests a grant for SunApp publication, and no grant is scoped to bundle digest, destination, transaction, or publication operation. Broadening existing `storage-admin` or VFS rights would violate the ownership boundary and is not a corrective action.

Error propagation is also split by scope. User-path VFS errors are converted to bounded `sunpkg` diagnostics and a nonzero CLI result; there is no transaction-status IPC or retry/reconciliation channel. System scope returns the dedicated unavailable result before any operation. `sunlight-sm` itself returns bounded `REPLY_ERR` codes, but no installer caller reaches that endpoint. The SM unit restarts on failure, while no installer transaction exists to resume or cancel after a restart.

## Per-user versus system-wide readiness

### `~/Applications`

**Ready for the currently implemented path, with lifecycle gaps.** `install_native` derives the home from the authenticated account, requires the home and application directory to be owned by that UID, rejects an existing final bundle, uses a sibling staging directory, and publishes with same-parent no-replace rename followed by directory sync. The DevVM-03 evidence records a 15,411,200-byte signed Git artifact installed as `/home/user/Applications/Git-Repository.sunapp`, executed as `git version 2.56.1.sunlight-repo1`, and persisted across clean reboot in generations 61 and 64. This is an installation PASS, not an installation failure.

Remaining gaps are cancellation, automatic removal of partial stages, disk-full/error recovery, transaction journaling, dynamic registration, and broader native qualification. These do not invalidate the successful Git transaction.

### `/Applications`

**Unavailable; missing architecture.** The command rejects system scope before touching the filesystem. No installer service receives an authenticated identity, no UAC operation-specific grant is issued, SM does not whitelist `/Applications`, and no atomic publication or registration contract exists. This is a missing capability and service contract, not evidence of a FAT32 or VFS regression.

## Generation 61 SSH lifecycle analysis

The final failure is distinct from the earlier State-directory incident. The preserved serial snapshot shows:

1. PTY slot entered `closing=true`.
2. `sshl` emitted `process_exit_begin`, was marked finished with `code=0`, and was reaped.
3. Only later, after the TCP peer moved to `CloseWait` and PTY destruction, Session Manager logged `SSH2D retired pid=40 status=255`.

`services/sunlight-sessiond/src/ssh_shell.rs` polls `sunlight_libc::try_waitpid`, which uses `WAITPID_NOHANG`. The kernel scheduler retains finished children only when `ChildWait::Pending` is installed; the NOHANG probe does not install that pending state. The centralized scheduler reaper can therefore remove the finished process before the next Session Manager poll. Session Manager then falls back to `unwrap_or(255)`, producing a misleading status even though the shell exited successfully.

This proves the shell did **not** fail to exit. It proves an exit-status handoff/lifecycle race. It does not yet prove whether the lost status alone held the SSH channel open, whether PTY close ordering retained the channel, or whether an SSH transport waiter remained blocked. The serial evidence records the channel closing only when the verifier disconnected at roughly 32 seconds. No QMP block failure, State `BadFd`, or EIO was logged in that boot, so storage failure is not a supported explanation for this final SSH failure.

### Minimal reproductions

* Source-level lifecycle reproduction: spawn a child owned by Session Manager, let it exit, allow `reap_finished_processes` to run before `Shells::supervise`, then call `try_waitpid`. The observer receives an unknown-PID error, drops the record with status 255, and cannot recover the original exit code.
* Existing native reproduction: the preserved Gen61 final-verify serial snapshot contains the exact ordering above. The preserved disposable Gen64 post-reboot snapshot shows the same shell path retiring with status 0, demonstrating that the race is intermittent rather than an installation failure.
* SSH EOF reproduction remains **NOT_RUN** in an isolated instrumented build. The verifier deadline must remain unchanged while this is investigated.

## Evidence matrix

| Operation | Caller | Owner | Required rights | Actual rights | Result | Root cause | Reproduction | Proposed fix |
|---|---|---|---|---|---|---|---|---|
| Local user Git install | UID 1000 `sunpkg` | `sunpkg` + user VFS | read source, create/write/sync/rename under owned home | ordinary UID rights; owner checks passed | PASS native Gen61/64 | none proven | `sunpkg install <bundle>` in preserved runs | retain scope; add transaction cleanup/journal |
| Signed remote Git install | UID 1000 `sunpkg` | repository module then `sunpkg` | trusted time, signed index/artifact read, user publication rights | signature/time checks and user publication path passed | PASS native evidence | none proven | `sunpkg install git` after repository sync | keep current signed path; add failure cleanup |
| Interrupted user copy | UID 1000 `sunpkg` | `sunpkg` only | remove partial stage | no service/rollback owner | PARTIAL | stale stage can remain | inject copy/write error; next install reports abandoned stage | transaction journal plus owner-scoped rollback/reconciliation |
| System install | authenticated user request | no operational owner | UAC grant + installer + SM/VFS publication + registration | none | BLOCKED/denied | missing service contract | `sunpkg install --system ...` returns unavailable | implement narrow UAC-bound installer contract |
| Application registration | installer caller | no registration owner | scoped registration and rollback right | none | NOT_RUN/absent | no API/call in current path | inspect `InstallRequest::Registered`; no implementation found | define registration owner and transaction rollback |
| Gen61 shell exit | UID 1000 SSH session | Session Manager + scheduler | retained exit status and PTY/session close | shell code 0; status lost after reaping | FAIL | NOHANG observer races central reaper | preserved serial ordering | retained exit receipt or tracked reap watcher |
| Gen61 SSH EOF | UID 1000 SSH client | SSH/PTY/session transport | channel close and EOF propagation | channel stayed until client disconnect | UNKNOWN | downstream close ordering or blocked waiter | preserved final verifier timeout | add focused channel/PTY close instrumentation and regression |
| Gen61 storage cause | State services | VFS/FAT/SM | healthy State handles and storage | KV ready, no BadFd/EIO, QMP failures 0 | NOT SUPPORTED | prior State defect is separate | compare final boot logs | do not repair/blame storage without new evidence |

## Generation comparison

| Generation | Proven identity and condition | Installation evidence | SSH lifecycle evidence |
|---|---|---|---|
| 60 | original protected images restored byte-for-byte and stopped | no new qualification performed | original State directory defect remains; not used for causal claims about Gen61 EOF |
| 61 | protected recovery build; preserved failed images and logs | online signed Git install, functional Git workload, clean reboot persistence | final cold boot authenticated and completed `pwd`; EOF timeout after `exit`; shell code 0 was reaped before Session Manager status observation |
| 64 | disposable isolated build/runtime | online signed Git install, execution, persistence | post-reboot shell retirement logged status 0; no equivalent final failure in the preserved cycle |

The meaningful difference is runtime timing and lifecycle observation, not the generation number or a proven filesystem-image difference. Installed payload hashes matched during the Gen61 final verification. The evidence does not establish that the successful Git install caused the SSH failure.

## Corrective milestones

1. **SUNAPP-INSTALL-02:** implement the `sunapp_install` service boundary. Bind caller identity, scope, bundle identity/digest, staging path, transaction ID, cancellation, status, cleanup, and restart reconciliation. Keep per-user rights narrow and preserve fail-closed behavior.
2. **SUNAPP-SYSTEM-01:** add an operation-specific, one-use UAC grant for system publication. Bind it to authenticated session, bundle digest, destination scope, staging identity, recipient service, expiry, revocation, and service restart semantics. Add SM/VFS atomic no-replace publication without adding a general writable whitelist.
3. **SUNAPP-REG-01:** assign application registration to an existing owner or define a small scoped registration API. Roll registration back with failed publication.
4. **SSH-LIFECYCLE-01:** replace the untracked NOHANG observation with a retained exit receipt or a Session Manager-owned reap watcher. Complete PTY and TCP close before dropping the shell record, preserve the real exit code, and add a regression where scheduler reaping races observer polling.
5. **DEVVM-03B:** validate the lifecycle fix only in disposable VMs, comparing exact build/payload identities across Gen61-like and Gen64-like runs. Leave protected generation 60 untouched until separately authorized.

## Recovery implementation update

The remote `SSH_SHELL_SPAWN` path now marks the child `ChildWait::Pending` in
the kernel. Existing `waitpid` matching already includes the parent generation,
and the scheduler preserves a reaped slot while a live parent retains a pending
wait. This reuses the existing lifecycle contract without a PID-only cache or
an unbounded exit-status table. Focused host regressions pass for staging-tree
cleanup and installer wire validation; native SSH EOF qualification remains
pending on a rebuilt disposable DevVM.

## Validation performed

* `cargo test -p sunlight-utils --lib --target x86_64-unknown-linux-gnu --locked sunpkg`: 12 passed, 1 ignored.
* `cargo test -p sunlight-ipc --lib --target x86_64-unknown-linux-gnu --locked sunapp_install`: 3 passed, including expiry and request binding.
* `cargo test -p sunlight-sm --lib --target x86_64-unknown-linux-gnu --locked`: 6 passed.
* No protected VM boot, deploy, repair, rollback, or image overwrite was performed for this audit.

Primary evidence: `sunlight-utils/src/sunpkg.rs`, `sunlight-utils/src/sunpkg/repository.rs`, `ipc/src/sunapp_install.rs`, `services/sunlight-sm/src/main.rs`, `services/sunlight-sessiond/src/ssh_shell.rs`, `kernel/src/sched/mod.rs`, `sunlight-libc/src/lib.rs`, `docs/architecture/SUNLIGHT-DEVVM-03.md`, `docs/architecture/SUNLIGHT-DEVVM-03-results.json`, and preserved logs under `vm/incident-03-gen60/`.
