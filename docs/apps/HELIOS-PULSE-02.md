# HELIOS-PULSE-02 — Native Audio Mixer Integration

**NOT_RUN**. Begin after native desktop qualification. Preserve the existing
PulseAudio 17 client regression and the native service as the single source
of truth. A Pulse sink input should identify the same playback stream shown
by Vortex and Control Panel.

- Specify kernel-attested local socket peer provenance and a revocable,
  session-scoped delegation contract. Today the gateway is the producer.
  Never grant an identity or mixer authority based on client properties.
- Map each admitted Pulse playback stream to one native lease. Design worker
  ownership and quotas explicitly given today's one stream per task and two
  per address space. Reject excess opens with stable protocol errors.
- Define sink-input index lifetime, scalar gain conversion, mute, cork,
  flush and drain behavior. Never reuse an index across a stale command.
  Derive bounded new/change/remove notifications from authoritative state,
  handle resnapshot and disconnect on session revocation.
- Test authentic concurrent clients, equivalent native and protocol readback,
  bidirectional mutation, slow subscribers, service restart, pressure,
  unauthorized peers, timing and reclamation. Qualify pavucontrol-qt against
  the same native rows in a later UI gate. Keep Qt Multimedia, Audacity and
  network audio separate.
