# SUNLIGHT-SECURITY-ROADMAP-01

## Evidence-Based Identity, Authorization, and Capability Security Roadmap

Audit date: 2026-12-25

## Audit scope and evidence standard

This is a read-only source audit of the current working tree. No source,
documentation, configuration, VM, build output, test result, ISO, disk image,
or Git history was modified during the audit. No builds, tests, VM operations,
installations, commits, or pushes were performed.

Evidence labels used in this document:

- **Verified** — directly observed in current source or repository documentation.
- **Deduction** — follows from verified source behavior.
- **Recommendation** — proposed future architecture.
- **UNKNOWN / REQUIRES RUNTIME QUALIFICATION** — not established by source inspection alone.

## 1. Executive Summary

SunlightOS already has a meaningful security foundation:

- Kernel-controlled process provenance and trusted-service roles.
- Kernel-managed account sessions with owner, issuer, expiration, suspension,
  revocation, and generation checks.
- Recipient-bound authentication and account grants.
- One-use grant consumption and stale-incarnation protection.
- Service capability masks controlling nameserver access.
- Local Argon2id password verification.
- A trusted UAC service and a session manager that registers authenticated
  sessions through the kernel.
- Initial RunAs and VFS capability mechanisms.
- Source-level lifecycle and identity tests.

The architecture is not starting from zero. Its strongest current property is
that important session and grant transitions are kernel-mediated rather than
UI-only.

It is not yet a complete organizational desktop or production server security
architecture. The most important gaps are:

1. The kernel and VFS currently carry only UID/GID credentials. Supplementary
   groups are explicitly absent from the kernel admission model, and
   `sunlight-fs::Credential` checks only UID, primary GID, and other bits.
2. A stable internal account identifier separate from login name, display name,
   UID, GID, and external identity is not established.
3. Disabled, locked, and expired account states are not fully represented or
   enforced by the local password path.
4. Authentication infrastructure is only partially shared. RunAs directly
   invokes the low-level shadow verifier instead of consuming a clearly defined
   authentication-provider result followed by task-specific authorization.
5. Current UAC authorization is a small local rule table, not a general policy
   engine for users, groups, roles, ownership, services, tasks, scopes, and
   revocation.
6. `sunlight-account-broker` is currently an external account/OAuth metadata
   service, not the main local authentication or authorization broker. Its
   production provider is explicitly unconfigured.
7. The current Guest experience is presentation-only. Source tests show that the
   Guest card authenticates as the canonical local `user` account.
8. Desktop username transport has a 12-byte limit in one handoff, despite UAC
   accepting up to 64 bytes.
9. Service capability masks are stronger than the general resource-capability
   model. They mostly control endpoint lookup and selected privileged operations.
10. LDAP/LDAPS, organization CA enrollment, external identity mapping, group
    synchronization, offline identity policy, and production remote login are
    not implemented or not established by source evidence.

The recommended sequence is:

```mermaid
flowchart LR
    A[Canonical local identity model] --> B[Groups and account lifecycle]
    B --> C[Authorization policy contract]
    C --> D[Broker grant protocol]
    D --> E[Kernel capability enforcement]
    E --> F[Desktop and server profiles]
    F --> G[External identity integration]
    G --> H[Qualification and release gates]
```

The first implementation milestone should be a **Security Authority Contract
and Local Identity Baseline**. It should define canonical identity, account
lifecycle, group semantics, authorization requests, grant scope, lifetime,
revocation, and audit events before LDAP, broad UI changes, or a generalized
permission rewrite.

## 2. Current Architecture and Trust Boundaries

