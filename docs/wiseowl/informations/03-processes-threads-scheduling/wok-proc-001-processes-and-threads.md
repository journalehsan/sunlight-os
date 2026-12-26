# Processes and Threads

- **Document ID:** `WOK-PROC-001`
- **Domain:** Processes, Threads, Scheduling and Synchronization
- **Subdomain:** execution units
- **Short description:** Defines processes and threads and explains their relationship.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Address spaces, process resources, thread execution state, handles, credentials and lifecycle.

## Main content

A process is a resource and protection container. It usually has an address space, open handles, credentials, signal state and relationships to child processes. A thread is an execution stream within a process; threads share process resources but have independent registers, stacks and scheduling state. Some systems use a different terminology or combine these concepts in their kernel object model.

Creating a process or thread is a lifecycle operation. The creator, credentials, inherited handles, namespace and termination behavior must be specified. A process can be present but blocked, stopped, exiting or detached from a user interface. Observing a window or receiving a process identifier is therefore insufficient to prove that the requested work completed.

## Definitions and terminology

**Process:** a protected execution and resource context. **Thread:** a schedulable execution stream. **Address space:** the virtual memory view used by a process. **Handle/file descriptor:** a reference to an operating-system object. **Exit status:** a bounded result reported when execution terminates.

## Practical examples

A shell starts a foreground command, connects its standard streams, waits for its status and then redraws the prompt. Closing the terminal window may request orderly termination without proving that every child has exited.

## Related concepts

Scheduling; virtual memory; file descriptors; signals; sessions; supervision.

## Source references

- POSIX process interfaces: https://pubs.opengroup.org/onlinepubs/9699919799/
- Linux `proc(5)`: https://man7.org/linux/man-pages/man5/proc.5.html
- SunlightOS boot/login audit: [`sunlight-boot-login-arch-audit.md`](../../../architecture/sunlight-boot-login-arch-audit.md).

## Limitations and uncertainty

The process model, clone semantics and lifecycle states vary across kernels. A PID is commonly reusable and must not be treated as a permanent identity without a generation or lifetime check.
