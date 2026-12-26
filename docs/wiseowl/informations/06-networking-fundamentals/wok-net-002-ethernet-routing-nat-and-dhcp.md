# Ethernet, Routing, NAT and DHCP

- **Document ID:** `WOK-NET-002`
- **Domain:** Networking Fundamentals
- **Subdomain:** local network configuration
- **Short description:** Explains common local-network mechanisms.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

MAC addresses, Ethernet frames, ARP/neighbor discovery, gateways, DHCP leases and address translation.

## Main content

Ethernet delivers frames on a local link using link-layer addresses. IPv4 hosts commonly use ARP to map a next-hop address to a link-layer address. A default route sends traffic for destinations without a more specific route to a gateway. DHCP can provide an address, prefix, gateway and DNS servers with a lease and renewal process.

NAT rewrites address or port information at a boundary so several private hosts can share an external address. It changes reachability and connection state; it is not a general security proof. Configuration services may own desired settings while a network stack owns live sockets and packets.

## Definitions and terminology

**MAC address:** link-layer identifier used by a local technology. **Gateway:** next-hop router. **DHCP lease:** time-bounded configuration assignment. **NAT:** translation of network address or port fields. **Prefix:** address range represented by a network prefix length.

## Practical examples

A private host can send `10.0.2.15` traffic to gateway `10.0.2.2`; the gateway may translate it before forwarding. A DHCP DNS value is configuration data and may be unavailable even while an old resolver remains usable.

## Related concepts

IP routing; DNS; network configuration; sockets; firewalls.

## Source references

- RFC 826, ARP: https://www.rfc-editor.org/rfc/rfc826
- RFC 2131, DHCP: https://www.rfc-editor.org/rfc/rfc2131
- RFC 3022, traditional NAT: https://www.rfc-editor.org/rfc/rfc3022

## Limitations and uncertainty

DHCP, ARP and NAT behavior depends on the link and network equipment. An interface listed by a control service may lack carrier, address, route or usable DNS.