```mermaid
flowchart TD
    Login[TTY/Desktop login client] --> UAC[services/sunlight-uac]
    UAC -->|local passwd/shadow verification| LocalDB[/etc/passwd and /etc/shadow]
    UAC -->|mint authenticated session grant| Kernel[Kernel capability/session subsystem]

    Kernel --> SessionD[services/sunlight-sessiond]
    SessionD -->|register / activate / suspend / revoke| Kernel

    SessionD --> Desktop[Desktop session]
    SessionD --> TTY[TTY session]

    App[Application or service] -->|IPC| VFS[VFS service]
    App -->|IPC| Other[Privileged service endpoints]

    Kernel -->|UID/GID, service provenance, capability checks| VFS
    Kernel -->|service capability masks| Other

    AccountBroker[sunlight-account-broker] -->|external account metadata/OAuth flow| BrokerStore[KV/TLS interfaces]
    AccountBroker -. not current local login authority .-> UAC

    Future[Future LDAP/LDAPS provider] -. planned .-> AuthBoundary[Common authentication-provider boundary]
    AuthBoundary -. mapped identity .-> Kernel
```

### Kernel-enforced boundaries

**Verified:**

- `kernel/src/process/mod.rs` stores UID/GID, account-session membership,
  service identity, service lookup restrictions, and trusted-service flags.
- `kernel/src/process/spawn.rs` derives service identities from exact embedded
  executable paths.
- Nameserver registration and lookup are checked against caller process identity
  and service capability restrictions in `kernel/src/ipc/mod.rs`.
- The kernel controls account-session registration and transition through
  `kernel/src/capability/sessions.rs`.
- Authentication/session grants are bound to recipient identity, process
  incarnation, VM generation, expiration, and delivery state.
- Session suspension and revocation remove associated grants.
- Several grant classes are one-use and consumed on successful use.

These are real security boundaries. They do not, by themselves, provide a
complete organizational identity model or prove that every resource operation
has adequate scope.

### Ownership boundaries

| Responsibility | Current owner | Assessment |
|---|---|---|
| Kernel process isolation | Kernel | Verified |
| Service provenance | Kernel | Verified |
| Session grant lifecycle | Kernel plus sessiond/UAC | Strong foundation |
| Local password verification | `sunlight-uac` | Verified |
| Desktop/TTY session creation | TTY/session services | Verified |
| Filesystem path and permission policy | VFS plus `sunlight-fs` | Partial |
| Local account policy | UAC account service | Partial |
| External account/OAuth metadata | `sunlight-account-broker` | Separate from local login |
| LDAP/LDAPS | None identified | Missing |
| Organization group synchronization | None identified | Missing |
| General authorization policy engine | Small UAC rule table | Partial |
| Service startup capability assignment | `sunlightd` plus kernel | Partial but promising |
| Secret storage | Secret Manager/KV-related crates | Partial; lifecycle needs qualification |
| Certificate/trust management | TLS/certificate components | Partial; organization lifecycle missing |
| Unified security audit pipeline | Not established | Missing/unknown |

## 3. Existing Implementation Inventory

| Area | Current state | Evidence | Classification |
|---|---|---|---|
| Local password authentication | Reads passwd/shadow and verifies Argon2id | `services/sunlight-uac/src/auth.rs`, `uac_service.rs` | Verified |
| Password cleanup | Shared-memory buffers are explicitly cleared in key paths | UAC auth and account service | Verified, partial |
| Account IDs | UID/GID are used; separate stable ID not established | `ipc/src/accounts.rs`, process/session state | Missing/unknown |
| Primary group | Present in passwd and process credentials | `sunlight-fs/src/passwd.rs` | Verified |
| Supplementary groups | IPC supports them, but kernel admission publishes an empty array | `kernel/src/ipc/vfs_registration.rs` | Verified missing |
| Filesystem group enforcement | Primary GID only | `sunlight-fs/src/permission.rs` | Verified limited |
| Account lock/disable state | Shadow parser retains username/password only | `sunlight-fs/src/passwd.rs`, UAC auth | Missing/unknown |
| Desktop identity handoff | Username limited to 12 bytes in one path | `services/tty_server/src/main.rs` | Verified inconsistency |
| Authenticated sessions | Kernel-issued grant consumed by sessiond | kernel session code | Verified |
| Session expiration/revocation | Implemented for kernel session grants | `kernel/src/capability/sessions.rs` | Verified |
| UAC policy | UID/GID rule table and account-specific checks | UAC capability/accounts modules | Partial |
| RunAs | Bounded command path and recipient-bound grant | RunAs authorization and kernel code | Partial/strong prototype |
| Runtime service capability | Service masks and exact service identity | `sunlightd`, kernel IPC | Verified |
| Guest account | Presentation of canonical `user`; not disposable | `sunlight-tty/src/login.rs` tests | Verified presentation-only |
| External account broker | Native broker exists, provider unconfigured | `sunlight-account-broker/src/main.rs` | Partial |
| LDAP/LDAPS | No implementation identified | Security documentation | Missing |
| Organization CA mapping | TLS/certificate infrastructure exists | TLS and certificate crates | Partial/missing |
| Remote SSH login | Development-oriented paths exist | sessiond remote/SSH sources | UNKNOWN |
| Unified audit pipeline | No unified authorization audit contract | repository inspection | Missing/unknown |

