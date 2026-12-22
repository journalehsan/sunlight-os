# SunlightOS patch to Tokio 1.55.0

The base is the crates.io `tokio-1.55.0.crate` archive, SHA-256
`ecb21a858e7bdbe77dd1bc4a733743458aa1264d26f127ee7de297c57de2af1e`.
Keep the upstream MIT license. `Cargo.toml.orig` is the upstream
reference; Cargo uses the normalized `Cargo.toml`. The standalone
`tools/tokio-tcp` and `tools/ssh-runtime` lockfiles select this path and
the pinned Mio 1.2.6 and socket2 0.6.7 paths. The workspace does not
install these patches globally.

To reproduce the delta, verify the archive digest, extract it in a
temporary directory, then run:

```sh
diff -ru --exclude=Cargo.lock --exclude=.cargo_vcs_info.json --exclude=SUNLIGHT.md \
    /path/to/extracted/tokio-1.55.0 tools/vendor/tokio-1.55.0
```

- `TcpSocket` moves the existing owned socket through std conversions,
  and detects a pending connect using `sunlight_libc::errno::EINPROGRESS`.
  Tokio's existing writable-then-`take_error` connect path handles
  completion. No raw descriptor interfaces are supplied.
- `TcpListener` registers readable interest only on SunlightOS. Listener
  and stream conversion to std deregister and then move the socket.
  Native Mio rejects blocking socket registration. The native stream
  linger and socket IP TOS methods return `Unsupported`.
- The native `net` module omits `UdpSocket`: no persistent datagram
  endpoint exists. This does not modify the service's one-shot DNS
  transactions.
- An I/O-enabled multi-thread runtime returns `Unsupported`. Use an
  owner-task current-thread runtime and keep its creation, driving,
  socket use, and destruction on that task. A wake from another thread
  does not grant authorization to move I/O or final close to it.

See [SSH-1E](../../../docs/architecture/sunlight-ssh-1e.md) for cases and
qualification.
