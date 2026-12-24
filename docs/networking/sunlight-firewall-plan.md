# SunlightOS Firewall — Audited Implementation Plan

Status: design and implementation plan; no firewall implementation is present
in the current tree.

The first usable release is a default-deny ingress firewall with stateful
return traffic for authorized outbound connections. Packet inspection, policy
evaluation, connection state, and administration remain separate components.

## 1. Audit result and ownership decision

The repository's networking boundary is already clear:

| Component | Firewall-relevant responsibility |
| --- | --- |
| Kernel | NIC initialization, DMA, frame TX/RX, IPC transport, capability enforcement, and trusted caller identity. It is not the packet-policy owner. |
| `net_server` | The live smoltcp interface, socket table, socket owner checks, and the frame-proxy path. This is the enforcement point because it sees frames before smoltcp consumes them and owns socket delivery. |
| `firewalld` | Policy authority, packet inspection, rule evaluation, connection tracking, policy generations, bounded drop records, and firewall control IPC. It must not own the NIC or call back into `net_server` on the verdict path. |
| `networkd` | Interface and IP configuration only. It remains separate from firewall policy. |
| `firewallctl` | Local capability-checked administration client. It talks to `firewalld`, never to the packet path directly. |
| UAC/account broker | Interactive `Ask` decisions and displayed consent scope in Phase 3. It does not decide raw packets. |

This follows the existing ownership boundary: the kernel owns privileged NIC
transport, while `net_server` owns smoltcp and sockets. `networkd` explicitly
does not own firewall rules. The current `net_server` loop is single-threaded,
uses a bounded timed receive, and calls the kernel frame proxy through
`net_rx`/`net_tx`; any verdict wait must therefore be bounded and must not
create a re-entrant `net_server -> firewalld -> net_server` call.

There is currently no `firewalld`, firewall IPC protocol, packet inspector,
connection tracker, or `etherparse` dependency. The current smoltcp build also
enables IPv4, TCP, and UDP, but not IPv6. IPv6 rules and Neighbor Discovery
must not be advertised as working until the stack and device path support
IPv6.

### Required repository shape

The implementation should introduce:

- `sunlight-firewall/`: shared `no_std` wire types, normalized metadata,
  verdicts, rule matching, flow-key types, and pure policy/state tests;
- `services/firewalld/`: the ring-3 policy daemon and control endpoint;
- a firewall IPC extension in `ipc/` for bounded verdict requests, replies,
  control operations, and authenticated identity records;
- a `net_server` firewall gate around RX delivery and socket delivery;
- `firewallctl`, installed as an administration command according to the
  runtime hierarchy and installation manifest.

The exact crate split can change during implementation, but policy semantics
must stay in the shared/testable layer rather than being duplicated in
`net_server`.

## 2. Enforcement hooks and failure contract

There are two distinct hooks. They must not be conflated:

1. **Pre-stack ingress:** `net_server` presents a bounded copied frame prefix
   to `firewalld` before returning the RX token to smoltcp. The application is
   unknown at this point. Only interface-, address-, protocol-, port-, and
   control-traffic rules may match.
2. **Socket-context enforcement:** after smoltcp has selected a listener or
   socket, `net_server` enforces the decision using the socket's trusted owner
   context before data or a new accepted connection becomes visible to the
   application. This is where an application-specific ingress rule may match.
   An implementation that lets smoltcp place data in a client-visible receive
   queue before this hook is not compliant.

For egress, `net_server` owns the socket operation and supplies the trusted
socket context. In Phase 1/2, a new outbound operation creates a flow only
after the egress rule allows it. Return traffic is then checked against the
reverse flow entry; it is not evaluated as an unrelated new inbound request.

Every verdict request has a correlation ID, a bounded queue admission check,
and a monotonic deadline. The only fail-closed outcomes are:

| Failure | Packet/operation result | Recorded reason |
| --- | --- | --- |
| `firewalld` not registered or capability invalid | Drop / operation denied | `daemon-unavailable` |
| Queue full | Drop / `EAGAIN` or defined socket error | `queue-overload` |
| Deadline exceeded | Drop / timeout error | `verdict-timeout` |
| Malformed reply or generation mismatch | Drop | `invalid-verdict` |
| Daemon restart | Drop new traffic; invalidate or revalidate old flows | `daemon-incarnation-changed` |