## 4. Identity and Account Model Assessment

### Local identity

**Verified:** local accounts are parsed from passwd/shadow-style files; user
records contain UID, GID, home, shell, and bounded name/display fields; UAC
account operations use active-session and revision checks in some paths; UID 0
is treated as administrator identity in several paths.

UID/GID currently act as both operating-system credentials and the main identity
representation. That is insufficient for account renaming, external mappings,
stable audits, identity-provider outages, and safe UID reuse.

**Recommendation:** define a canonical identity record:

```text
AccountId       opaque, stable, locally allocated
LoginName       local login selector
CanonicalName   normalized identity name
DisplayName     presentation only
LocalUid        kernel/filesystem compatibility identifier
PrimaryGroupId
SupplementaryGroupIds
AccountState    active, locked, disabled, expired, guest, deleted
IdentitySource  local, LDAP, certificate, service, guest
SourceSubject   provider-specific identity, never directly used as UID
```

### Groups

**Verified:** group records are parsed, but the group parser does not retain a
general member list; UAC computes some membership information; kernel VFS
admission constructs `groups: []`; `sunlight-fs::Credential` checks only UID,
primary GID, and other bits.

**Deduction:** group membership is not currently a reliable kernel-enforced
filesystem authorization input. A group can influence UAC-side policy or
display behavior without being effective at the filesystem boundary.

Resource groups and administrative roles should be separate concepts. Group
membership must not automatically grant unrestricted administrative authority.

### Account lifecycle

The current source does not establish a complete lifecycle for locked,
disabled, expired, deleted, externally-disabled, dormant, or forced-password-
change accounts. These states must be defined before enterprise integration.

### Username and identity representations

UAC accepts usernames up to 64 bytes, while one desktop handoff limits the
username to 12 bytes. Login name, canonical identity, display name, and
AccountId must be represented separately with length-delimited IPC structures.

### Guest identities

Current Guest is presentation-only. A genuine Guest account requires isolated
or disposable storage, session expiration, cleanup, explicit network/device
policy, and no accidental persistence of private data.

```mermaid
sequenceDiagram
    participant Login
    participant SessionD as sessiond
    participant Kernel
    participant Storage
    participant Guest

    Login->>SessionD: request guest session
    SessionD->>Kernel: create ephemeral guest identity/session
    Kernel-->>SessionD: bounded session authority
    SessionD->>Storage: mount isolated temporary home
    SessionD->>Guest: launch with guest capabilities
    Guest->>Kernel: ordinary restricted operations
    Login->>SessionD: logout / expiry
    SessionD->>Kernel: revoke session and descendants
    SessionD->>Storage: discard or clean guest storage
```

## 5. Authorization and UAC/Broker Assessment

