# Kernel and User-space Ownership

- **Document ID:** `WOK-SUN-002`
- **Domain:** SunlightOS Architecture and User-facing Capabilities
- **Subdomain:** privileged mechanisms and service policy
- **Short description:** Records the main ownership boundaries used when answering SunlightOS architecture questions.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Memory, scheduling, IPC, VFS, networking, sessions, display, services, Helios and application ownership.

## Main content

The kernel owns scheduling, threads, virtual memory, interrupts, IPC transport, capability enforcement, process credentials, hardware access and ELF loading. It starts the bootstrap `init`, `vfs_server` and `tty_server` processes. `init` owns the bootstrap registry and starts `sunlightd`; `sunlightd` supervises ordinary service units; Session Manager owns session children.

VFS runtime authority is assigned to Ring 3 in the ownership inventory, while the kernel retains bootstrap images, transport and enforcement mechanisms. `net_server` owns the smoltcp TCP/IP stack over kernel frame transport; `networkd` and `resolved` own configuration and DNS policy. Display owns composition, window management and input routing; Vortex Shell owns desktop surfaces; SunShell owns shell command execution.

## Definitions and terminology

**Ownership boundary:** assignment of live state and policy to a component. **Bootstrap image:** embedded or early-started program bytes. **VFS:** virtual filesystem authority and namespace interface. **Service identity:** authenticated identity used for service admission.

## Practical examples

Before changing a subsystem, trace the normal entry point through dispatch to the owner of live state. A directory name or crate name alone is not enough evidence.

## Related concepts

Kernel; services; IPC; VFS; networking; Display; Session Manager.

## Source references

- [`ownership-boundaries.md`](../../../architecture/ownership-boundaries.md)
- [`sunlight-runtime-services-inventory.md`](../../../architecture/sunlight-runtime-services-inventory.md)
- [`sunlight-boot-login-arch-audit.md`](../../../architecture/sunlight-boot-login-arch-audit.md).

## Limitations and uncertainty

Ownership documents record source architecture and may include proposed migration paths. They do not by themselves prove that a path is active in every build profile.
