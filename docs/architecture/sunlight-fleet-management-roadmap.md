# SUNLIGHT-FLEET-01 — Fleet Management and Device Agent Roadmap

**Status:** proposed architecture, 2026-12-29. No fleet backend or agent is implemented by this document.

Fleet Management can ship as a Sunlight Online module or reusable on-premises deployment. Both use Rust/Actix-web, PostgreSQL/SQLx, React/TypeScript, the Sunlight Design System and trusted HTTPS.

```mermaid
flowchart LR
  Admin[React administration console] --> API[Actix-web Fleet API]
  API --> DB[(PostgreSQL / SQLx)]
  API --> Repo[SunApp + system release domains]
  API -->|outbound HTTPS| Agent[Ring 3 device agent]
  Agent --> Policy[Kiosk/signage profile]
  Agent --> Updater[Qualified installer/System Updater]
  Agent --> Health[Health and deployment receipts]
```

The agent authenticates a unique device, pins trusted server identity, polls or receives bounded events over an outbound connection, validates signed versioned desired state, applies typed operations, reports results and preserves the last valid state while offline. Operations include enrollment, profile apply, authorized AppId restart, staged SunApp update, system-generation request, reboot after health checks and bounded health reporting. There is no arbitrary command, path or shell operation.

Inventory includes device identity, group, profile, display assignment, OS generation, application versions, health and last-seen time. It excludes dashboard pixels, page contents and unnecessary telemetry. Roles, tenants and device groups are checked at every API operation; audit records include actor, target, signer/version, result and rollback disposition.

| Milestone | Required implementation | Acceptance gates |
|---|---|---|
| `SUNLIGHT-FLEET-01` | Enrollment, inventory, agent heartbeat, backend and console | Enrollment/revocation, outbound-only transport, audit trail, offline LKG. |
| `SUNLIGHT-FLEET-02` | Remote configuration, groups, assignments and authorized restart | Invalid/stale config rejected; group isolation; restart receipt; no shell/filesystem grant. |
| `SUNLIGHT-FLEET-03` | Staged app/system updates, health thresholds and rollback | Test → pilot → production sequencing; bad signature/download/boot/app recovery; identity and State preserved. |
| `SUNLIGHT-KIOSK-QUALIFICATION-01` | Enterprise virtual deployment | One endpoint passes before pilot; VMware Horizon/PCoIP/Blast remain separate integration gates. |

Independent SunApps, optional system features, incremental patches and full image upgrades remain separate domains. Fleet selects policy and observes receipts; the qualified installer/System Updater owns staging, signature verification, generation activation and rollback. A failed health threshold halts the group.

Use bounded polling/event delivery, resumable downloads, idempotent operations and explicit timeouts. Measure enrollment and receipt latency, agent CPU/RSS, offline duration, bandwidth and recovery time. Production claims require real deployment evidence.
