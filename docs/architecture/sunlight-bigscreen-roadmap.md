# SUNLIGHT-BIGSCREEN-01 — Big Screen and Automotive Direction

**Status:** architecture and research roadmap, 2026-12-29. No television or automotive product is implemented.

Big Screen reuses the kiosk fullscreen session, Display Server, Sunlight UI, Application Catalog, SunApp identity and launch contracts. Its original Sunlight interface uses large tiles, directional focus, remote/controller navigation, categories, favorites, accessible typography, HDMI/display settings and audio-device management. Providers own media browsing, playback, account protocols and application behavior.

```mermaid
flowchart TD
  Session[Fullscreen session] --> Shell[Big Screen shell]
  Shell --> Catalog[Application Catalog + SunApp identity]
  Shell --> Focus[Directional focus and remote input]
  Shell --> Settings[Display and audio settings]
  Shell --> Providers[Media and application providers]
```

| Milestone | Required implementation | Native acceptance gates |
|---|---|---|
| `SUNLIGHT-BIGSCREEN-01` | Tile shell, focus graph, remote/controller bindings and display/audio surfaces | Deterministic directional navigation; fullscreen launch/return; readable low-resolution layout; no focus trap. |
| `SUNLIGHT-BIGSCREEN-02` | Media ecosystem adapters, browsing, favorites and playback recovery | Provider failure isolation, audio-device changes, resume/restart and long-running stability. |
| `SUNLIGHT-AUTO-ROADMAP-01` | Research requirements and safety cases only | Driver-distraction, fail-safe and hardware qualification plans approved before implementation. |

Television platforms are interaction references only. The design remains Sunlight-native and does not copy a proprietary interface.

Automotive infotainment may eventually reuse fullscreen presentation, physical/touch navigation, media, navigation, audio, connectivity and fleet updates. It remains isolated from safety-critical vehicle control systems. Future work requires driver-distraction restrictions, safe degradation, secure boot/update evidence, hardware lifecycle qualification and a separate safety review. This roadmap excludes steering, braking, propulsion and other vehicle-control implementation.
