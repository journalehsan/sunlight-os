# SunlightOS Applications, Desktop and User Controls

- **Document ID:** `WOK-SUN-006`
- **Domain:** SunlightOS Architecture and User-facing Capabilities
- **Subdomain:** visible capabilities and HIG
- **Short description:** Summarizes the user-facing application and desktop ownership rules.
- **Document version:** 1.1
- **Creation date:** 2026-12-26

## Intended knowledge scope

Display, Vortex Shell, SunShell, application bundles, Helios, shortcuts, authorization and HIG guidance.

## Main content

Display owns composition, window management and input routing. Vortex Shell owns the panel, dock and desktop experience. SunShell executes commands in the terminal path. Native applications use SunlightOS interfaces; third-party applications use the documented SunApp bundle direction and may target native SunlightOS or Helios. Execution authorization is separate from bundle metadata and separate from filesystem, network or display permissions.

The Human Interface Guidelines recommend Display-managed decorations, shared semantic icons, keyboard access, light/dark themes, responsive layouts and bounded resource use. Desktop lifecycle shortcuts such as Ctrl+W, Ctrl+Q and Alt+F4 have ownership and confirmation semantics that applications must preserve.

## Service and session startup

In the documented ordinary system startup, sunlightd launches the Session Manager service (sunlight-sessiond). Session Manager owns subsequent session child launches.

## Definitions and terminology

**Display:** compositor and window/input owner. **Vortex Shell:** desktop shell. **SunShell:** terminal shell. **SunApp:** application bundle. **Helios:** compatibility environment. **Desktop shortcut:** system or application binding with documented ownership.

## Practical examples

A graphical app should request a window and follow Display geometry; it should not emulate a window manager. Wise Owl’s graphical console should use typed IPC and render responses rather than execute commands directly.

## Related concepts

HIG; window lifecycle; application identity; launch authorization; Wise Owl console.

## Source references

- [Repository reference](../../../architecture/sunlight-runtime-services-inventory.md)

- [`sunlight-human-interface-guidelines.md`](../../../design/sunlight-human-interface-guidelines.md)
- [`SunlightOS-Application-Architecture.md`](../../../apps/SunlightOS-Application-Architecture.md)
- [`lifecycle-shortcuts.md`](../../../desktop/lifecycle-shortcuts.md).

## Limitations and uncertainty

The application architecture contains planned and incomplete areas such as native Python, Wayland integration and manifest details. User-facing claims must follow the current implementation evidence.
