# Sockets and I/O Models

- **Document ID:** `WOK-NET-003`
- **Domain:** Networking Fundamentals
- **Subdomain:** application network interfaces
- **Short description:** Defines sockets and common blocking, nonblocking and event-driven patterns.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Socket identity, bind/connect/listen/accept, streams, datagrams, readiness, timeouts and close behavior.

## Main content

A socket is an operating-system object representing communication state. A server commonly creates a socket, binds an address, listens and accepts connections. A client creates a socket and connects. Stream sockets provide an ordered byte stream; datagram sockets preserve message boundaries with different delivery guarantees.

Blocking I/O waits for progress. Nonblocking I/O returns when an operation cannot proceed, and readiness APIs let a program wait for several descriptors. Timeouts bound waiting but do not automatically cancel work in a peer or device. Close behavior must state whether buffered data is discarded, sent, half-closed or made unavailable to other threads.

## Definitions and terminology

**Bind:** associate a local address. **Listen:** make a stream socket accept connections. **Accept:** create a connected socket for a peer. **Readiness:** an operation can make progress without blocking. **Half-close:** close one direction of a connection.

## Practical examples

A server event loop waits for listener and client readiness, accepts bounded connections, reads until a complete protocol message is available and closes idle or invalid peers.

## Related concepts

TCP; UDP; Unix domain sockets; IPC; concurrency; backpressure.

## Source references

- POSIX socket interfaces: https://pubs.opengroup.org/onlinepubs/9699919799/
- Linux `socket(7)`: https://man7.org/linux/man-pages/man7/socket.7.html
- RFC 9293, TCP: https://www.rfc-editor.org/rfc/rfc9293

## Limitations and uncertainty

Readiness semantics differ across APIs. A readable descriptor can indicate data, EOF or an error; callers must inspect the actual result.
