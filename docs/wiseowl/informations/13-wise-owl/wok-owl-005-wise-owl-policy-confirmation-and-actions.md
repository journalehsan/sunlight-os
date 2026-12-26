# Wise Owl Policy, Confirmation and Actions

- **Document ID:** `WOK-OWL-005`
- **Domain:** Wise Owl Architecture and Capabilities
- **Subdomain:** typed proposals and fail-closed authority
- **Short description:** Explains the boundary from conversation to a possible system action.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Action Intent, validation, policy decisions, confirmation authority, readiness, executor scope and audit.

## Main content

Reasoning can propose a typed `ActionIntent`; it cannot call a service, syscall, shell or executable path. Validation checks the complete operation, target, parameters, identity and Runtime Context generation. The immutable policy returns `Allowed`, `Denied`, `ConfirmationRequired` or `Unknown`; unknown does not become allowed.

Confirmation Authority creates exact, expiring, session-bound, single-use grants for the approved intent and performs final revalidation. `ReadyForExecution` is a non-executing envelope. The documented v1 executor accepts only a narrow typed subset such as opening a registered application or settings page and delegates final resolution to the existing SunlightOS launcher.

## Definitions and terminology

**Action Intent:** typed proposal. **Policy Decision:** versioned result for a validated proposal. **Confirmation Grant:** exact user authorization bound to the intent and context. **ReadyForExecution:** non-effecting readiness envelope. **Executor:** component that dispatches an accepted typed operation.

## Practical examples

“Open Control Panel” can be a typed settings operation. “Run this arbitrary shell text” is not a valid v1 executor input. A user confirmation for one file and parameter set must not authorize a changed target.

## Related concepts

Authorization; sessions; UI; launch registry; audit; privacy.

## Source references

- [`wiseowl-policy-engine-v1.md`](../../wiseowl-policy-engine-v1.md)
- [`wiseowl-action-intent-v1.md`](../../wiseowl-action-intent-v1.md)
- [`wiseowl-confirmation-authority-v1.md`](../../wiseowl-confirmation-authority-v1.md)
- [`WISEOWL_TRUSTED_ACTION_EXECUTOR_V1.md`](../../WISEOWL_TRUSTED_ACTION_EXECUTOR_V1.md).

## Limitations and uncertainty

The action architecture is bounded and versioned. It does not establish general autonomous execution, raw command execution or broad system administration.
