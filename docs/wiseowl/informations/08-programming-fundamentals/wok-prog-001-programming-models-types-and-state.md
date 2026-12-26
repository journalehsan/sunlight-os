# Programming Models, Types and State

- **Document ID:** `WOK-PROG-001`
- **Domain:** Programming Fundamentals
- **Subdomain:** values and control flow
- **Short description:** Introduces the concepts needed to read and design programs.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Values, types, variables, functions, control flow, mutation, invariants and interfaces.

## Main content

A program transforms inputs into outputs while maintaining state. Types describe which values and operations are valid; functions define units of behavior; control flow selects and repeats work. Mutable state creates power and risk: every mutation should have an owner, an invariant and a defined failure path.

Types can make invalid states harder to represent, but type checking does not prove that an algorithm is correct or that an external response is trustworthy. Interfaces should state input bounds, ownership, errors and side effects. A function that returns success after scheduling work should distinguish acceptance from completion.

## Definitions and terminology

**Value:** data at a point in execution. **Type:** set of values and permitted operations. **Invariant:** condition preserved by operations. **Side effect:** externally visible change. **Precondition/postcondition:** requirements before and guarantees after an operation.

## Practical examples

For a bounded parser, define a maximum input length, reject malformed encoding, return a typed error and leave the destination unchanged on failure.

## Related concepts

Data structures; algorithms; errors; testing; API design; concurrency.

## Source references

- ISO/IEC 9899 C standard family, language concepts.
- Rust Book, chapters on ownership and types: https://doc.rust-lang.org/book/
- POSIX interfaces: https://pubs.opengroup.org/onlinepubs/9699919799/

## Limitations and uncertainty

Programming languages differ in evaluation order, integer overflow, aliasing and exception behavior. Examples are conceptual unless a language is named.