| Question | Current answer |
|---|---|
| Owner of local authorization policy | Primarily `sunlight-uac`, with VFS and services also enforcing policy |
| Credential verifier | `sunlight-uac` |
| Authentication grant issuer | UAC invokes kernel grant issuance during authenticated IPC handling |
| Capability issuer | Kernel capability subsystem, initiated by UAC/services |
| Capability validator | Kernel for lifecycle; VFS/services for operation-specific checks |
| Requester/delivery binding | PID/incarnation/VM generation and issuer/request checks |
| Replay protection | One-use consumption, expiry, recipient binding, token history, revocation |
| Graphical/headless requests | Partial shared infrastructure; complete headless policy is not established |
| RunAs integration | Shared low-level shadow verifier, separate authorization path |

The architecture generally distinguishes authentication from authorization, but
the boundary is not yet formalized. RunAs directly reads passwd/shadow data and
invokes `verify_shadow_credentials()`. This creates multiple paths that can
diverge.

**Recommendation:** introduce a common authentication-provider boundary that
returns canonical identity, source, assurance, factors, credential epoch,
account state, and provider revision. A separate policy engine should produce
an allow/deny/approval-required result containing task, resource, operation,
required assurance, policy revision, and expiry. The Broker should convert only
an approved decision into a scoped grant.

The current UAC rule table is a useful controlled mechanism but cannot yet
express the full required combination of users, groups, roles, ownership,
services, task scopes, policy revisions, and audit decisions.

RunAs already has valuable protections: bounded commands, target validation,
administrator authentication, recipient-bound grants, session binding, one-use
consumption, and kernel checks. It should still move behind the common provider
and task-policy boundary. A successful password check must not imply unrelated
administrative authority.

## 6. Capability Architecture Assessment

### Strengths

The kernel capability subsystem provides typed grant categories, entropy-backed
tokens, collision avoidance, recipient binding, process-incarnation and VM
generation checks, expiry, one-use consumption, session revocation, process/exec
cleanup, endpoint cleanup, VFS path restrictions, and RunAs restrictions.

The lifecycle tests in `kernel/src/capability/lifecycle_tests.rs` cover source
cases for stale tokens, issuer exit, recipient replacement, cleanup races, and
identity mismatch. These tests were not run during this audit.

### Gaps

- Supplementary-group authority is not present in the ordinary kernel credential
  path.
- VFS grants exist, but there is no single capability vocabulary for every
  protected resource class.
- It is not established that every reusable capability is bound to account,
  group, policy, and credential revisions.
- General transfer and attenuation rules are not formally documented.
- Complete behavior during UAC, sessiond, KV, TLS, or external-provider failure
  is not established.

Every grant should explicitly contain:

```text
issuer
recipient
canonical identity
task
resource
operation
scope
policy revision
credential epoch
issued time
expiry
single-use or reusable semantics
revocation handle
audit correlation ID
```

## 7. Desktop Security Roadmap

The current desktop has authenticated TTY/session paths, kernel-managed account
sessions, a bounded RunAs path, and lock/unlock-related infrastructure. It still
needs canonical identity, correct group enforcement, common authentication
providers, task-specific UAC policy, application capability manifests, real
Guest isolation, and installed-runtime qualification.

Desktop applications should receive routine capabilities at launch. Only
operations outside those capabilities should invoke UAC.

Required desktop milestones:

1. Canonical identity and account lifecycle.
2. Correct group/resource enforcement.
3. Common authentication-provider interface.
4. Task-specific UAC policy.
5. Application runtime capability manifests.
6. Session and descendant revocation.
7. Real disposable Guest lifecycle.
8. Multiple-user and lock/unlock qualification.

## 8. Server Security Roadmap

Service identity is stamped from exact embedded paths and service capability
masks restrict endpoint lookup. This is the correct foundation for runtime
capabilities.

Server work still requires stable service-account identities, resource-scoped
startup manifests, method-level service authorization, secret/certificate
grants, production remote login, and explicit recovery behavior.

A server service should receive authority like:

