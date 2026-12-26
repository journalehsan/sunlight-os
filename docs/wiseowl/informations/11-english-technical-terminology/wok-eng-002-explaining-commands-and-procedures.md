# Explaining Commands and Procedures

- **Document ID:** `WOK-ENG-002`
- **Domain:** English Language and Technical Terminology
- **Subdomain:** steps, effects and results
- **Short description:** Defines how to document command-line procedures safely and usefully.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Prerequisites, commands, inputs, outputs, side effects, exit status, rollback and verification.

## Main content

A procedure should state the starting condition, the command or action, expected output, resulting state and a verification step. Explain which values are placeholders and which must be exact. Describe destructive or privileged operations with their scope and failure behavior.

A command can succeed at parsing, dispatch, acceptance or completion. Use the result that the user needs: “the launcher accepted the request” differs from “the application became interactive.” When a command depends on an installed image, identify the image and compare its payload or generation with the source being discussed.

## Definitions and terminology

**Prerequisite:** condition required before a step. **Side effect:** state change beyond returned text. **Exit status:** process result code. **Rollback:** operation that restores a prior generation or state. **Verification step:** observation that checks the intended result.

## Practical examples

A procedure may say: “Run `networkctl status eth0`; verify that the interface has a current address and default route. An interface row alone is insufficient.”

## Related concepts

Shell; permissions; deployment; testing; reproducibility.

## Source references

- POSIX Shell Command Language: https://pubs.opengroup.org/onlinepubs/9699919799/utilities/V3_chap02.html
- SunlightOS development VM guide: [`sunlight-devvm-01.md`](../../../architecture/sunlight-devvm-01.md)
- SunlightOS installation mapping: [`sunlight-installation-manifest.md`](../../../architecture/sunlight-installation-manifest.md).

## Limitations and uncertainty

Commands and output formats change. A copied example may require adaptation to the current image, account, path or feature profile.
