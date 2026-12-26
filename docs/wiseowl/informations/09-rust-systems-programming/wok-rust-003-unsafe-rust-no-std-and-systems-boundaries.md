# Unsafe Rust, `no_std` and Systems Boundaries

- **Document ID:** `WOK-RUST-003`
- **Domain:** Rust and Systems Programming
- **Subdomain:** trusted low-level code
- **Short description:** Explains where Rust systems programs leave ordinary safety guarantees.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Unsafe operations, raw pointers, FFI, allocators, `no_std`, target ABIs, panic behavior and review boundaries.

## Main content

`unsafe` permits operations the compiler cannot prove safe, such as dereferencing raw pointers, accessing mutable statics or calling unsafe functions. It does not disable all checking; it places responsibility on the programmer to uphold documented invariants. Unsafe code should be small, encapsulated and reviewed against ownership, alignment, initialization, aliasing, concurrency and lifetime requirements.

`no_std` removes the standard library dependency and uses `core`; allocation may be supplied by `alloc` if the target provides an allocator. FFI adds an ABI and layout boundary where the other language’s rules apply. Kernel and embedded code must also define panic, interrupt, allocation and synchronization behavior.

## Definitions and terminology

**Unsafe block:** region where unsafe operations are permitted. **FFI:** foreign-function interface. **ABI:** calling, layout and binary contract. **`no_std`:** Rust environment without the standard library. **Soundness:** no safe caller can use an abstraction to cause undefined behavior if its contract is met.

## Practical examples

A safe wrapper around an MMIO register should validate address and access width once, then expose only operations the device contract allows. A raw pointer copied from a device buffer must remain valid until the device releases ownership.

## Related concepts

Ownership; DMA; interrupts; linker scripts; kernel ABI; testing.

## Source references

- Rustonomicon: https://doc.rust-lang.org/nomicon/
- Rust `core` library: https://doc.rust-lang.org/core/
- Rust FFI Omnibus concepts: https://doc.rust-lang.org/nomicon/ffi.html

## Limitations and uncertainty

Unsafe correctness is not inferred from compilation. Target-specific ABI, linker, CPU and device behavior require target tests or explicit architectural evidence.
