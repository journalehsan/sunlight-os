# Computer Systems as Layers

- **Document ID:** `WOK-GEN-001`
- **Domain:** General Computing
- **Subdomain:** system abstraction
- **Short description:** Explains how computing systems are understood as cooperating layers.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Foundational vocabulary for relating hardware, firmware, operating systems, libraries, applications and users.

## Main content

A computer system is a stack of abstractions. Hardware supplies mechanisms such as instruction execution, memory, devices and interrupts. Firmware and boot software initialize enough hardware to load an operating system. The kernel manages privileged mechanisms and exposes controlled interfaces. User-space services and libraries build higher-level behavior, while applications present task-specific functionality. Each layer hides some details but depends on contracts below it. A useful explanation names the layer that owns a behavior and the interface used across the boundary.

Abstraction reduces complexity, but it does not remove cost or authority. A file read may involve an application API, a library, a system call, a filesystem, a block device and storage media. A network request may cross application protocol, transport, IP routing, link framing and a physical or virtual interface. Diagnosis should follow the actual path instead of assuming that a visible feature owns every underlying step.

## Definitions and terminology

**Mechanism:** a capability or operation that makes behavior possible. **Policy:** a decision about when and how a mechanism may be used. **Interface:** a defined boundary between components. **Abstraction:** a simplified view that preserves selected guarantees. **Invariant:** a condition that must remain true.

## Practical examples

When a program cannot open a file, inspect the sequence “application → library → syscall → namespace/permission check → filesystem → device”. The first layer that reports failure is evidence, while successful compilation only proves a build step.

## Related concepts

Interfaces; ownership; privilege; observability; failure domains.

## Source references

- Intel, *Intel 64 and IA-32 Architectures Software Developer Manuals*: https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html
- Bryant and O’Hallaron, *Computer Systems: A Programmer’s Perspective*, 3rd ed.
- Repository ownership rules: [`ownership-boundaries.md`](../../../architecture/ownership-boundaries.md).

## Limitations and uncertainty

The exact layer split differs by operating system. A source diagram does not prove runtime wiring, and a documented interface does not prove that every implementation path uses it.
