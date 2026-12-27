# RR-SECURITY-01 — Browser security foundations

Date: 2026-12-27  
Status: **PARTIAL**

This milestone establishes policy contracts for Rapid Rabbit and Golden Fish.
It does not claim a complete browser sandbox, general web compatibility, or
protection from native memory-corruption bugs.

## Threat model and ownership

Remote HTML, CSS, JavaScript, URLs, responses, downloads and permission
requests are untrusted. Rapid Rabbit, Golden Fish, the fetch/TLS stack, the
Sunlight SDK, authenticated services, VFS and the kernel retain their existing
ownership boundaries. Web content receives restricted document authority and
never browser-process authority, raw IPC, UAC, filesystem, process, State
Storage or Service Manager authority.

The browser remains one application process with threads and asynchronous
tasks. Those tasks are not operating-system isolation. A brokered renderer and
process/capability sandbox are follow-up work; unrestricted external web
qualification is blocked until then.

## Implemented contracts

`rappid-rabbit::security` provides:

- Canonical HTTP(S) origins with normalized scheme, lower-case ASCII host and
  effective port. Default ports compare equal; no string-prefix origin checks
  are used. Bracketed IPv6 literals are accepted. Non-ASCII hostnames and
  malformed authorities fail closed until IDNA is implemented.
- Unique opaque origins for `file:`, `data:`, browser-internal and other
  special contexts. `about:blank` and `about:srcdoc` may inherit a trusted
  creator origin; `blob:` may inherit only its parsed HTTP(S) origin.
- Browser-owned document identity, navigation generation, profile/storage key,
  secure-context flag, permission state, request authority and resource
  budgets. Asynchronous callers must reject stale document/navigation IDs.
- Same-origin response exposure, opaque `no-cors` responses, exact CORS origin
  matching, credentialed wildcard rejection, and redirect rechecks.
- A deny-by-default Web capability table. Native filesystem, process
  execution, raw IPC, UAC and device operations are not document capabilities.

The module is policy-only. Existing `sunlight-fetch` filtered transport, TLS
validation and service IPC remain enforcement owners. No TLS or SunlightOS
authorization policy was weakened.

## Deliberate restrictions

Ordinary page scripting remains blocked by the existing design. The bounded
trusted DOM fixture is not a general script admission mechanism. Frames,
workers, cookies, Web Storage, Cache Storage, service workers, WebSockets,
media permissions, downloads and full Fetch preflight semantics remain
unsupported or partial. Unsupported schemes and sensitive APIs reject.

`file:` documents are opaque and do not gain arbitrary filesystem access.
Loopback/private-network policy remains fixture-scoped browser policy; the
generic fetch client is not a website-callable privileged proxy. Redirects are
rechecked at every target, including local, internal and unsupported schemes.

## Qualification

The hosted unit suite covers canonicalization, default-port equality,
opaque-origin distinction, same-origin and CORS exposure, redirect rechecks,
stale navigation identity and native capability denial:

```sh
cargo test --locked -p rappid-rabbit --lib --target x86_64-unknown-linux-gnu
```

The deterministic fixture manifest is
`rappid-rabbit/fixtures/rr-security-01/security.json`. It describes positive
and negative cases for GF-HARNESS-01 without granting fixtures a policy
bypass. Hosted Linux compilation is recorded in the results file. SunlightOS
guest execution, native process isolation, live TLS paths and integrated
Wayland interaction are **NOT_RUN**; the protected incident VM and production
browser profiles were not modified.

## Capability matrix

| Capability | Status | Evidence / limit |
|---|---|---|
| Canonical HTTP(S) origin | PASS | Hosted unit tests |
| Opaque/special origins | PASS | Unique IDs and special-context tests |
| Trusted document context | PASS | Identity and stale-generation tests |
| Same-origin/CORS response protection | PARTIAL | Pure policy tests; ordinary Fetch wiring pending |
| Redirect/local-resource policy | PARTIAL | Contract tested; full navigation integration pending |
| TLS and secure contexts | PARTIAL | Existing TLS owner retained; not requalified here |
| Storage isolation | PARTIAL | Origin/profile `StorageKey`; persistence unimplemented |
| Native capability separation | PARTIAL | Deny table; no renderer process sandbox |
| Resource/lifecycle containment | PARTIAL | Budgets and stale-context contract; no scaling profile |
| GF-HARNESS security fixtures | PARTIAL | Manifest added; integrated runner assertions pending |
| Browser-integrated qualification | NOT_RUN | No third-party browsing or profile changes |
| Native guest/process qualification | NOT_RUN | Requires separately authorized deployment |

Rapid Rabbit is suitable for controlled local fixtures and trusted development
applications. It is not suitable for general untrusted web browsing. Limited
external content remains blocked until response policy is wired through every
script/network path and brokered renderer isolation exists.

Future DOM, JavaScript, navigation, network, storage and Web API changes must
carry the originating document context, recheck authority after redirects and
navigation, preserve origin-keyed storage, expose only mediated capabilities,
and add a negative security regression. No feature may turn browser authority
into document authority or use a global CORS/TLS exception.

[GF-WEBAPI-01 storage authorization](GF-WEBAPI-01.md#storage-authorization)
records the current browser profile and service boundaries. The fixture
authority tests cover denied script access and document-owned collection
handles. Persistent storage isolation still requires an authorized backend
and its own integration tests.

