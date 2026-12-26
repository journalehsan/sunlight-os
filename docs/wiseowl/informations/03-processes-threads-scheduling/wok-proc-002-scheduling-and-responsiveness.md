# Scheduling and Responsiveness

- **Document ID:** `WOK-PROC-002`
- **Domain:** Processes, Threads, Scheduling and Synchronization
- **Subdomain:** CPU time and wakeups
- **Short description:** Explains how schedulers choose runnable work and how applications remain responsive.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Runnable queues, priorities, fairness, blocking, preemption, latency, throughput and event-driven waiting.

## Main content

A scheduler chooses which runnable thread receives CPU time. Fairness distributes time over longer intervals; latency measures how quickly an important event is serviced; throughput measures completed work. A thread that waits for I/O should block or use an event-driven primitive instead of repeatedly polling. Busy polling can consume CPU while producing no useful progress.

Priorities and affinity can change behavior, but they do not replace correct synchronization. A high-priority thread can starve lower-priority work, and a lock held by low-priority work can cause priority inversion. Qualification should measure the process and guest separately from host virtualization overhead when applicable.

## Definitions and terminology

**Runnable:** eligible to execute. **Blocked:** waiting for an event or resource. **Preemption:** interrupting a running thread so another can run. **Latency:** time from an event to service. **Throughput:** completed work per unit time. **Priority inversion:** high-priority work waits for lower-priority work holding a needed resource.

## Practical examples

A daemon waiting for IPC should sleep in a receive operation. A periodic refresh can use a timer when fresh data is needed; a loop that checks the same flag continuously is a different, usually more expensive design.

## Related concepts

Threads; synchronization; timers; interrupts; power management; benchmarking.

## Source references

- Linux scheduler documentation: https://docs.kernel.org/scheduler/
- POSIX threads: https://pubs.opengroup.org/onlinepubs/9699919799/basedefs/pthread.h.html
- SunlightOS Wise Owl idle attribution notes are repository-specific and should be treated as measurement records.

## Limitations and uncertainty

Scheduler policy and timing guarantees are implementation dependent. A host CPU percentage from QEMU includes the virtual machine and cannot by itself identify guest-thread CPU use.
