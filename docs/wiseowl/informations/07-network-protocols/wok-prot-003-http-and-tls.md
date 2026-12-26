# HTTP and TLS

- **Document ID:** `WOK-PROT-003`
- **Domain:** TCP, UDP, DNS, HTTP and Unix Domain Sockets
- **Subdomain:** web requests and protected channels
- **Short description:** Covers the request/response model of HTTP and the role of TLS.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

HTTP methods, status codes, headers, message framing, TLS handshake, certificates, authentication and confidentiality.

## Main content

HTTP carries messages between clients and servers. A request has a method, target, headers and optional content; a response has a status code, headers and optional content. HTTP semantics do not guarantee that a server performed an intended business action merely because it returned a success status. Clients must follow the protocol’s framing and handle redirects, retries and authentication carefully.

TLS protects a channel against specified network attackers through encryption, integrity and peer authentication when certificate validation succeeds. A certificate binds a name to a key through a trust chain and validity rules. TLS does not validate application authorization, user intent or the correctness of server data.

## Definitions and terminology

**Idempotent method:** method whose repeated application has the same intended effect under the HTTP definition. **Status code:** response classification. **TLS certificate:** signed binding between identity information and a public key. **Trust anchor:** configured root used to validate a certificate chain.

## Practical examples

A client should validate the requested hostname against the certificate, negotiate a supported TLS version, then parse HTTP status and content separately. It should not treat an unverified certificate as equivalent to an authenticated peer.

## Related concepts

TCP; DNS; URI; cookies; proxies; authentication; authorization.

## Source references

- RFC 9110, HTTP semantics: https://www.rfc-editor.org/rfc/rfc9110
- RFC 9112, HTTP/1.1: https://www.rfc-editor.org/rfc/rfc9112
- RFC 8446, TLS 1.3: https://www.rfc-editor.org/rfc/rfc8446

## Limitations and uncertainty

HTTP and TLS versions, cipher suites and library defaults evolve. Exact certificate policy is implementation and deployment specific; disabling verification changes the security meaning of the connection.
