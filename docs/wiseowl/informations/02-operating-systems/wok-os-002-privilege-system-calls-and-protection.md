# Privilege, System Calls and Protection

- **Document ID:** `WOK-OS-002`
- **Domain:** Operating Systems Fundamentals
- **Subdomain:** rings and syscall contracts
- **Short description:** Explains how restricted programs request privileged operations.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

CPU privilege levels, system calls, argument validation, credentials, capabilities and fail-closed behavior.

## Main content

A system call is a controlled transition from user code to an operating-system entry point. The kernel must derive the caller from the live execution context, validate pointers and lengths, check credentials and capabilities, and return a defined result. User-provided fields such as a claimed PID or UID are data, not proof of authority.

Privilege is separate from identity. A process may have a numeric UID and still lack a capability needed for a sensitive operation. Protection also includes lifetime: a grant can expire, a session can end, and a resource can be replaced while an old identifier remains in memory. Robust paths bind authority to the requester, operation, target and relevant generation.

## Definitions and terminology

**System call:** an ABI entry into privileged operating-system code. **Credential:** identity information used in access decisions. **Capability:** an unforgeable or kernel-verified permission token or bit. **Privilege level:** a hardware or software protection domain. **TOCTOU:** a time-of-check to time-of-use race.

## Practical examples

A file deletion request should use the kernel’s live caller and current filesystem state. If a path is checked, then the target is replaced before deletion, the operation needs a stable object or a revalidation step.

## Related concepts

Authentication; authorization; process credentials; race conditions; IPC provenance.

## Source references

- POSIX Base Specifications: https://pubs.opengroup.org/onlinepubs/9699919799/
- Intel SDM: https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html
- SunlightOS security authority: [`SUNLIGHT-SECURITY-AUTHORITY-01.md`](../../../security/SUNLIGHT-SECURITY-AUTHORITY-01.md).

## Limitations and uncertainty

Exact syscall ABIs, capability models and privilege mechanisms are platform specific. A policy document may describe intended enforcement without proving that the current binary enforces it.
