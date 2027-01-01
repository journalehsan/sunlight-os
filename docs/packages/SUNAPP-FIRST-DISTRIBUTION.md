# SunApp-First Distribution Policy

**Status:** Project policy for new ports and future releases. Existing image
contents are historical inventory, not an exemption for new work. This policy
does not itself migrate an installed application or claim that every installer
and storage qualification gate has passed.

## Scope and placement

For a proprietary compatibility audit with unresolved packaging rights,
see [GEEKBENCH-00](../architecture/GEEKBENCH-00.md). Its manifest design
documents launch constraints only. No package is approved for publication.

- Distribute every newly ported third-party application as an independent
  SunApp bundle through the official repository. This applies to native,
  Helios, and Chronos applications, including command-line applications.
- Keep optional applications out of RAMFS, boot-seed resources, and the base
  system image. Do not add an optional application's executable, launcher,
  manifest, icon, private library, or other application resource to those
  surfaces. Package application-specific icons and resources with its SunApp.
- Admit only essential system components to the base image. The proposal must
  document the boot or system function that requires inclusion, its owner,
  dependencies, privilege and launch interface, and why installation after
  boot cannot supply that function. Review its placement against the
  [ownership boundaries](../architecture/ownership-boundaries.md),
  [runtime hierarchy](../architecture/sunlight-filesystem-hierarchy.md), and
  [installation mapping](../architecture/sunlight-installation-manifest.md).
  An application does not become essential merely because it is first-party,
  preinstalled today, or useful during development.

The base image continues to carry the minimum bootstrap, security, service,
and package-installation mechanisms whose documented dependencies require it.
Shared system assets with genuine system consumers remain system resources;
application-specific assets belong to the bundle. Existing boot-seeded
applications and their historical qualification records remain factual until
they are migrated under a separate, qualified change.

## Port → Build → Package → Qualify → Publish → Install

1. **Port:** Identify the upstream project and exact version, license and
   redistribution obligations, source and patches, target architecture,
   runtime/ABI, required services, and known compatibility limits. Keep
   system capabilities separate from bundle metadata.
2. **Build:** Provide a reproducible build recipe with pinned inputs,
   toolchain and dependencies, commands, patches, and output identity. Record
   how another maintainer can rebuild the release candidate.
3. **Package:** Produce an independent SunApp using the existing format and
   packaging path. Include the executable, required private dependencies,
   application-specific icons and resources, licenses, and a valid manifest
   with entry, runtime, architecture and compatibility metadata. Do not
   resolve private dependencies from another application's bundle.
4. **Qualify:** Exercise the actual packaged candidate through the existing
   installer and launch path. Record functional workflows, relevant ABI and
   security regressions, resource and lifecycle behavior, limitations, and
   the tested artifact digest. Host-only tests do not establish native guest
   qualification. Block publication when a required installation, storage,
   execution or authorization gate is unavailable.
5. **Publish:** Submit the qualified immutable artifact and its recipe,
   upstream/version, license, compatibility and qualification records to the
   official repository through its existing publication and review process.
   Follow the testing and stable channel policy; promote the tested content
   identity, never an untested rebuild.
6. **Install:** Use `sunpkg` and the existing authorized SunApp installation
   path. Verify repository trust, artifact integrity, installed identity,
   launch and persistence as applicable. Keep base image deployment and
   recovery on their separate system lifecycle.

Use the [SunApp package CLI](SUNAPP-PKG-01.md),
[installation contract](SUNAPP-INSTALL-01.md), and
[official repository](SUNAPP-REPO-02.md) as the current infrastructure and
qualification ledgers. Their partial or blocked results remain in force;
this policy does not bypass their security or durability gates. The
[Helios release policy](../Helios_LinuxCompat/Helios_ABI_Translation_and_Library_Shimming_Strategy_v2.md#9-testing-validation-and-release-policy)
defines the testing-channel observation and exact-artifact promotion rule.
