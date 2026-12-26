# Operating System Responsibilities

- **Document ID:** `WOK-OS-001`
- **Domain:** Operating Systems Fundamentals
- **Subdomain:** kernel, services and applications
- **Short description:** Provides a model for what an operating system coordinates.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Resource management, isolation, interfaces, services, applications and the distinction between mechanism and policy.

## Main content

An operating system coordinates programs that share a machine. It allocates CPU time and memory, exposes device and filesystem interfaces, isolates processes, handles faults and supplies common services. A kernel provides privileged mechanisms, while user-space services often implement policy, protocol logic and higher-level resource management.

The boundary is an architectural choice. A small kernel can move filesystem or networking policy into services, while retaining page tables, process credentials, interrupts and IPC transport in privileged code. Good documentation states who owns live state, how requests cross the boundary and what happens if a component is unavailable.

## Definitions and terminology

**Kernel:** the privileged core of an operating system. **User space:** code running with restricted privilege. **System service:** a long-lived program providing a shared function. **Resource:** a managed object such as CPU time, memory, a file or a device. **Isolation:** preventing one principal from bypassing another’s authority or state.

## Practical examples

For a service restart, identify the supervisor, the service’s endpoint, the state owner and the authority that may request the restart. This is more precise than saying “the OS restarts it.”

## Related concepts

Processes; system calls; IPC; scheduling; filesystems; capabilities.

## Source references

- POSIX Base Specifications: https://pubs.opengroup.org/onlinepubs/9699919799/
- Silberschatz, Galvin and Gagne, *Operating System Concepts*, 10th ed.
- SunlightOS service inventory: [`sunlight-runtime-services-inventory.md`](../../../architecture/sunlight-runtime-services-inventory.md).

## Limitations and uncertainty

Operating systems differ in whether a subsystem is kernel code, a privileged service or a library. This document gives a model, not a claim about every platform.
