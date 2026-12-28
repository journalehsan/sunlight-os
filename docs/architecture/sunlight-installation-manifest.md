# Runtime installation mapping

The [public utility table](../../sunlight-fs/src/utility_installations.rs)
is the shared mapping for this slice. Each row specifies the installed path
(including the executable name), the producer artifact name, and the kernel
symbol for the selected ELF. RAMFS projects each row as a root-owned
`0755` launch marker. The kernel resolver projects it as an exact path to
one existing embedded ELF. The markers are not executable ELF copies, and
their shebang-like bytes describe the producing image rather than turning
the native loader into a general shebang interpreter.

| Row family | Source build artifact | Execution and dependencies |
| --- | --- | --- |
| `free`, `mktemp`, `tree` | `sunlight-utils` workspace artifact staged under `target/x86_64-unknown-none/release/` (or the existing feature-specific embedded output) | Native multicall dispatch by basename. `free` reads existing sysinfo. `mktemp` uses ordinary filesystem authorization. `/usr/bin/tree` reads Directory V1 under the caller's identity. |
| `sunpkg` | The same `sunlight-utils` artifact | `/usr/bin/sunpkg` inspects SunApp manifests and lists application roots using ordinary VFS reads. See [SUNAPP-PKG-01](../packages/SUNAPP-PKG-01.md) for the installation contract gaps. |
| Network applets | `sunlight-net-utils` workspace artifact staged under the same release directory | Native multicall dispatch by basename. `ifconfig` and `ping` use the established `net` endpoint; `hostname` reads `/etc/hostname`; the remaining rows retain their placeholder behavior. No bootstrap dependency or new service registration. |

These rows are common base commands, applicable to desktop and server uses
of the seed. They keep UID and mode, argv dispatch and existing authority.
Installed filenames and suffixes are preserved. Existing kernel resolver
aliases are a migration boundary, including legacy paths used by direct
spawn and the `runas` /bin request path. They are not duplicate VFS files
or shell PATH entries. The elevation policy and identity tests do not gain
`/usr/sbin` as a prefix.

Both in-image RAMFS and the `SUNRES01` packer consume `INITRAMFS`. The
packer serializes modes/owners and deduplicates equal resources. It does not
pack the resolver's embedded ELFs. An actual file under a SunApp or admitted
mount takes the existing VFS executable acquisition route, which is a
separate installation form. The rest of the seed and service inventory
remain owned by the existing RAMFS, boot, service and application packaging.

Sunlight Shell uses the `sshl` artifact declared in
[sunshell/Cargo.toml](../../sunshell/Cargo.toml). Both boot resource profiles
install root-owned `0755` launch markers at `/bin/sshl` (canonical) and
`/bin/sh` (login and scripting alias). The numbered `/bin/sshlN` routes
are internal TTY and Terminal launch paths. The system leaves `ssh` available
for a future native SSH client; on the base image it is an unknown command
(status 127 in scripts).

A future SunFS consumer should resolve the staged artifact, preserve path,
type, owner and mode, and attach profile applicability, capability and
service requirements, ABI/loader provenance and explicit compatibility
metadata. Audit path-based authorization before converting a launch marker
to a disk ELF. Publish through the existing VFS owner with an admitted
mount, staging, validation, activation and a durable parent-directory
barrier. See the [SunApp installation contract](../audit/sunfs/sfs-3/sunapp-installation-contract.md)
and [storage readiness](sunlight-storage-persistence-02.md). There is no
new installer or package format in this milestone.
