# SunlightOS installed filesystem hierarchy

Runtime mountpoints follow the [VFS mount identity contract](VFS-MOUNT-ID-01.md).
The installation manifest and fstab identify sources and targets.
The service assigns an independent identity on each publication.
A reused target does not restore an old mount reference.

This contract applies to the installed namespace. Repository crates and host
build directories do not determine runtime paths. The primary reference is
[OpenBSD hier(7)](https://man.openbsd.org/hier.7); the desktop discussion uses
[Apple's filesystem domains](https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/FileSystemOverview/FileSystemOverview.html)
as a design reference. This decision keeps a distinct base system and does
not require merged /usr or an imitation of the Linux root.

| Path | Role and current decision |
| --- | --- |
| `/bin` | Native shell and essential, public commands. Existing service/helper paths in this directory are transitional. |
| `/sbin` | Essential administration and the existing bootstrap names. Keep outside the default lookup while it also exposes service entrypoints. |
| `/boot` | Existing protected boot attachment. The hybrid ISO's own `boot/` and `EFI/` trees are separate firmware media paths. |
| `/dev` | Device interfaces where the existing ABI supplies them. Do not create a conventional directory solely to mirror other systems. |
| `/etc` | System configuration and existing service units. Keep policy and mount ordering. |
| `/home`, `/root` | UID-scoped homes and administrator home. Current boot seeding and mounted user data retain their existing owners. |
| `/mnt` | Temporary/device attachments under the StorageCtl and VFS contract. |
| `/tmp` | Volatile scratch space. Never add it to default command resolution. |
| `/usr/bin`, `/usr/sbin` | Public nonessential commands and administration respectively. Paths are installed in the trusted base namespace. |
| `/usr/lib`, `/usr/libexec` | Runtime libraries and private command helpers respectively; inventory and migrate helpers individually. |
| `/usr/share` | Shared resources and documentation. Existing resource namespaces retain their live consumers. |
| `/usr/local` | Future local install prefix. Keep out of the default PATH until its provisioning and trust contract are established. |
| `/var` | Variable system data. Do not move or reclassify the reserved `/state` mount as part of this decision. |
| `/run` | Volatile runtime endpoints and session state, including the existing private Wayland runtime namespace. |
| `/proc`, `/sys` | Existing Helios virtual ABI where supported. They need not be ordinary RAMFS directories. |
| `/state`, `/srv`, `/system`, `/tests` | Existing SunlightOS paths. Preserve mounts, policy and fixture consumers until their individual audits. |

`/Applications` is already a SunApp discovery root. Keep it. Assess
`/System/Applications` only if a system/user catalog split has a concrete
controller and duplicate-ID policy. Prefer existing service units plus
`/usr/libexec` to a parallel `/System/Services`; prefer `/usr/share` and
bundle-local resources to a redundant `/System/Resources`. Do not create
`/System/Compatibility` instead of an ABI-driven Helios migration. None of
these four uppercase system subtrees is needed for the public CLI cleanup.

SunShell's default order is `/bin:/usr/bin:/usr/sbin`. An administrative
directory describes intended use. Privileges still come from the existing
process, service and capability checks.
