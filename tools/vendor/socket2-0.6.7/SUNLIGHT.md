# SunlightOS patch to socket2 0.6.7

Source: crates.io socket2-0.6.7.crate, SHA-256
6c82ecb6d3ec0fdcb95f7888314ae961077031c05fb6977ed0f27dab5433f17b.
Keep both upstream license files. The normalized Cargo manifest, README,
socket.rs, sockref.rs and Unix/Windows implementations come from the release.
Cargo-generated metadata and the package's own lock are unnecessary here.

The isolated consumer in tools/ssh-runtime selects this path via
[patch.crates-io] and pins =0.6.7 with all. Other workspaces must opt in at
their Cargo root and link sunlight-libc with native-std. Use the pinned
tools/build_native_std.sh overlay; the stock unsupported std cannot link it.

lib.rs selects sys/sunlightos.rs for the native owner and borrowed view.
The original socket.rs assumes raw descriptor conversions and generic
getsockopt/setsockopt; the native module instead wraps std's NativeSocket.
sockaddr.rs selects the explicit IPv6 scope field for address conversion.
No Unix target family, libc layout or Windows handle is selected.
The native module uses upstream Read/Write implementations for scalar I/O.
See docs/architecture/sunlight-ssh-1c.md for the supported API subset.
