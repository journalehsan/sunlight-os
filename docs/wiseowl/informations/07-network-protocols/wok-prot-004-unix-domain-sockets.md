# Unix Domain Sockets

- **Document ID:** `WOK-PROT-004`
- **Domain:** TCP, UDP, DNS, HTTP and Unix Domain Sockets
- **Subdomain:** local IPC through socket APIs
- **Short description:** Explains local sockets and their relationship to network sockets and other IPC.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Path and unnamed sockets, stream/datagram modes, credentials, permissions, lifecycle and message boundaries.

## Main content

Unix domain sockets provide local interprocess communication through a socket API. A pathname socket creates a namespace entry that clients use to locate the endpoint; unnamed or socketpair forms can pass connected endpoints directly. Stream mode has byte-stream semantics, while datagram or sequenced-packet modes preserve different message boundaries depending on the platform.

A socket path is discovery data, not necessarily authorization. The server should authenticate the peer using kernel-provided credentials or a capability mechanism appropriate to the platform. Removing a pathname does not necessarily terminate existing connections, and stale entries can make startup fail unless the owner handles lifecycle explicitly.

## Definitions and terminology

**Socket path:** namespace name for a local endpoint. **Socketpair:** two connected local endpoints created together. **Peer credentials:** kernel-provided identity information for the other endpoint. **Datagram socket:** message-oriented local socket.

## Practical examples

A service can create a private socket path, set its ownership and permissions, accept a connection, verify peer credentials and exchange a versioned message. It should remove or replace the path according to its restart contract.

## Related concepts

IPC; capabilities; file permissions; service discovery; stream framing.

## Source references

- POSIX local socket interfaces: https://pubs.opengroup.org/onlinepubs/9699919799/
- Linux `unix(7)`: https://man7.org/linux/man-pages/man7/unix.7.html

## Limitations and uncertainty

The exact credential-passing and permission rules differ by OS. A repository endpoint name may refer to a native IPC mechanism rather than a Unix socket.