```text
web-server:
  identity: service.web
  filesystem:
    read: /srv/web/content
    write: /var/lib/web/cache
  network:
    listen: tcp/443
  secrets:
    read: tls/web-server-key
  ipc:
    call: resolver.lookup
    call: logging.write
  service-management: none
```

Normal service workloads must not require human passwords.

Production server milestones should prioritize:

1. Stable service identities.
2. Resource-scoped startup capabilities.
3. Service-to-service method authorization.
4. Secret and certificate access controls.
5. Headless remote administration.
6. Recovery and fail-closed behavior.
7. Installed-VM and hardware qualification where relevant.

## 9. Shared Security Infrastructure

### Authentication provider boundary

Shared by desktop login, unlock, RunAs, server administration, and remote login:

- local password provider;
- future certificate provider;
- future LDAP/LDAPS provider;
- provider health and outage result;
- assurance level;
- account state;
- credential epoch.

The provider establishes identity and authentication only. It must not decide
task authorization.

### Authorization policy service

The policy layer should evaluate canonical identity, effective groups, service
identity, resource ownership, task, resource, operation, session state, device
policy, assurance, and policy revision.

### Capability Broker

The Broker should accept a policy decision, bind the grant to requester and
recipient, attenuate scope, set lifetime, associate identity/policy revisions,
support revocation, and emit an audit event.

### Secret Manager

Secret-store interfaces and zeroization helpers exist, but complete memory
hygiene is not established. Requirements include no secrets in logs, panic
messages, or audit records; explicit clearing; crash/dump/swap policy; bounded
lifetime; service-scoped access; rotation; revocation; versioning; and recovery.

### Certificate Manager and Trust Store

TLS and certificate components exist, but organizational trust lifecycle is not
established. Required features include organization CA installation, trust-store
authorization, certificate/key separation, renewal, expiry, revocation, service-
specific key access, and audited trust-store changes.

### Security audit events

The system needs a shared audit schema for authentication, account state,
authorization, capability issuance/consumption/revocation, policy revisions,
group changes, service startup authority, trust-store changes, secret access,
remote login, and session lifecycle. Stable AccountId and service identity
should be used instead of only usernames or PIDs.

## 10. Threat Model and Security Gaps

| Threat | Current protection | Remaining issue | Priority |
|---|---|---|---|
| Forged requester identity | Kernel caller identity and recipient binding | Every privileged service must reject payload-only identity | High |
| Stale grant replay | One-use tokens, expiry, generation checks | Complete revision binding is not established | High |
| Unauthorized transfer | Recipient-bound grants | Transfer/attenuation rules need a formal contract | High |
| Confused deputy | Service identity and lookup restrictions | Method/resource scope incomplete | High |
| Direct privileged IPC | Service registration and capability masks | Complete endpoint matrix still required | High |
| Cross-user filesystem access | UID/GID and VFS checks | Supplementary groups and stable identity incomplete | Critical |
| Group-removal retention | Some revisions and session checks | Not proven for every reusable capability | High |
| Password exposure | Shared-memory and UAC clearing in key paths | Logs, dumps, swap, and all temporary buffers unknown | High |
| Disabled-account login | Not fully represented | Disabled/locked semantics required | Critical |
| Guest data persistence | No isolation established | Current Guest is canonical `user` presentation | Critical |
| Service escalation | Exact service identity and masks | Resource/method scope incomplete | High |
| Broker outage | Some paths default deny | Complete profile behavior unknown | High |
| LDAP outage | Not implemented | Offline policy and caching undefined | High for enterprise |
| Trust-store abuse | TLS/certificate components exist | Mutation boundary incomplete | High |
| Session escape | Kernel cleanup mechanisms exist | Installed-runtime qualification required | High |
| Remote authentication abuse | Development SSH paths exist | Production remote architecture unknown | Critical for server |
| Authorization cache staleness | Revisions exist in some flows | No unified invalidation contract | High |
| Audit repudiation | No unified audit schema | Decisions may be difficult to reconstruct | Medium/High |

