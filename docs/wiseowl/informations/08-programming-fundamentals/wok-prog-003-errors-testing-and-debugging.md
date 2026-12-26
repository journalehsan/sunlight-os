# Errors, Testing and Debugging

- **Document ID:** `WOK-PROG-003`
- **Domain:** Programming Fundamentals
- **Subdomain:** evidence and failure handling
- **Short description:** Gives a disciplined approach to errors and verification.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Error categories, propagation, assertions, unit/integration/system tests, logs, traces and evidence boundaries.

## Main content

Errors should preserve enough information for the caller to decide what to do. Distinguish invalid input, unavailable dependency, permission denial, timeout, resource exhaustion, corruption and successful acceptance. Avoid turning unknown state into a default success.

Tests provide evidence for a scope. A unit test can validate a pure function; an integration test can validate components together; a boot or end-to-end test can validate an installed path. A log message is an observation, not a substitute for checking the resulting state. Debugging follows the failing path, reproduces the trigger, isolates the first violated invariant and verifies the smallest repair.

## Definitions and terminology

**Assertion:** executable check of an invariant. **Unit test:** test of a small isolated unit. **Integration test:** test across component boundaries. **Regression test:** test preserving a repaired behavior. **Evidence boundary:** explicit limit of what a test proves.

## Practical examples

If a service is “healthy” when its health request succeeds but its stats query fails, report partial or unknown data rather than inventing the missing fields.

## Related concepts

Observability; failure domains; contracts; qualification; reproducibility.

## Source references

- Rust testing guide: https://doc.rust-lang.org/book/ch11-00-testing.html
- POSIX error conventions: https://pubs.opengroup.org/onlinepubs/9699919799/
- SunlightOS development VM evidence guidance: [`sunlight-devvm-01.md`](../../../architecture/sunlight-devvm-01.md).

## Limitations and uncertainty

No finite test suite proves all behavior. A source build, host test or mock transport must not be reported as native installed execution unless that path was actually exercised.