No fallback policy, caller-supplied allow bit, or “continue without firewall”
path is permitted. During boot, `net_server` may be alive before `firewalld`
is ready, but all non-exempt traffic must remain blocked until the firewall
registers a valid policy snapshot.

## 3. Trusted application identity

`msg.badge` and the existing `TcpManager` owner checks establish the immediate
socket owner, and socket generations prevent stale socket IDs from being
reused. A PID alone is not sufficient for firewall policy because PIDs can be
recycled and an application can `exec`.

The firewall identity supplied by `net_server` must be a kernel-authenticated
record containing at least:

- PID, process incarnation, and address-space/VM generation;
- canonical `AppId`, when the loader/session launch path has authenticated one;
- trusted service identity for embedded daemons;
- the capability/policy epoch relevant to network authorization.

The application must never supply or override these fields in `NetOp` words.
Add a narrow kernel-authenticated identity query or stamp the record into the
trusted IPC delivery metadata. The query must be callable only by
`net_server` and only for the actual IPC badge. Revalidate it when allocating
the socket and when accepting a child socket.

The current diagnostic application labels and environment-derived telemetry
must not be reused as authority without this validation. If no canonical
`AppId` exists, use an opaque process identity and let AppId-specific rules
fail closed; never treat an unknown identity as a wildcard.

## 4. Packet inspection contract

Define the following interface in `sunlight-firewall`:

```rust
trait PacketInspector {
    fn inspect(&self, frame_prefix: &[u8], original_len: usize) -> InspectResult;
}
```

`EtherparseBackend` is the default implementation. `PacketMeta` is normalized
and contains:

- address family and source/destination IP addresses when present;
- IP protocol number;
- source/destination transport ports when present;
- ICMP type/code when present;
- Ethernet type, interface/namespace scope, direction, and original frame
  length;
- fragment status and whether transport fields are complete;
- optional trusted socket/application context supplied separately by
  `net_server`.

The result must distinguish `Parsed`, `NeedMore`, `Fragment`, `Malformed`,
and `Unsupported`. Missing fields are `None`, not zero-valued wildcards. A
rule requiring a missing field does not match.

The initial IPC request contains a copied maximum 128-byte frame prefix, the
trusted original frame length, direction, interface/namespace context, and
trusted socket metadata when the hook has it. It contains no payload and must
not be described as zero-copy. The 128-byte limit is a budget, not a promise
that transport headers fit. `NeedMore` drops in the MVP with a distinct
`inspection-incomplete` reason; it never becomes a match by guessing.

The first parser profile should explicitly document Ethernet, IPv4, TCP, UDP,
ICMPv4, ARP, and any supported VLAN depth. IP fragments are dropped by
default; no partial transport-header rule may authorize them. IPv6 and ICMPv6
are `Unsupported` until the stack has IPv6 support, at which point Neighbor
Discovery must be added as a narrowly validated control path.

## 5. Ruleset and first-match semantics

Rules are ordered and first-match. A rule matches only fields that are present
and satisfy every field specified by the rule. The configuration is rejected
if it contains an invalid CIDR, port range, protocol name, direction, action,
duplicate rule ID, unsupported feature, impossible range, or unknown required
field. There is no permissive fallback after a parse error.

The initial rule vocabulary is:

- `direction`: `ingress`, `egress`, or a narrowly defined `control` class;
- `action`: `allow` or `deny` in Phase 1/2;
- optional source/destination CIDR, protocol, source/destination port/range,
  interface/namespace, socket owner, and connection state;
- stable rule ID and optional human-readable description.

The initial defaults are `deny` for ingress and `allow` for new egress, with
return traffic allowed only by the state table. “Allow egress” means an
authorized socket operation or packet creates a bounded flow entry; it does
not mean arbitrary inbound traffic is accepted.

Required control traffic is explicit and narrow:

- ARP needed for the configured IPv4 interface is validated and scoped to the
  local interface/subnet; it is not a general inbound UDP exception.
- DHCP replies are accepted only during the matching lease transaction and
  interface state, then the temporary exception expires.
- ICMP errors are accepted only when their quoted tuple matches a tracked
  flow and the error is relevant to that flow, including IPv4 Path MTU
  Discovery where supported.
- Loopback uses an explicit loopback policy and never relies on the physical
  ingress default.
- IPv6 Neighbor Discovery is a future control rule, not an unimplemented
  implicit allow.

Example shape (the exact schema is part of Phase 1 parser tests):