UI restrictions must never be treated as security boundaries. The relevant
boundaries are service authorization, kernel capability validation, kernel
process/session isolation, and actual filesystem/resource enforcement.

## 11. Testing and Qualification Matrix

No tests were executed during this audit. The following are source-present test
locations, not passing qualification results.

| Area | Existing source coverage | Missing qualification |
|---|---|---|
| Password verification | `services/sunlight-uac/src/auth.rs` | Disabled/locked/expired accounts and provider failures |
| Account/group parsing | `services/sunlight-uac/src/accounts.rs` | Supplementary-group enforcement and revisions |
| Capability lifecycle | `kernel/src/capability/lifecycle_tests.rs` | Installed-runtime and cross-service qualification |
| Session authority | `kernel/src/capability/session_authority_tests.rs` | Multi-user logout, lock, and descendant cleanup |
| IPC identity | `kernel/src/ipc/reply_identity.rs` and IPC generation tests | Full privileged endpoint matrix |
| VFS policy | VFS policy, directory, and runtime tests | Cross-user, forged context, and alternate-entry bypass |
| Filesystem permission | `sunlight-fs/src/permission.rs` | Supplementary groups and stable identity mapping |
| Service capabilities | IPC and kernel service capability tests | Manifest-to-operation mapping |
| Login identity | `sunlight-tty/src/login.rs` | Concurrent users, long identities, external mapping |
| RunAs | RunAs authorization and kernel source tests | Non-admin roles, headless behavior, feature inclusion |
| Secrets | Secret-store interfaces/tests | Crash, dump, swap, log, rotation, and revocation |
| Certificates | TLS/certificate source/tests | CA installation, replacement, expiry, and revocation |
| Remote access | SSH development/service tests | Production SSH authentication and session cleanup |
| Guest | Presentation tests only | Disposable storage, expiry, cleanup, and policy |
| LDAP/LDAPS | No implementation tests identified | Provider, mapping, outage, caching, and group policy |

Required qualification layers:

1. Unit tests for identity normalization, account state, groups, policy, and grants.
2. Service integration tests for UAC, sessiond, VFS, secrets, TLS, and remote login.
3. IPC tests with forged payload identities and mismatched caller badges.
4. Kernel tests for expiry, revocation, generation mismatch, exit, and exec.
5. Installed-VM qualification using the existing QCOW2 workflow.
6. Real hardware qualification where devices, boot, storage, firmware, or trust
   hardware affect the security claim.

No qualification should be claimed until the installed payload corresponds to
the tested build and the relevant runtime boundary has been exercised.

## 12. Phased Engineering Roadmap

### Phase 0 — Security authority baseline

**Objective:** Establish a single authority model and threat inventory.

**Evidence:** Authority is currently distributed across UAC, VFS, sessiond,
service manifests, and kernel capability code.

**Work:** Create a privileged-operation inventory, ownership matrix, grant
taxonomy, security-event taxonomy, and failure-mode policy.

**Dependencies:** None. **Complexity:** Medium. **Priority:** P0.

**Acceptance:** Every privileged operation identifies caller, entry point,
enforcement component, authority, bypass paths, and tests. UI restrictions are
explicitly excluded from security-boundary claims.

**Exit:** Product and security owners approve the authority matrix.

### Phase 1 — Canonical local identity and account lifecycle

**Objective:** Define stable local identity independent of login names and UID/GID.

**Work:** Add the identity contract, account states, normalization, credential
epoch, identity source, deletion/rename semantics, and long-name-safe IPC.

**Affected areas:** `ipc/src/accounts.rs`, passwd parsing, UAC account service,
session structures, filesystem ownership, and audit records.

**Dependencies:** Phase 0. **Complexity:** High. **Priority:** P0.

**Acceptance:** Login, session, RunAs, VFS, and audit all use stable AccountId;
disabled/locked accounts are handled consistently; no security decision relies
on display name or username alone.

