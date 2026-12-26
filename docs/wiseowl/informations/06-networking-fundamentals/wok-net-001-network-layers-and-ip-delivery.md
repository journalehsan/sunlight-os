# Network Layers and IP Delivery

- **Document ID:** `WOK-NET-001`
- **Domain:** Networking Fundamentals
- **Subdomain:** interfaces and routing
- **Short description:** Introduces the layered path used to deliver packets.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Link, network, transport and application layers; addresses, routing, MTU and encapsulation.

## Main content

Networking separates concerns. A link layer moves frames on one local medium. The IP layer identifies endpoints across networks and routers choose a next hop. Transport protocols provide process-to-process behavior such as reliability or datagrams. Application protocols define messages and meaning. Encapsulation adds headers as data moves down the stack and removes them on receipt.

An IP address identifies an interface or endpoint within an addressing plan; it does not by itself prove identity or authorization. Routing chooses a path, while DNS maps names to addresses. A packet can be correctly routed and still fail because a listener is absent, a firewall or policy rejects it, the transport handshake fails or the application message is invalid.

## Definitions and terminology

**Frame:** link-layer unit. **Packet/datagram:** network-layer unit. **MTU:** maximum transmission unit. **Route:** rule selecting a next hop or interface. **Endpoint:** address plus transport context used by a service.

## Practical examples

For `https://example.test`, a client may resolve the name, select a route, establish TCP, negotiate TLS and send HTTP. Each stage can fail independently.

## Related concepts

TCP/UDP; DNS; sockets; TLS; routing; NAT.

## Source references

- RFC 1122, host requirements: https://www.rfc-editor.org/rfc/rfc1122
- RFC 791, IPv4: https://www.rfc-editor.org/rfc/rfc791
- RFC 8200, IPv6: https://www.rfc-editor.org/rfc/rfc8200

## Limitations and uncertainty

The OSI and Internet models are explanatory frameworks with different layer boundaries. Real stacks may combine layers or add service-specific policy.
