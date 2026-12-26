# Unix Process Model and Sessions

- **Document ID:** `WOK-UNIX-001`
- **Domain:** Linux and Unix Concepts
- **Subdomain:** fork, exec and supervision
- **Short description:** Introduces traditional Unix process creation and session concepts.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Process IDs, parent/child relationships, exec, exit, wait, process groups, sessions and terminals.

## Main content

Unix systems commonly separate process creation from program replacement: a process may create a child, the child may replace its image with `exec`, and the parent may wait for termination. Process groups and sessions organize jobs and terminals. A terminal or pseudo-terminal provides byte streams and control behavior, while a shell adds command parsing and job policy.

These concepts explain why process existence, program identity and terminal attachment are separate. A successful `exec` does not prove application readiness, and a shell prompt returning does not prove that background descendants ended.

## Definitions and terminology

**PID:** process identifier. **Exec:** replace the current process image. **Wait:** collect child termination state. **Process group:** collection used for job control. **Session:** collection of process groups associated with a controlling terminal.

## Practical examples

A shell can place a foreground pipeline in one process group, give it terminal control, wait for its status and then reclaim the terminal.

## Related concepts

Threads; terminals; signals; file descriptors; sessions; supervisors.

## Source references

- POSIX process interfaces: https://pubs.opengroup.org/onlinepubs/9699919799/
- Linux `credentials(7)`: https://man7.org/linux/man-pages/man7/credentials.7.html
- SunlightOS session audit: [`sunlight-boot-login-arch-audit.md`](../../../architecture/sunlight-boot-login-arch-audit.md).

## Limitations and uncertainty

Linux and Unix-like systems differ in namespaces, process creation APIs and supervision. A SunlightOS shell can share concepts while using a native process and session implementation.
