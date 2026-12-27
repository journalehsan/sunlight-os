# SunlightOS Platform Overview

- **Document ID:** `WOK-SUN-001`
- **Domain:** SunlightOS Architecture and User-facing Capabilities
- **Subdomain:** architecture and principles
- **Short description:** Summarizes the established SunlightOS architecture at a level useful for user questions.
- **Document version:** 1.1
- **Creation date:** 2026-12-26

## Intended knowledge scope

Local-first operation, capability-based security, Ring 0/Ring 3 ownership, services, applications and compatibility.

## Main content

SunlightOS is documented as a local-first operating system with capability-aware authority boundaries. Ring 0 owns privileged mechanisms such as memory, scheduling, interrupts, IPC transport, process credentials, capability enforcement, hardware access and ELF loading. Ring 3 owns services, policy, filesystem interpretation, networking protocols, sessions, desktop composition and applications where the ownership inventory assigns them.

The platform supports native SunlightOS applications and a Helios compatibility environment for selected Linux software. Application bundles, launch authorization, service identity and filesystem paths are distinct concerns. A repository architecture document is the source for platform-specific claims; a planned feature or a test fixture must not be presented as a general production capability.

## Development VM reference configuration

The DEVVM-01 reference configuration assigns 2048 MiB of guest RAM. This figure is a configuration budget, not an observation of free memory or a claim about a running installation.

## Definitions and terminology

**Ring 0/Ring 3:** SunlightOS privilege boundaries. **Capability:** authority associated with a live caller or service role. **Helios:** documented Linux compatibility environment. **SunApp:** third-party application bundle format. **Local-first:** core operation is designed to work without a remote model or service dependency.

## Practical examples

When explaining a feature, identify the owning component, the interface, the required authority and the evidence status. For example, a network control request and a TCP data path have different owners.

## Related concepts

Ownership; services; sessions; applications; filesystem hierarchy; Wise Owl.

## Source references

- [Repository reference](../../../architecture/sunlight-devvm-01.md)

- [`ownership-boundaries.md`](../../../architecture/ownership-boundaries.md)
- [`SunlightOS-Application-Architecture.md`](../../../apps/SunlightOS-Application-Architecture.md)
- [`WISEOWL_MERCURY_ROADMAP.md`](../../WISEOWL_MERCURY_ROADMAP.md).

## Limitations and uncertainty

The architecture is actively developed. This document does not claim production readiness for features whose source documents mark them as proposed, partial or unverified.
