# Technical English: Precision and Scope

- **Document ID:** `WOK-ENG-001`
- **Domain:** English Language and Technical Terminology
- **Subdomain:** clear explanations
- **Short description:** Provides language patterns for accurate technical answers.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Terms, scope markers, active voice, causal statements, evidence and concise definitions.

## Main content

Technical English should identify the subject, action, condition and evidence. Prefer “the kernel validates the caller’s capability” over “capabilities are checked somewhere.” Use “can” for possibility, “does” for observed behavior, “is designed to” for documented intent and “is verified by” for executed evidence.

A good definition gives the category and the distinguishing property: “A process is a protected execution context with an address space and resources.” Avoid using one word for multiple states, such as “started” for spawned, ready and user-visible. State the scope of a claim near the claim so readers do not mistake a host test for a guest result.

## Definitions and terminology

**Fact:** statement supported by a source or observation. **Recommendation:** preferred action or design choice. **Assumption:** condition taken as true for an explanation. **Unknown:** information not established by current evidence. **Scope:** boundary of a claim.

## Practical examples

“The service registered its endpoint in the source” is narrower than “the service is running.” “The QEMU boot gate passed” is narrower than “the installed image works in production.”

## Related concepts

Evidence; uncertainty; documentation; terminology; source attribution.

## Source references

- Plain Language Guidelines, U.S. Government: https://www.plainlanguage.gov/guidelines/
- RFC 2119, requirement words: https://www.rfc-editor.org/rfc/rfc2119
- Repository evidence vocabulary: [`WISEOWL_MERCURY_ROADMAP.md`](../../WISEOWL_MERCURY_ROADMAP.md).

## Limitations and uncertainty

Technical terms evolve. Local project definitions take precedence for SunlightOS and Wise Owl terms when they are explicitly documented.
