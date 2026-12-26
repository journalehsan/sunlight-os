# Uncertainty, Versioning and Source Quality

- **Document ID:** `WOK-ENG-003`
- **Domain:** English Language and Technical Terminology
- **Subdomain:** honest technical claims
- **Short description:** Provides a vocabulary for separating current facts, plans and unknowns.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Current, implemented, integrated, verified, proposed, deprecated, version dependent and unverified.

## Main content

Use status words consistently. **Documented** means a design or contract is written. **Implemented** means code exists. **Integrated** means the normal path reaches it. **Verified** means a named test or observation exercised it. **Proposed** means a future choice. **Unknown** means evidence is insufficient. A feature can be implemented and unverified, or documented and not implemented.

Source quality depends on proximity to the claim. A protocol standard is stronger for wire semantics than a blog post. A repository source audit is strong evidence for source wiring but not for runtime behavior. A guest trace is evidence for that image and run, not every build.

## Definitions and terminology

**Primary source:** specification, source code, test output or direct measurement closest to the claim. **Secondary source:** explanation derived from primary material. **Version dependent:** behavior that may change across releases or configurations. **Qualification:** planned evidence needed to accept a capability.

## Practical examples

Write “the code registers `wiseowl.brain.v1`; native QEMU execution was not verified in this audit” when both facts matter. Do not compress them into “Wise Owl is verified.”

## Related concepts

Testing; provenance; citations; release identity; reproducibility.

## Source references

- RFC 2119, requirement language: https://www.rfc-editor.org/rfc/rfc2119
- Rust release documentation: https://doc.rust-lang.org/book/appendix-05-editions.html
- Wise Owl roadmap status vocabulary: [`WISEOWL_MERCURY_ROADMAP.md`](../../WISEOWL_MERCURY_ROADMAP.md).

## Limitations and uncertainty

Status labels are only useful when paired with the source, version and test scope. Historical evidence can become stale after source or packaging changes.
