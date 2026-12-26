# Boot, Services and Interprocess Communication

- **Document ID:** `WOK-OS-003`
- **Domain:** Operating Systems Fundamentals
- **Subdomain:** startup and service topology
- **Short description:** Introduces boot sequencing and communication among operating-system components.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Boot loaders, initialization, supervisors, service registration, request/reply IPC, failure and readiness.

## Main content

Boot is a sequence of ownership transitions. Firmware or a boot loader loads an initial image; the kernel initializes hardware and memory; an init process starts user-space services; a supervisor tracks ordinary service units; sessions and applications start later. “Started” can mean an executable was spawned, an endpoint registered, a health check passed or a user-visible surface became ready. These are separate facts.

IPC needs a versioned message shape, bounded lengths, caller identity, timeout or cancellation semantics and a clear owner for each state field. A nameserver lookup finds an endpoint but is not automatically authorization. Service failure should leave dependent callers with an explicit unavailable or unknown result.

## Definitions and terminology

**Boot loader:** software that selects and loads an operating-system image. **Init:** the first user-space process or equivalent startup owner. **Supervisor:** a component that starts and monitors services. **Endpoint:** an addressable IPC destination. **Readiness:** the point at which a component can perform its advertised contract.

## Practical examples

A client can distinguish “service process exists” from “service is ready” by using a health or readiness operation. If the service disappears, the client should discard stale endpoint or generation data before reconnecting.

## Related concepts

Service management; IPC; dependency graphs; health; restart; session lifecycle.

## Source references

- POSIX `exec` and process interfaces: https://pubs.opengroup.org/onlinepubs/9699919799/
- SunlightOS service manager: [`sunlight-service-manager-03a.md`](../../../architecture/sunlight-service-manager-03a.md)
- SunlightOS runtime inventory: [`sunlight-runtime-services-inventory.md`](../../../architecture/sunlight-runtime-services-inventory.md).

## Limitations and uncertainty

Startup order and service names are operating-system specific. Source-level registration does not prove successful boot, and a process exit does not prove that all descendants settled.