### Phase 2 — Groups, ownership, and resource authorization

**Objective:** Make local group and ownership policy effective at the actual VFS
and filesystem enforcement boundaries.

**Work:** Implement kernel-validated supplementary groups, group revisions,
resource-owner mapping, effective-group snapshots, and separate administrative
roles.

**Dependencies:** Phase 1. **Complexity:** High. **Priority:** P0 for
organizational desktop; P1 for a minimal single-user server.

**Acceptance:** Group-based access is enforced at VFS; group removal invalidates
future authorization; administrative groups do not grant unrestricted authority.

### Phase 3 — Authorization policy and Broker contract

**Objective:** Replace scattered decisions with an explicit policy-to-capability
contract.

**Work:** Define request, decision, task, resource, operation, approval,
assurance, policy revision, audit, and default-deny semantics.

**Dependencies:** Phases 0–2. **Complexity:** High. **Priority:** P0.

**Acceptance:** Policy consumes kernel-bound requester identity; authentication
success never implies unrelated authority; graphical, terminal, and headless
requests use the same contract.

### Phase 4 — Capability lifecycle and enforcement completion

**Objective:** Generalize the existing kernel grant mechanisms into a complete
capability model.

**Work:** Define uniform grant schema, revision binding, attenuation, reusable
capability limits, revocation handles, service resource manifests, and audits.

**Dependencies:** Phase 3. **Complexity:** High. **Priority:** P0.

**Acceptance:** Grants cannot be replayed, substituted, broadened, or used by
another recipient; session, policy, account, group, and credential changes have
defined invalidation behavior.

### Phase 5 — Desktop sessions, RunAs, and Guest

**Objective:** Complete the desktop profile on shared identity, policy, and
capability infrastructure.

**Work:** Unify login/unlock/RunAs providers, remove the 12-byte handoff limit,
implement disposable Guest, qualify multiple-user isolation, and assign
application runtime capabilities.

**Dependencies:** Phases 1–4. **Complexity:** High. **Priority:** P0 for an
organizational desktop.

**Acceptance:** Logout/lock/revoke behavior is qualified; Guest storage is
isolated and cleaned; applications operate without unnecessary prompts; long
identities survive all session boundaries.

### Phase 6 — Server services and headless administration

**Objective:** Make server workloads non-interactive, service-scoped, and
remotely administrable.

**Work:** Define service accounts, resource-scoped startup manifests,
method-level service authorization, secret/certificate grants, production
remote login, and outage/recovery behavior.

**Dependencies:** Phases 1–4. **Complexity:** High. **Priority:** P0 for a
production-oriented server.

**Acceptance:** Normal services require no human password; unrelated resources
and services are inaccessible; remote administration is task-authorized; stale
authority does not survive restart.

### Phase 7 — Secret, certificate, and audit infrastructure

**Objective:** Close credential, key, trust, and forensic gaps.

**Work:** Define memory hygiene, crash/dump/swap policy, secret rotation,
service-scoped secret access, trust-store mutation, certificate renewal, and
audit integrity.

**Dependencies:** Phases 1, 3, 4, and profile consumers. **Complexity:** High.
**Priority:** P0 for server; P1 for desktop.

### Phase 8 — LDAP/LDAPS and organizational identity

**Objective:** Integrate external identity without placing directory policy in
the kernel.

**Work:** Implement the provider boundary, LDAPS validation, organization CA
configuration, external-to-local AccountId mapping, group resolution, offline
policy, disablement propagation, and conflict handling.

**Dependencies:** Phases 1–7. **Complexity:** High. **Priority:** P1 for
managed organizational deployments; optional for standalone releases.

**Acceptance:** External subjects map only to explicit local identities;
successful bind never selects privileges; groups are revisioned; offline access
is policy-controlled; external disablement invalidates future access.

### Phase 9 — Full qualification and release gates

**Objective:** Convert source-level security claims into runtime evidence.

**Dependencies:** All profile-required phases. **Complexity:** High.
**Priority:** Required before production release.

