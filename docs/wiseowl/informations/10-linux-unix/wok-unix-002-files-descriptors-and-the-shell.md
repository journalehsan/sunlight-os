# Files, Descriptors and the Shell

- **Document ID:** `WOK-UNIX-002`
- **Domain:** Linux and Unix Concepts
- **Subdomain:** command-line interfaces
- **Short description:** Explains how Unix-like programs use descriptors and shell commands.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Standard input/output/error, redirection, pipelines, exit status, environment and path lookup.

## Main content

A file descriptor is a small process-local reference to an open object. Standard input, output and error are conventions that let programs compose through redirection and pipes. A shell parses a command line, resolves a program according to its policy, creates or inherits descriptors and reports an exit status.

A command name is not the same as an executable file path. Shell aliases, built-ins, resolver rules, compatibility layers and application launchers can change what runs. Scripts should preserve byte streams, exit status and streaming behavior when those are part of the command contract.

## Definitions and terminology

**stdin/stdout/stderr:** conventional descriptors 0, 1 and 2. **Pipe:** descriptor pair connecting output to input. **Redirection:** replacing a command’s standard stream. **Environment:** inherited key/value process context. **PATH:** ordered command lookup list.

## Practical examples

`producer | consumer` requires the producer’s stdout to connect to the consumer’s stdin and requires both exit statuses to be handled according to the script’s policy.

## Related concepts

Processes; IPC; filesystems; permissions; terminal control.

## Source references

- POSIX Shell Command Language: https://pubs.opengroup.org/onlinepubs/9699919799/utilities/V3_chap02.html
- POSIX `open`, `dup2`, `pipe`, `exec`: https://pubs.opengroup.org/onlinepubs/9699919799/
- SunlightOS installation hierarchy: [`sunlight-filesystem-hierarchy.md`](../../../architecture/sunlight-filesystem-hierarchy.md).

## Limitations and uncertainty

Shell behavior differs between implementations. A command path listed in source or an installation manifest does not prove the command is available in a particular runtime profile.
