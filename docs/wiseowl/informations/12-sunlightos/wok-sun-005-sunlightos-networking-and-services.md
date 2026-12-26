# SunlightOS Networking and Services

- **Document ID:** `WOK-SUN-005`
- **Domain:** SunlightOS Architecture and User-facing Capabilities
- **Subdomain:** networkd, resolved and net_server
- **Short description:** Describes the documented separation between network hardware, protocol stack and configuration.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Kernel frame transport, net_server, networkd, resolved, DNS, IPv4 scope and graceful degradation.

## Main content

The documented network split gives the kernel NIC and frame transport responsibilities, `net_server` the smoltcp TCP/IP stack and sockets, `networkd` interface configuration and route policy, and `resolved` DNS configuration plus the generated `/etc/resolv.conf` view. `networkd` is a control plane; it does not itself own raw frames or the live smoltcp stack.

The v0 documentation covers IPv4 and in-memory configuration. It describes graceful degradation when a dependency is absent, but a fallback value should be labeled as fallback rather than current managed state. A successful `networkctl` listing, DNS configuration and HTTP fetch are separate observations.

## Definitions and terminology

**net_server:** documented SunlightOS TCP/IP service. **networkd:** interface and route configuration service. **resolved:** DNS configuration service. **Effective state:** values observed from the component that owns live operation.

## Practical examples

When diagnosing `fetch`, check device presence, interface state, route, resolver state, transport connection and TLS/HTTP separately.

## Related concepts

IP; TCP/UDP; DNS; services; capabilities; VFS.

## Source references

- [`networkd.md`](../../../networking/networkd.md)
- [`resolved.md`](../../../networking/resolved.md)
- [`ownership-boundaries.md`](../../../architecture/ownership-boundaries.md).

## Limitations and uncertainty

The networking documents label several features as v0 or future work. They do not establish Wi-Fi, VPN, enterprise DNS, broad firewall policy or universal network reconfiguration.
