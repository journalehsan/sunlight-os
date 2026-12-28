# SUNAPP-MIGRATION-01 — Optional Application Distribution

**Status: BLOCKED / inventory complete.** The repository contains independent
SunApp bundles and an official registry path, but native installation,
discovery, execution, and reboot persistence are not qualified. The migration
gate therefore remains closed and no bundled application is removed.

## Migration gate

The prerequisite is successful native online installation through `sunpkg`,
followed by discovery, functional execution, and persistence after reboot. The
current evidence in `SUNAPP-REPO-02.md` and `SUNAPP-INSTALL-01.md` is hosted or
partial: native SSH authentication failed, the staged and installed DevVM
payloads differed in the recorded run, and the private FAT home backend cannot
preserve executable modes. These are release blockers, not evidence that an
application is safe to remove.

## Candidate inventory

| Application | Package ID | Bundle/source | Runtime | Current base state | Registry/native state | Decision |
|---|---|---|---|---|---|---|
| Git | `org.sunlight.helios.git` | `Git.sunapp/`; `tools/build_helios_git.sh` | Helios | Embedded at `/Applications/Git.sunapp` | Published reference; native install not qualified | Keep bundled |
| btop | `org.sunlight.helios.btop` | `Btop.sunapp/`; `tools/btop-*` probes and recipes | Helios | Embedded at `/Applications/Btop.sunapp` | Package metadata and hosted checks exist; native install not qualified | Keep bundled |
| DOS Navigator | `org.sunlight.chronos.dos-navigator` | `DosNavigator.sunapp/`; `tools/dos_navigator_prepare.py`, `tools/dos_navigator_package.py` | Chronos 386 | Embedded at `/Applications/DosNavigator.sunapp` | Bundle validation exists; registry/native installation not qualified | Keep bundled |
| DOS Mines | `org.sunlight.chronos.mines` | `SunlightMines.sunapp/`; Chronos runtime | Chronos 8086 | Embedded at `/Applications/SunlightMines.sunapp` | Local bundle only; registry/native installation not qualified | Keep bundled |

Kronos Shell and the Chronos runtime remain base-system components. They must
not be migrated as application payloads because other DOS applications depend
on them.

## Bundled application inventory

The static RAMFS currently contains these application bundles:

| Classification | Bundles | Evidence |
|---|---|---|
| Essential system component | `ChronosDosShell.sunapp`, `WiseOwl.sunapp`, `StartupOne.sunapp`, `StartupTwo.sunapp` | RAMFS entries and boot/service startup paths |
| Default desktop or supported application | `ChronosFileLab.sunapp`, `Qalculate.sunapp`, `SunlightCanvas.sunapp` (feature-gated), `VoiceRecorder.sunapp`, `SunlightScene.sunapp` | RAMFS and application manifests; some are feature-gated or probe fixtures |
| Optional SunApp candidates | `Git.sunapp`, `Btop.sunapp`, `DosNavigator.sunapp`, `SunlightMines.sunapp` | Root bundles plus static RAMFS entries |
| Development/experimental | `elf-*.sunapp` fixtures, `ChronosMzLab.sunapp`, `WiseOwlWelcome.sunapp`, `SunlightEmpires.sunapp` | Debug/fixture paths, probes, or experimental manifests |

The inventory includes application-specific executables, resources, icons,
licenses, and launcher/discovery metadata. Candidate bundles are referenced by
`sunlight-fs/src/ramfs.rs`; Git also has shell compatibility handling in
`sunshell/src/main.rs`. DOS Mines is additionally referenced by
`sunlight-chronos/src/main.rs`. These references must be removed together only
after the corresponding installed SunApp has passed qualification.

## Source organization and reproducibility

The existing root-level `*.sunapp` directories are the source of truth and
must remain in place for the current build contract. They contain manifests,
payloads, icons, licenses, README files, and local patches. Build recipes are
under `tools/`, including the Git, btop, and DOS Navigator recipes. A future
cleanup may introduce a dedicated `packages/sunapp/` source tree, but moving
these directories now would change `include_bytes!` paths and invalidate the
current image build without improving qualification.

Each published package must retain its pinned upstream version, source digest,
local patch set, license/redistribution record, runtime and permission
metadata, and immutable artifact digest in the repository index.

## Required per-application sequence

For each candidate, run the sequence independently: build the bundle; validate
manifest, ABI, permissions, icon, licenses, and artifact digest; publish to the
signed registry; synchronize and install with native `sunpkg`; verify shell and
Vortex discovery; run a functional workload; reboot and verify persistence; then
build a fresh base image and confirm the application is absent. Only then may
the corresponding RAMFS entries, boot-seeded content, launcher entries, and
application-specific assets be removed.

## Measurements

The existing package qualification recorded 603 boot-resource entries and
84,149,969 bytes for its native release profile. Per-application ISO, RAMFS,
boot-seed, installed-base, boot-time, package-size, and runtime-memory deltas
are **NOT_RUN** for this migration because the native prerequisite failed.
Removing files from an ISO alone is not a RAM-savings qualification.

## Recommendations

1. Repair the DevVM deployment/SSH identity and qualify one user-scoped native
   install, starting with Git because a signed reference release already exists.
2. Resolve executable-mode preservation on the authenticated home backend and
   add the missing SM/UAC publication contract before system-scope claims.
3. Publish btop next, then DOS Navigator, then DOS Mines, one application per
   base-image cleanup and qualification cycle.
4. Keep Chronos Shell, shared Helios/Chronos runtimes, and required launcher
   infrastructure in the base image.

Machine-readable results are in `SUNAPP-MIGRATION-01-results.json`.