**Exit:** Source tests, IPC boundaries, installed payload identity, desktop or
server gates, and documented limitations all meet release requirements.

## 13. Architectural Decisions Requiring Product Owner Approval

1. Is a stable opaque AccountId mandatory, and are UID/GID compatibility values
   retained indefinitely?
2. Is UID 0 the only unrestricted administrator, or are task-specific roles
   required for network, service, software, device, and certificate operations?
3. Are resource groups and administrative roles separate namespaces?
4. Which operations accept a user’s own password, administrator approval,
   certificates, tokens, or service credentials?
5. Which capabilities are request-lifetime, task-lifetime, session-lifetime, or
   reusable?
6. Can cached external identities log in offline, for how long, and with which
   operations disabled?
7. Is Guest disposable by default, and which network/device features are allowed?
8. Is SSH the first production remote protocol?
9. Which audit events are retained, and how is audit integrity protected?
10. Which services continue with cached runtime capabilities when UAC or external
    identity providers are unavailable?

## 14. Risks, Dependencies, and Open Questions

Highest risks:

- Treating UID 0 as the complete administrative model.
- Assuming group policy is enforced merely because group types exist in IPC.
- Treating current Guest presentation as account isolation.
- Allowing RunAs or remote login to bypass common authorization policy.
- Issuing grants without policy, group, or credential revision binding.
- Expanding kernel credentials without a clear ownership boundary.
- Introducing LDAP before stable local identity and offline semantics exist.
- Treating source tests as qualification evidence without executing them against
  the installed payload.
- Assuming endpoint lookup restrictions fully scope resource access.
- Leaking secrets through error, panic, dump, or audit paths.

Open questions that remain **UNKNOWN / REQUIRES RUNTIME QUALIFICATION** include:

- Whether native RunAs is enabled in every intended release profile.
- Whether all privileged IPC endpoints have the expected capability restrictions.
- The complete production SSH architecture and descendant cleanup behavior.
- The behavior of all capability classes after Broker restart.
- Whether credentials can enter crash dumps or swap.
- Whether secret and certificate operations are kernel-bound to service identity.
- How externally owned files are represented locally.
- What happens when external groups change during an active session.
- How the first organizational administrator is provisioned securely.
- How AccountIds survive reinstall, restore, or migration.
- The required hardware trust model.
- Which events are required for organizational compliance.

## 15. Recommended First Implementation Milestone

### Security Authority Contract and Local Identity Baseline

This milestone should establish:

1. Canonical `AccountId`.
2. Separate login name, canonical name, display name, UID, GID, and external subject.
3. Account states: active, locked, disabled, expired, guest, and deleted.
4. Primary and supplementary group semantics.
5. Separate resource groups and administrative roles.
6. A common authentication-provider result.
7. A common authorization request and decision.
8. A common Broker grant schema.
9. Recipient, identity, policy revision, credential epoch, scope, lifetime, and
   audit binding for every grant.
10. An inventory of every privileged operation and enforcement point.
11. Default-deny and outage behavior.
12. A test matrix and release gates defined before implementation.

This milestone should not begin with LDAP, a broad permission rewrite, or a new
graphical UAC flow. Those features depend on the identity and authority
contracts above.

### Minimum exit criteria

- Local login, RunAs, sessiond, UAC, VFS, and kernel sessions use a consistent
  identity vocabulary.
- Supplementary-group behavior is explicitly decided.
- Disabled and locked account behavior is defined.
- Every grant type has scope, lifetime, recipient, revocation, and replay semantics.
- Each privileged operation has a documented enforcement point.
- Desktop and server failure behavior is documented.
- Source-level tests exist for the contract.
- No security claim is marked qualified without installed-runtime evidence.

The current repository provides a strong kernel/session lifecycle base, but
organizational security readiness depends on making identity, group membership,
policy decisions, and capability issuance one coherent contract rather than a
collection of individually strong mechanisms.
