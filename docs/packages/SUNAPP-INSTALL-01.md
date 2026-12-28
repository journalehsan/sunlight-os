# SUNAPP-INSTALL-01 — Secure Native SunApp Installation

**PARTIAL.** This change adds the first safe installation slice and a versioned
installer wire contract. `sunpkg install ... --user` now validates the selected
bundle, resolves the authenticated home directory, rejects duplicate bundle
names, copies the complete tree into a hidden staging directory, and publishes
with the existing no-replace rename primitive. System installation remains
fail-closed because the repository does not yet contain a UAC-bound SM
publication contract.

The recovery milestone tightens the user transaction: a failed recursive copy
or failed publication now removes the owned hidden staging tree before returning
an error. The kernel also retains an SSH remote shell's generation-bound child
wait receipt across scheduler reaping, so Session Manager can observe the real
exit code after a short-lived shell exits.

## Call paths

```mermaid
flowchart TD
    CLI["sunpkg install bundle.sunapp --user"] --> Parse["sunpkg parser"]
    Parse --> Validate["SunExec bundle inspection"]
    Validate --> Identity["authenticated home and UID lookup"]
    Identity --> Stage["sunlight-libc file_ops::transfer"]
    Stage --> Publish["VFS rename_no_replace"]
    Publish --> Discover["existing scoped list/discovery"]
    CLI2["sunpkg install bundle.sunapp --system"] --> Closed["fail closed: UAC/SM installer service unavailable"]
```

The request and status envelope is defined in `ipc/src/sunapp_install.rs`.
Caller identity is intentionally absent from the request payload; a future
service must derive it from authenticated IPC and bind it to the transaction.

## Existing contracts reused

- `sunlight_libc::sun_exec::bundle_inspection` validates the manifest, entry,
  runtime and payload architecture checks already used by inspection.
- `sunlight_libc::account::home_path` and the process UID identify the current
  user's trusted home directory.
- `sunlight_libc::file_ops::transfer` performs exclusive recursive copies and
  removes incomplete destination files on write failure.
- `rename_no_replace` prevents replacement of an existing application.
- `dir_sync` is requested after publication where the backend supports it.
- Existing listing behavior hides dot-prefixed staging entries.

## Qualification ledger

| Result | Evidence |
|---|---|
| **PASS** | `cargo test -p sunlight-utils --lib --target x86_64-unknown-linux-gnu --locked sunpkg` (6 package tests). |
| **PASS** | `cargo test -p sunlight-ipc --lib --target x86_64-unknown-linux-gnu --locked sunapp_install` (3 wire-contract tests, including expiry and request binding). |
| **PASS** | Hosted request validation rejects unsupported versions, scopes, missing sessions, and unterminated identity/path fields. |
| **PASS** | User installer path rejects duplicate bundle names and validates destination ownership before staging. |
| **PARTIAL** | User publication uses existing VFS primitives and now removes owned staging trees after copy/publication failure, but no native guest execution or persistence evidence is available in this checkout. |
| **BLOCKED** | System installation, UAC approval binding, SM-scoped publication, authorization expiry/replay, and protected-path regression remain blocked by the missing runtime service contract. |
| **BLOCKED** | DevVM native qualification remains blocked by the previously recorded build mismatch and SSH public-key rejection. |
| **NOT_RUN** | GUI discovery/launch, CLI execution of a newly installed bundle, cold reboot persistence, crash recovery, disk-full injection, cancellation, and resource measurements. |

## Security and durability limits

The user path does not accept a destination argument, checks the authenticated
home owner, rejects traversal through the existing manifest parser, and refuses
replacement. Staging is hidden from current listing code, and failed copy or
publication removes the owned staging tree. Restart reconciliation for an
abandoned staging tree still needs a dedicated installer service transaction
journal. `dir_sync` is best effort in the current client path; durable power-loss
guarantees are therefore **PARTIAL**.

No new kernel policy, SM whitelist entry, or privileged filesystem bypass was
added. The exact missing operation for system scope is an authorization-bound,
single-transaction publication capability owned by SM and minted by UAC.

## Remaining work before SUNAPP-REPO-02

Implement the installer service endpoint, bind one-use UAC grants to caller,
session, bundle identity, scope and staging identity, add SM's smallest generic
transaction publication operation, journal/reconcile interrupted installs, and
qualify the native DevVM matrix with a newly installed test bundle rather than
boot-seeded Git or btop.
