# SUNLIGHT-EXPERIENCE-ROADMAP-01 — Experience Platform Architecture

**Status:** architecture and documentation milestone, 2026-12-29. This defines a reusable foundation for desktop, server, kiosk, signage, television and future automotive experiences. It does not implement or qualify those products.

SunlightOS has one protected core and configurable experience profiles. A profile selects services, policy and a shell; it does not create a kernel fork, duplicate the compositor, or move application business logic into the shell.

```mermaid
flowchart TD
  Fleet[Sunlight Fleet Management] -->|authenticated outbound control| Agent[Device Management Agent]
  Agent -->|typed desired state| Policy[Experience Policy and Session]
  Policy --> Shell[Specialized Fullscreen Shell]
  Shell --> Providers[Content and Application Providers]
  Shell --> Core[SunlightOS Core]
  Providers --> Core
```

## Existing foundation audit

| Area | Reusable implementation | Evidence status | Experience implication |
|---|---|---|---|
| Kernel and capabilities | `kernel/src/`, capability channels and syscall enforcement | **Focused qualification; broader native coverage varies** | Keep privilege in Ring 0 and issue narrow capabilities. |
| Display and compositor | `services/sunlight-display/`, fullscreen `WindowState`, focus and lifecycle routing | **Host/native work exists; hardware and full UI gates remain bounded** | Shell uses Display-owned windows and fullscreen state. |
| Vortex and UI | `services/sunlight-vortex-shell/`, `sunlight-ui/`, Horizon icons | **Desktop exists; dynamic catalog and some native UI gates remain partial** | Reuse presentation, focus, shortcuts and theme tokens. |
| Input | keyboard, USB mouse, session and desktop shortcut contracts | **Component-specific qualification** | Restricted input is policy and authorization, not hidden controls. |
| Session and supervision | `services/sunlight-sessiond/`, `services/sunlightd/` dependencies and readiness | **Implemented with lifecycle gaps documented** | Kiosk startup and recovery extend existing contracts. |
| SM, UAC and VFS policy | `services/sunlight-sm/`, `services/sunlight-uac/`, VFS and kernel capabilities | **Focused authorization evidence; no fleet grant** | Administrative exit and remote actions use typed, expiring authorization. |
| Persistent State | `sunlight-state-storage/` and State policy | **Partial; native durable root/state remains a gate** | Store profiles and last-known-good state through the State owner. |
| Networking and TLS | native networking, `sunlight-fetch`, rustls and certificate manager | **Feature-specific; native end-to-end gaps remain** | Outbound management and dashboard HTTPS require identity checks. |
| Browser | Rapid Rabbit, Golden Fish, SunJS and qualification docs | **Trusted fixtures and focused rendering; general web compatibility incomplete** | Signage treats browser compatibility as an explicit gate. |
| SunApps and distribution | manifests, launch contracts, repository and install policy | **Partial; dynamic catalog and native lifecycle gaps remain** | Providers are independent SunApps with explicit identity and permissions. |
| Servicing and DevVM | servicing policy, generation concepts and `tools/vm/dev.sh` | **Developer evidence; not production updater qualification** | Fleet calls the future qualified updater, never a host shortcut. |
| Sunlight Online | Actix/PostgreSQL artifact and app-domain direction | **Reusable server foundation; fleet domain not implemented** | Fleet may be a module or standalone deployment sharing contracts. |

Useful evidence anchors include [`ownership-boundaries.md`](ownership-boundaries.md), [`sunlight-system-servicing.md`](sunlight-system-servicing.md), [`sunlight-devvm-01.md`](sunlight-devvm-01.md), [`sunlight-devvm-02a.md`](sunlight-devvm-02a.md), [`SUNAPP-INTEGRATION-01.md`](../packages/SUNAPP-INTEGRATION-01.md), [`SUNAPP-DESKTOP-01.md`](../packages/SUNAPP-DESKTOP-01.md), [`RR-GF-BASELINE-01.md`](../browser/RR-GF-BASELINE-01.md), [`GF-DOM-01.md`](../browser/GF-DOM-01.md), [`certificate-manager.md`](../security/certificate-manager.md), [`sunlight-state-policy-01.md`](sunlight-state-policy-01.md), and the implementations under `services/sunlight-display/`, `services/sunlight-sessiond/`, `services/sunlightd/`, `services/sunlight-uac/`, `services/sunlight-sm/`, `sunlight-state-storage/`, `sunlight-ui/` and `services/sunlight-vortex-shell/`. Each report's PASS or PARTIAL result remains limited to its stated host, native, QEMU, UI or deployment scope.

## Ownership matrix

| Responsibility | Owner | Boundary |
|---|---|---|
| Window, fullscreen, focus, display mode | Display Server | Shell requests; compositor owns enforcement. |
| Session admission and startup | Session Manager / `sunlightd` | Profile declares units; supervisor owns lifecycle. |
| Application identity and launch | SunApp catalog/launcher | Shell consumes authorized entries; it does not invent paths. |
| Restricted navigation and admin exit | Experience Policy plus UAC | Default deny; UAC authenticates approved actions. |
| Dashboard/media/TV business logic | Specialized provider | Provider owns content, caching and domain protocol. |
| Profile persistence | Persistent State owner | No arbitrary protected-path writes by shell. |
| Enrollment and desired state | Fleet backend and device agent | Typed protocol, identity and audit; no remote shell. |
| System and application updates | SunApp installer / future System Updater | Separate trust domains, staged rollout and recovery. |

## Profiles and qualification boundary

| Profile | Selected shell/policy | Providers | Status |
|---|---|---|---|
| Desktop | Vortex desktop | Installed SunApps | Existing, partially qualified. |
| Server | No graphical shell or maintenance session | Services | Architectural profile. |
| Kiosk | Restricted fullscreen shell | Permitted SunApps | Planned. |
| Signage | Signage policy over kiosk shell | Dashboard/web provider | Planned; Rapid Rabbit gate required. |
| Big Screen | Directional fullscreen shell | Media and TV applications | Planned. |
| Automotive | Future safety-reviewed shell | Navigation/media/connectivity | Research only; no vehicle control. |

Every profile has default-deny application authorization, authenticated session identity, explicit display ownership, bounded resources and an authorized recovery path. Fleet commands are typed operations such as `restart_app`, `apply_profile`, `stage_update` and `reboot_after_health_check`; an agent never exposes arbitrary filesystem or shell access. The last valid profile remains active when the server is unreachable.

Qualification must separate source/host evidence, native build, native runtime, QEMU/DevVM evidence, UI evidence and production deployment evidence. No compatibility claim follows from a compile or trusted browser fixture alone.

## Dependency order

1. Establish a restricted fullscreen session on existing Display, Session, UAC and SunApp boundaries.
2. Build a local kiosk provider and recovery tests before fleet control.
3. Add enrollment, profiles, health and typed remote operations; reuse the future System Updater for updates.
4. Qualify one disposable virtual kiosk, then a controlled pilot.
5. Add Big Screen interaction and media providers after directional focus and display/audio contracts stabilize.
6. Keep automotive research separate from safety-critical vehicle control.