```toml
version = 1
default_ingress = "deny"
default_egress = "allow"

[[rule]]
id = "allow-dns-egress"
direction = "egress"
action = "allow"
protocol = "udp"
dst_port = 53

[[rule]]
id = "deny-public-listeners"
direction = "ingress"
action = "deny"
protocol = "tcp"
```

The sample is intentionally not a complete system policy. Mandatory control
rules and the generated policy version must be visible in validation output.

## 6. Phase 1 — inspection and stateless policy

Implement the pure inspector and rule evaluator first, then connect one
vertical path:

`kernel frame RX -> net_server bounded gate -> firewall IPC -> PacketInspector
-> first-match policy -> correlated verdict -> smoltcp or drop`.

The gate must preserve the original frame length even when only a 128-byte
prefix is copied. The firewall response contains `Allow` or `Drop` with a
stable reason code, policy generation, and correlation ID. Add counters for
parsed, incomplete, malformed, unsupported, allowed, denied, timeout, and
overload outcomes.

Phase 1 is complete when policy decisions are deterministic, rules cannot
match missing fields, malformed/truncated/unsupported frames have explicit
outcomes, and stopping or delaying `firewalld` never permits traffic.

## 7. Phase 2 — bounded stateful connection tracking

Ship Phase 1 and Phase 2 together as the first usable release. A stateless
default-deny ingress policy alone breaks normal replies to outbound clients.

The flow key includes address family, protocol, both endpoint tuples,
interface/namespace scope, and any additional discriminator needed by the
protocol. Store both canonical and reverse lookup forms. A flow entry contains
the trusted owner/socket context, authorizing rule ID, policy generation,
state, creation/last-seen monotonic timestamps, and expiry.

Only an allowed operation creates a flow. Before a fast-path allow or expiry
refresh, validate direction, owner/socket generation, scope, protocol state,
and current policy generation.

TCP states are at least `SynSent`, `SynReceived`, `Established`, `Finishing`,
and `Closed`. An outbound SYN creates only `SynSent`; a SYN-ACK must match the
reverse key and valid transition before the entry becomes established. A
packet cannot refresh a flow merely because its five-tuple exists.

UDP gets a bounded reply window tied to the exact authorized datagram/socket
context. Unconnected `sendto` flows are separately bounded so one application
cannot consume the global table with arbitrary peers.

ICMP errors are matched through the quoted original tuple and flow scope.
Unrelated inbound ICMP is still denied. Fragment handling remains bounded and
fail-closed; do not add unbounded reassembly to the first release.

Use a bounded map/table with global and per-AppId/per-owner quotas. Define the
full-table result as deny with `flow-table-full`. Cleanup runs a bounded number
of entries per network tick. Expire UDP reply windows, TCP half-open entries,
and closed/terminal entries independently. Record allocation, eviction, and
expiry counters.

Policy updates increment a monotonically increasing generation. On mismatch,
revalidate the original authorization under the new snapshot or invalidate
the entry. A return packet is never reclassified as a fresh outbound request.
Revocation takes effect before the next packet decision and cannot leave a
stale fast-path authorization alive.

Phase 2 exit criteria are normal outbound TCP and UDP exchanges under
default-deny ingress, blocked unsolicited inbound traffic, revoked flows
stopping promptly, and bounded flow-table growth under pressure.

## 8. Phase 3 — application policy and UAC broker

Add `Ask` only after Phase 1/2 has a reliable socket identity and flow model.
Application policy is evaluated using the trusted identity above, never an
AppId in the request payload.

Prompt at socket operations, not after packets are dropped:

- TCP and connected UDP: at `connect()`;
- unconnected UDP: at `sendto()` or its equivalent;
- listeners: at `bind()`/`listen()` when the policy requires approval.

The pending operation must use deferred IPC or an equivalent continuation so
the packet-processing loop keeps running. Apply a deadline. Preserve
nonblocking socket semantics: a nonblocking caller receives the documented
pending result and observes completion through the existing readiness path;
it must not be silently converted into a blocking call.

`Allow Once` authorizes only the pending operation and its resulting flow.
`Always Allow` persists a rule with a displayed scope including AppId,
direction, protocol, address/port range, and expiry or permanence. `Deny`
rejects the operation. Prompt deduplication and rate limits are mandatory.
Broker failure, cancellation, and timeout return a defined error and never
become an allow.

## 9. Phase 4 — administration and performance

