# TCP and UDP

- **Document ID:** `WOK-PROT-001`
- **Domain:** TCP, UDP, DNS, HTTP and Unix Domain Sockets
- **Subdomain:** transport protocols
- **Short description:** Compares reliable byte streams with connectionless datagrams.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

TCP connection state, sequencing, acknowledgements, retransmission, flow/congestion control and UDP message delivery.

## Main content

TCP provides an ordered byte stream with connection establishment, sequence numbers, acknowledgements, retransmission and flow/congestion control. It does not preserve application message boundaries: one send can be split across reads, and multiple sends can be combined. Applications need framing.

UDP provides datagrams with message boundaries but no general guarantee of delivery, order, uniqueness or congestion control. An application can add its own sequence, retry, authentication or reliability scheme when appropriate. Neither protocol proves the identity of a peer without an additional security or application protocol.

## Definitions and terminology

**Stream:** ordered bytes without inherent message boundaries. **Datagram:** one bounded message delivered as a unit to the transport API. **Retransmission:** sending data again after loss or uncertainty. **Flow control:** limiting data to receiver capacity. **Congestion control:** adapting sending to network load.

## Practical examples

A length-prefixed TCP message must loop until the prefix and body are complete. A UDP request should include a request ID if the client needs to match a reply.

## Related concepts

Sockets; HTTP; TLS; QUIC; backpressure; timeouts.

## Source references

- RFC 9293, TCP: https://www.rfc-editor.org/rfc/rfc9293
- RFC 768, UDP: https://www.rfc-editor.org/rfc/rfc768
- RFC 9000, QUIC: https://www.rfc-editor.org/rfc/rfc9000

## Limitations and uncertainty

TCP guarantees are bounded by the connection and implementation; it cannot guarantee remote application processing. UDP applications must define their own handling for loss and duplication.
