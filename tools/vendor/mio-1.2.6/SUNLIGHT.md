# SunlightOS patch to Mio 1.2.6

Base: the crates.io Mio 1.2.6 archive, SHA-256
`2cdc282e00476816b4c0672d24e3cbf09caf9fef4916d8910fd9ffcefaebdc0b`.
Keep the upstream [MIT license](LICENSE), README and changelog. The
normalized Cargo manifest is the build input; `Cargo.toml.orig` is the
upstream reference. Upstream examples are included; generated lockfile
and Cargo cache metadata are omitted. The isolated SSH graph applies the
path patch and supplies the lock. The repository workspace still uses its
own Mio 0.8.11.

Patches:

- Cargo and `sys` module selection add native target dependencies and a
  SunlightOS selector; feature combinations continue to select the existing
  shell without `os-poll`. No Unix cfg aliases or raw FD facade are added.
- `sys/sunlightos` implements the selector, registry state, events,
  Waker and I/O rearming. `poll.rs` marks the native registry closed on
  Poll teardown. Upstream public poll and registry entry points remain.
- `io_source.rs` adds explicit native source implementations and
  directional I/O hooks. Native registration checks association in
  release and debug. Standard Unix and Windows paths retain their
  existing I/O behavior.
- TCP constructors, accept and std conversions reuse the same
  `NativeSocket` ownership surface as the socket2 0.6.7 patch. UDP bind
  and registration return Unsupported. The transport does not implement
  persistent UDP endpoints.
- The optional `sunlight-poll-diagnostics` feature counts polls and
  returned events per calling task for the SSH-1E comparison. Counts
  include Waker events. The ordinary Tokio demo leaves it disabled.

The [architecture report](../../../docs/architecture/sunlight-ssh-1d.md)
tracks lifecycle details and current native evidence.
