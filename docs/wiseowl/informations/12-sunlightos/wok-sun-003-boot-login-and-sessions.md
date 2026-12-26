# Boot, Login and Sessions

- **Document ID:** `WOK-SUN-003`
- **Domain:** SunlightOS Architecture and User-facing Capabilities
- **Subdomain:** startup and identity
- **Short description:** Explains the documented boot-to-login and session creation path.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Limine, kernel startup, init, TTY, UAC, Session Manager, credentials, desktop activation and TTY tabs.

## Main content

The documented path begins with Limine loading the kernel. The kernel initializes memory, hardware, scheduling and bootstrap processes, then transfers execution to Ring 3. `tty_server` renders login and handles the full-screen console; UAC verifies local credentials and obtains a kernel-bound login proof; Session Manager registers an Account session and launches the selected desktop or TTY shell.

Desktop activation is a sequence: Session Manager prepares the session and launches Vortex Shell, Vortex reports readiness, Session Manager enters the appropriate state and Display presents the desktop. TTY tabs, shell processes and kernel terminal rings have separate identities. Logout, switching surfaces and closing one tab are different lifecycle operations.

## Definitions and terminology

**UAC:** user authorization and credential verification service. **Session Manager/sessiond:** owner of session lifecycle and children. **TTY:** terminal service and login/console surface. **Vortex Shell:** desktop shell. **Session epoch:** generation that fences stale session authority.

## Practical examples

A successful password check is not the same as a running desktop. A valid session proof must be bound to the actual requester and consumed according to the kernel/session contract.

## Related concepts

Authentication; credentials; process lifecycle; Display; terminals; capabilities.

## Source references

- [`sunlight-boot-login-arch-audit.md`](../../../architecture/sunlight-boot-login-arch-audit.md)
- [`session-manager/README.md`](../../../session-manager/README.md)
- [`SUNLIGHT-SECURITY-AUTHORITY-01.md`](../../../security/SUNLIGHT-SECURITY-AUTHORITY-01.md).

## Limitations and uncertainty

The boot/login audit is a source audit and explicitly separates source wiring from guest execution evidence. Concurrent-user isolation, headless login and some remote paths remain qualification topics.
