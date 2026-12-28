# SUNLIGHT-INSTALL-RECOVERY-01 — End-to-End Installation and Lifecycle Closure

**Disposition: PARTIAL.** This recovery pass implements the confirmed process
exit-status correction and closes abandoned per-user SunApp staging trees. It
also strengthens the typed installer wire contract with a system authorization
binding that is caller-, digest-, session-, transaction-, and expiry-aware. System-wide
publication remains fail-closed because no operational installer service is
registered and no UAC-bound SM publication operation exists in the current
native image.

## Implemented corrections

- `SSH_SHELL_SPAWN` children are marked `ChildWait::Pending` by the kernel.
  The existing generation-qualified `waitpid` path can therefore read the real
  exit code after scheduler resource cleanup, while slot reuse remains blocked
  until the parent consumes the receipt.
- `sunlight-libc::file_ops::remove_tree` removes owned nested staging trees.
  `sunpkg` invokes it after copy or atomic-publication failure, eliminating the
  abandoned-stage lockout on the next per-user install attempt.
- `ipc::sunapp_install` now exposes operation labels and an
  `InstallBinding::valid_for` check bound to authenticated caller PID and
  generation, session, transaction, bundle and destination digests, system
  scope, and expiry. It does not mint authority or bypass SM; it is the
  boundary the missing service must consume.
- Existing SunApp catalog UI compile errors were corrected narrowly so the
  native kernel build can continue through the current concurrent catalog work.

## Evidence

| Gate | Result | Evidence |
|---|---|---|
| Installer wire validation | PASS | `cargo test -p sunlight-ipc --lib --target x86_64-unknown-linux-gnu --locked sunapp_install` |
| Staging cleanup | PASS | `cargo test -p sunlight-libc --lib --target x86_64-unknown-linux-gnu --locked file_ops::tests::remove_tree_cleans_nested_staging_after_failed_install` |
| Sunpkg regressions | PASS | `cargo test -p sunlight-utils --lib --target x86_64-unknown-linux-gnu --locked sunpkg` |
| SM host regressions | PASS | `cargo test -p sunlight-sm --lib --target x86_64-unknown-linux-gnu --locked` |
| Kernel native compile | PASS | `CARGO_BUILD_JOBS=1 cargo check -p sunlight-kernel --target x86_64-unknown-none --locked` completed successfully after the embedded fixture allocator corrections. |
| Process exit status | PARTIAL | Source correction is implemented; native repeated-command and SSH status workloads are not yet rerun. |
| SSH EOF/channel close | NOT_RUN | Requires disposable guest rebuild and execution. |
| Per-user online install | PARTIAL | Preserved DevVM-03 evidence remains valid; no new guest run after this patch. |
| System-wide install/UAC/SM | BLOCKED | No registered installer service or UAC-bound SM publication contract exists. |
| Protected DevVM recovery | NOT_RUN | Generation 60 remains stopped and untouched. |

## Qualification boundary

The installed VM reports protected generation 60 and remains stopped. No
deployment, recovery, or image mutation was performed. A disposable VM must be
rebuilt from the corrected source before claiming native SSH, persistence,
resource-settlement, or installation results. System-wide installation remains
denied until an authenticated installer service consumes the binding above and
SM exposes an operation-specific, one-use publication capability.
