# SUNLIGHT-KIOSK-01 — Restricted Fullscreen Shell Roadmap

**Status:** proposed architecture, 2026-12-29. No kiosk implementation is claimed.

The kiosk is a session profile with a configurable fullscreen shell. It launches authorized SunApps, owns recovery and navigation policy, and delegates dashboard, media or business behavior to provider applications.

```mermaid
flowchart LR
  Boot[Authenticated boot] --> Session[Kiosk session admission]
  Session --> Policy[Profile + allowlist + display policy]
  Policy --> Shell[Fullscreen shell]
  Shell --> App[Authorized SunApp]
  App -->|exit/crash| Watch[Supervisor and recovery]
  Watch --> Shell
  Admin[UAC-authorized recovery] --> Session
```

| Requirement | Existing foundation | Required work |
|---|---|---|
| Session startup | `sunlight-sessiond`, `sunlightd` | Profile admission, readiness and recovery semantics. |
| Fullscreen and focus | `services/sunlight-display`, `sunlight-ui` | Shell surface and compositor-enforced focus rules. |
| Launch authorization | SunApp identity/catalog and capability policy | Allowlist binding to profile and session identity. |
| Escape prevention | UAC, `DesktopShortcut`, session boundaries | Route prohibited chords through policy; retain authorized recovery. |
| Persistence | State Storage and profile policy | Versioned profile, rollback and corruption handling. |
| Failure recovery | Supervisor restart/readiness | Crash classification, backoff and safe fallback surface. |

## Milestones and native gates

| Milestone | Required implementation | Acceptance gates |
|---|---|---|
| `SUNLIGHT-KIOSK-01` | Restricted shell, profile schema, allowlist and recovery | Cold boot starts profile; crash restarts; prohibited shortcuts fail; authorized exit succeeds; power loss restores profile. |
| `SUNLIGHT-SIGNAGE-01` | Dashboard provider, schedules, assignments, LKG cache and health | Qualified browser loads; network interruption preserves LKG; certificate failure refuses content; assignment is deterministic. |
| `SUNLIGHT-KIOSK-QUALIFICATION-01` | Disposable virtual deployment procedure | One VM passes unattended, offline, recovery and resource gates before pilot. |

Measure boot-to-shell time, restart-loop bounds, RSS/CPU during 24/72-hour soaks, frame/input latency and process/IPC settlement on the selected VM class. Exact thresholds belong in the qualification report after a baseline run.

Kiosk restrictions are enforced by session admission, capabilities, launch authorization, Display ownership and shortcut routing. Hiding controls is only presentation. Recovery must use a physical or authenticated management channel and must not grant a general shell.
