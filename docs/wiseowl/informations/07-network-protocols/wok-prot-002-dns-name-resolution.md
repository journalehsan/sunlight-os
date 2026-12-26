# DNS Name Resolution

- **Document ID:** `WOK-PROT-002`
- **Domain:** TCP, UDP, DNS, HTTP and Unix Domain Sockets
- **Subdomain:** names, records and resolution
- **Short description:** Explains how DNS maps names to typed records through a hierarchy.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Domain names, recursive resolvers, authoritative servers, caching, TTL, records and failure modes.

## Main content

DNS is a distributed naming system. A stub resolver asks a configured recursive resolver, which may consult authoritative servers and cache answers. Records have types and a time-to-live. A name can have multiple addresses, aliases or service records, and a successful lookup does not prove that an address is reachable or trusted.

Resolution failures include malformed names, unavailable resolvers, negative answers, timeouts and stale or policy-filtered data. Applications should distinguish “no answer”, “temporary failure” and “usable address returned”. Security-sensitive applications need authenticated transport or application verification because ordinary DNS answers are not an identity guarantee.

## Definitions and terminology

**Authoritative server:** source for a zone’s records. **Recursive resolver:** server that obtains answers for a client. **Stub resolver:** client-side component that asks a configured resolver. **TTL:** cache lifetime. **NXDOMAIN:** response that a name does not exist.

## Practical examples

A resolver may return two A records. The client can try both according to its connection policy; it should not assume the first address is the only valid result.

## Related concepts

IP; UDP/TCP; TLS; HTTP; caching; service discovery.

## Source references

- RFC 1034, concepts and facilities: https://www.rfc-editor.org/rfc/rfc1034
- RFC 1035, implementation and specification: https://www.rfc-editor.org/rfc/rfc1035
- RFC 8499, DNS terminology: https://www.rfc-editor.org/rfc/rfc8499

## Limitations and uncertainty

DNS behavior depends on resolver configuration, search rules, transport and local policy. A locally configured fallback can preserve connectivity while a managed resolver is unavailable; that does not prove the managed path is healthy.
