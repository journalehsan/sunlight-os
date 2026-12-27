# OWL-LOGIC-01 · Independent Mathematical and Logical Computation Foundation

**Date:** 2026-12-27  
**Status:** PARTIAL implementation and Linux qualification

This milestone adds `wiseowl-logic`, a small `no_std` Rust module reused by
Brain. It has no model, network, shell, dynamic evaluator, retrieval, or daemon
dependency. The existing GroundedChat session remains the lifecycle owner and
stores only the latest typed result for the bounded `Add <number> to that`
reference.

## Reused architecture

- `wiseowl-brain::chat::GroundedChat` remains the conversation lifecycle and
  ordinary retrieval fallback.
- Existing synthesis, Index, MemoryDB, provider, and optional SunLLM paths are
  unchanged for non-computation requests.
- The logic module is a first-class local capability; Guidance and Muscle
  Memory remain distributed precedents pending their dedicated milestones.

## Grammar and contracts

The parser accepts decimal or integer literals, whitespace, `+ - * / % ^`,
parentheses, unary `+ - !` and `NOT`, comparisons `== != < <= > >=`, and
Boolean `AND OR XOR` with the precedence `OR`, `XOR`, `AND`, comparisons,
addition, multiplication/modulo, power, unary, atom. Power is right
associative and accepts a non-negative integer exponent up to 32. Unicode
`×`, `÷`, and minus are normalized. Unknown identifiers, implicit
multiplication, strings, functions, assignments, and symbolic variables are
rejected.

Typed contracts include `ComputationRequest`, `Expr`, `Value`, `Rational`,
`BinaryOp`, `ComputationResult`, `TraceStep`, and typed `Error`. Rational values
use reduced signed `i128` numerator/positive `i128` denominator. Integer and
terminating decimal results are exact; non-terminating quotients are rendered
as reduced fractions. Overflow, zero division, type mismatch, invalid syntax,
and resource limits return explicit errors.

## Supported operations and limits

| Area | Supported | Deferred or rejected |
| --- | --- | --- |
| Arithmetic | integer/decimal `+ - * / %`, unary signs, `^`, precedence, parentheses | symbolic algebra, equations, floating point, implicit multiplication |
| Logic | `TRUE/FALSE`, `NOT`, `AND`, `OR`, `XOR`, numeric comparisons, equality | unknown propositions, first-order logic, unrestricted theorem proving |
| Wrappers | direct expressions, `Calculate 15% of 240`, `Is 9 greater than 4?`, local `Add 8 to that` | broad natural-language mathematics and ambiguous paragraphs |
| Containment | 512 input bytes, 128 tokens/nodes/operations, depth 32, 38 literal digits, exponent 32 | unbounded execution or truth-table enumeration |

The optional trace records actual evaluated binary operations. It is disabled
by default in the Brain fast path.

## Qualification

- Focused engine tests cover precedence, parentheses, exact rational division,
  Boolean evaluation, division-by-zero, and conservative negative routing.
- Brain integration tests prove direct results and local result composition do
  not invoke the retriever. Technical questions containing operators remain on
  ordinary routing.
- Linux: PASS for `cargo test --target x86_64-unknown-linux-gnu -p wiseowl-logic`
  and `cargo check --target x86_64-unknown-linux-gnu -p wiseowl-brain --lib`.
- Native SunlightOS compile: NOT_RUN. Installed guest execution and genuine UI
  screenshots: NOT_RUN. The generation 58 incident VM was not touched.
- Full host provider-counter, latency, memory, and screenshot qualification:
  PARTIAL; this checkout does not expose a dedicated computation counter or
  screenshot harness.

## Independence evidence

`wiseowl-logic` has no dependencies. Its evaluation path is pure Rust over
owned values and does not reference `wiseowl-brain::inference`, SunLLM,
Ollama, llama.cpp, HTTP, files, processes, or MemoryDB. `respond_with_inference`
and `respond_independently` explicitly return through the same local route for
recognized computation requests.

## Recommendations

`OWL-MUSCLE-01` should move wrapper recognition into a typed capability
registry and add held-out precision/coverage reporting. `OWL-GUIDANCE-01`
should make the deterministic route and budget auditable in a unified contract.
`OWL-THINKING-01` can use `ComputationRequest` and `compute_binary` as bounded
plan steps without converting values into English.
