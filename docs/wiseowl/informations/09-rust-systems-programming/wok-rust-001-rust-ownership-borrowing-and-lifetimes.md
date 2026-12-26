# Rust Ownership, Borrowing and Lifetimes

- **Document ID:** `WOK-RUST-001`
- **Domain:** Rust and Systems Programming
- **Subdomain:** memory safety model
- **Short description:** Explains the Rust concepts used to manage memory without a garbage collector.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Ownership, moves, borrowing, mutable exclusivity, lifetimes, slices, allocation and RAII.

## Main content

Rust assigns each value an owner. Moving a value transfers ownership; borrowing gives temporary access under rules that prevent invalid aliasing and use-after-free. A mutable borrow is exclusive for its duration, while shared borrows are read-only. Lifetimes describe relationships between references and ensure a reference does not outlive the data it points to.

These rules protect a large class of memory errors, but they do not prove protocol correctness, absence of deadlock or validity of data from outside the program. Resource cleanup follows scope through `Drop`, which is useful for locks, file handles and mappings when the owner is clear.

## Definitions and terminology

**Move:** transfer of ownership. **Borrow:** temporary reference to a value. **Lifetime:** region in which a reference is valid. **Slice:** borrowed view into a sequence. **RAII:** resource cleanup tied to object lifetime.

## Practical examples

A function can accept `&[u8]` to inspect a caller-owned byte buffer without taking ownership. A returned reference must be tied to data that remains alive after the function returns.

## Related concepts

Traits; error handling; unsafe Rust; concurrency; `no_std`; FFI.

## Source references

- The Rust Programming Language: https://doc.rust-lang.org/book/
- Rust Reference, ownership and borrowing: https://doc.rust-lang.org/reference/
- Rustonomicon: https://doc.rust-lang.org/nomicon/

## Limitations and uncertainty

The borrow checker cannot validate raw pointers, external devices, incorrect unsafe code or semantic invariants. Lifetime annotations describe validity relationships; they do not extend storage lifetime.
