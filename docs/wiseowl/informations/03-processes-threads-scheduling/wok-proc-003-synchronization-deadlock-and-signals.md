# Synchronization, Deadlock and Signals

- **Document ID:** `WOK-PROC-003`
- **Domain:** Processes, Threads, Scheduling and Synchronization
- **Subdomain:** coordination and interruption
- **Short description:** Covers the main ways concurrent execution coordinates and fails.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Mutexes, condition variables, atomic operations, ordering, deadlock, cancellation and signals.

## Main content

Synchronization protects shared state and coordinates progress. A mutex provides mutual exclusion; a condition variable lets a thread sleep until a predicate may have changed; atomic operations provide indivisible operations with a defined memory ordering. The predicate belongs to the protected state, so condition-variable waits must recheck it after waking.

Deadlock requires a cycle of dependencies, such as thread A holding lock 1 and waiting for lock 2 while thread B does the reverse. Prevent it with a global lock order, smaller critical sections, try-lock and rollback, or a design that avoids shared locking. Signals and cancellation interrupt normal control flow and must preserve invariants during cleanup.

## Definitions and terminology

**Mutex:** mutual-exclusion lock. **Condition variable:** wait/notify coordination primitive. **Atomic:** indivisible operation on a shared value. **Memory ordering:** rules for visibility and reordering. **Deadlock:** cyclic waiting with no possible progress. **Signal:** asynchronous notification of a process or thread.

## Practical examples

A safe condition wait is conceptually `lock(); while (!ready) wait(); consume(); unlock();`. A service receiving cancellation should release resources and make its lifecycle state observable before reporting termination.

## Related concepts

Memory model; IPC; interrupts; cancellation; resource ownership; fault recovery.

## Source references

- POSIX threads and signals: https://pubs.opengroup.org/onlinepubs/9699919799/
- C++ memory model reference: https://en.cppreference.com/w/cpp/atomic/memory_order
- Rust memory ordering: https://doc.rust-lang.org/std/sync/atomic/enum.Ordering.html

## Limitations and uncertainty

The exact signal, cancellation and memory-ordering rules depend on the language and OS. Examples describe concepts and are not a complete correctness proof.
