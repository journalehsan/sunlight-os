# SUNAPP-LAUNCH-01 — Unified Application Launching and Dynamic Desktop Shortcuts

[Large executable launch](../architecture/GEEKBENCH-01B.md) preserves
SunExec admission. Format 1 terminal bundles can opt into the bounded
Helios gnu-x86_64 profile. Manifest inspection checks a candidate header.
Execution still requires authorized opens and a pinned sibling interpreter.
The 96 MiB copied-file bound gives no new registry or console privileges.
The kernel can stage large inputs without a contiguous physical run.
Manifest discovery alone does not establish graphical activation.

**Status: PARTIAL.** This slice completes the shared launch boundary for
validated SunApps and user-owned `.desktop` references. It does not claim a
native DevVM UI qualification or completion of the older fixed Vortex catalog
and dock layout.

## Shared launch behavior

`sunlight_libc::sun_exec` remains the only application execution path.
`sun-open` now dispatches through it for:

- ordinary files through the existing MIME associations;
- ordinary directories through Files;
- valid format-1 `.sunapp` directories through their manifest runtime and
  entrypoint; and
- executable files after the existing executable-bit check.

Relative bundle paths such as `./Calculator.sunapp` are normalized against the
authenticated process working directory. The bundle suffix alone never grants
execution: the manifest, runtime, entrypoint, and executable payload still
have to validate. Native format-1 bundles now forward bounded arguments to the
manifest entrypoint through the normal spawn contract.

## `.desktop` contract

SunlightOS accepts a strict, documented subset of Desktop Entry:

```ini
[Desktop Entry]
Type=Application
Name=Calculator
Exec=sun-open /Applications/Calculator.sunapp
Icon=calculator
Terminal=false
X-Sunlight-AppId=org.example.calculator
```

The parser requires one `[Desktop Entry]` section, `Type=Application`, and one
`Exec=` value. It rejects duplicate keys, unsupported field codes, control
characters, shell metacharacters, and shell interpreter targets. `Exec` is
tokenized and passed to the typed launcher; it is never evaluated by a shell.
`X-Sunlight-AppId` is presentation metadata and does not grant authorization.

`sunlight_libc::app_shortcuts` validates absolute, traversal-free targets and
renders the same contract for user-owned shortcut files. Shortcut files are
references only; deleting one cannot delete its target.

## Ownership and limits

The kernel `exec` policy is unchanged. Installer publication, application
catalog ownership, UAC/SM authorization, and State Storage remain in their
existing owners. The Vortex Start Menu still contains legacy static entries,
and the Dock still has a fixed default pin array; migrating those consumers to
the live catalog and persistent per-user preferences requires the pending
catalog service and native State Storage integration.

## Qualification ledger

| Area | Result | Evidence / limitation |
|---|---|---|
| Strict Desktop Entry parser | **PASS** | `cargo test -p sunlight-libc --lib --target x86_64-unknown-linux-gnu --locked desktop_entry` |
| Shortcut renderer and target validation | **PASS** | `app_shortcuts` unit tests in `sunlight-libc` |
| Shared SunApp manifest validation | **PASS** | Existing `sun_exec::bundle_inspection` and presentation tests |
| `sun-open` hosted compile | **PARTIAL** | Type-check reaches the existing no-global-allocator link limitation for this freestanding binary on the Linux host target |
| Files/Vortex hosted compile | **PASS** | Existing host checks remain green after shared resolver changes |
| Native GUI launch and terminal behavior | **NOT_RUN** | Requires a deployed, matching DevVM payload and desktop-ready guest |
| Dynamic Start Menu catalog refresh | **BLOCKED** | No authenticated catalog service endpoint is wired into Vortex |
| Persistent per-user Dock pins and ordering | **BLOCKED** | Existing shell still owns a fixed default pin array; State Storage preference integration is pending |
| Native screenshots and performance measurements | **NOT_RUN** | Protected DevVM was not modified for this slice |

## GNU startup profile

[GEEKBENCH-01](../architecture/GEEKBENCH-01.md) adds an explicit terminal
Helios profile for unmarked GNU PIE headers. SunExec retains its system
bundle, owner, mode and executable checks. The kernel checks the acquired
image and exact interpreter independently. A user-installed executable can
run through the shell's ordinary executable path. User bundles still cannot
use the system-only Terminal console activation contract.