`firewallctl` is the first administration surface. Its read endpoint can list
the active policy generation, counters, flow summaries, and a bounded drop
ring. Its mutation endpoint can validate a TOML document and atomically apply
it. Read and mutation capabilities must be separate, and each successful
mutation records the authenticated actor, old/new generation, result, and
reason.

An update is transactional: parse and validate the complete candidate,
construct the immutable snapshot, then swap it once. A failed validation does
not change the active policy. Confirmed commits use a monotonic rollback
deadline and revert automatically if not confirmed.

SSH is an optional transport to the same control IPC. It stays outside the
packet path; a russh failure cannot disable or weaken filtering. Remote policy
changes must require confirmed commit/rollback.

Before changing the data path, measure packet rate, verdict latency, IPC queue
depth, parse outcomes, flow-table work, and overload drops. Only measured
copying or verdict latency justifies a shared-memory ring or an immutable
versioned policy snapshot inside `net_server`. If a snapshot is added,
`firewalld` remains the authority that publishes and revokes versions.

## 10. Startup, installation, and recovery

`firewalld` must be started and registered before `net_server` begins passing
network traffic. Because `net_server` is currently an init-owned service,
choose one of these explicit mechanisms and record it in the service
inventory:

1. make `firewalld` an init-owned `/sbin/firewalld` service ordered before
   `/sbin/net_server`; or
2. make `net_server` wait for the firewall endpoint while remaining completely
   fail-closed, with no network readiness publication until registration.

The first option is preferred for a production profile. `networkd` should not
be made the firewall owner or an implicit dependency of packet authorization.
The service image, executable source, parent directories, capability profile,
and embedded/module installation mappings must all be registered and tested.

On daemon restart, the new daemon incarnation starts with a new policy
generation. `net_server` must invalidate all unacknowledged verdicts and
either revalidate or drop existing flow entries before forwarding another
packet.

## 11. Test matrix and exit evidence

### Pure tests

- Etherparse vectors for valid IPv4 TCP/UDP/ICMP, ARP, VLAN, malformed,
  truncated, unsupported, and fragmented frames;
- missing-field rules never match;
- CIDR, port-range, protocol, direction, first-match, and default behavior;
- invalid TOML and unsupported schema are rejected without changing a prior
  snapshot;
- TCP state transitions, UDP reply windows, ICMP quoted-flow matching,
  generation revocation, expiry, and table quotas.

### IPC and service tests

- correlation and duplicate-reply rejection;
- bounded queue overload and deadline behavior;
- daemon absence, restart, malformed reply, and capability rejection;
- forged AppId/socket owner attempts, PID reuse, exec identity changes, and
  accepted-socket ownership inheritance;
- atomic policy update and confirmed rollback.

### QEMU/boot tests

- firewall service starts before network readiness;
- DHCP/ARP and loopback remain functional through explicit control paths;
- outbound TCP completes SYN/SYN-ACK/established/close;
- outbound UDP receives only the bounded matching reply;
- unsolicited inbound TCP/UDP/ICMP is dropped;
- malformed, truncated, unsupported, and fragmented traffic is dropped with
  the expected reason;
- policy revocation stops an existing flow;
- flow-table pressure remains bounded and produces deny/overload evidence;
- `firewallctl` can inspect, validate, apply, and roll back policy with the
  correct capability.

The first implementation milestone is therefore concrete: document and test
the two hooks and identity record, add the shared wire contract, implement the
fail-closed firewall service, and run the complete `net_server -> bounded
header IPC -> inspector -> TOML evaluator -> enforced verdict` path before
adding connection state. Phase 2 then becomes the release gate rather than a
post-release repair for broken return traffic.

## 12. Audit references in the current tree

- [`ownership-boundaries.md`](../architecture/ownership-boundaries.md):
  networking ownership and the rule to extend `net_server` for TCP/IP behavior
  while keeping privileged NIC work in the kernel.
- [`services/net_server/src/main.rs`](../../services/net_server/src/main.rs):
  current frame-proxy setup, single-threaded network loop, socket IPC handlers,
  and smoltcp polling.
- [`sunlight-net/src/tcp.rs`](../../sunlight-net/src/tcp.rs): current socket
  generations, `owner_pid` checks, TCP lifecycle, and bounded socket cleanup.
- [`docs/networking/networkd.md`](networkd.md): current separation of
  `networkd` from raw frames, smoltcp, and future firewall integration.
- [`ipc/src/service_lifecycle.rs`](../../ipc/src/service_lifecycle.rs): current
  init-owned service inventory and startup placement for `net_server`.

