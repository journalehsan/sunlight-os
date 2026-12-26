# Wise Owl Bootstrap Knowledge Taxonomy

- **Document ID:** `WOK-TAXONOMY-001`
- **Domain:** Corpus Governance
- **Subdomain:** taxonomy and scope
- **Short description:** Defines the stable domain and identifier structure for the bootstrap corpus.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

This document covers the 13 knowledge domains, stable document IDs and scope rules used under `docs/wiseowl/informations/`.

## Main content

Knowledge documents use `WOK-<DOMAIN>-<NNN>`. Domain codes are stable: `GEN` General Computing, `OS` Operating Systems, `PROC` Processes and Synchronization, `MEM` Memory, `FS` Filesystems and Storage, `NET` Networking Fundamentals, `PROT` Network Protocols, `PROG` Programming, `RUST` Rust and Systems Programming, `UNIX` Linux and Unix, `ENG` English and Technical Terminology, `SUN` SunlightOS and `OWL` Wise Owl.

| Directory | Code | Coverage |
|---|---|---|
| `01-general-computing` | GEN | Layered systems, data representation, hardware/software boundaries |
| `02-operating-systems` | OS | OS responsibilities, privilege, boot, services and IPC |
| `03-processes-threads-scheduling` | PROC | Processes, threads, scheduling, synchronization and signals |
| `04-memory-management` | MEM | Allocation, virtual memory, protection, caching and swap |
| `05-filesystems-storage` | FS | Namespaces, storage I/O, metadata and crash consistency |
| `06-networking-fundamentals` | NET | Layers, IP delivery, local configuration and sockets |
| `07-network-protocols` | PROT | TCP, UDP, DNS, HTTP, TLS and Unix domain sockets |
| `08-programming-fundamentals` | PROG | Types, state, algorithms, errors, tests and debugging |
| `09-rust-systems-programming` | RUST | Ownership, traits, concurrency, unsafe, `no_std` and FFI |
| `10-linux-unix` | UNIX | Processes, descriptors, shell behavior and Linux ABI concepts |
| `11-english-technical-terminology` | ENG | Precise explanations, procedures, uncertainty and evidence |
| `12-sunlightos` | SUN | Platform ownership, boot, storage, networking, applications and desktop |
| `13-wise-owl` | OWL | Memory layers, ingestion, grounding, policy, console and limits |

## Definitions and terminology

**Domain:** top-level subject area. **Stable ID:** identifier that should not change when a filename or title is edited. **Source corpus:** human-reviewable documents authored for later qualification. **Qualification:** evidence gathering needed before a runtime capability is accepted.

## Practical examples

A document about TCP belongs in `07-network-protocols` and uses an ID such as `WOK-PROT-001`. A document about SunlightOS `net_server` belongs in `12-sunlightos` and uses `WOK-SUN-005`.

## Related concepts

[`README.md`](README.md); [`TEMPLATE.md`](TEMPLATE.md); document ingestion and lexical retrieval in [`../WISE_OWL_DOCUMENT_INGESTION.md`](../WISE_OWL_DOCUMENT_INGESTION.md).

## Source references

- User task `OWL-KNOWLEDGE-01A`.
- Existing Wise Owl and SunlightOS repository documentation under `docs/wiseowl/`, `docs/architecture/`, `docs/networking/` and `docs/storage/`.

## Limitations and uncertainty

The taxonomy is an authoring organization, not a tokenizer, embedding schema or runtime database design. A future qualification phase may add domains or split documents after retrieval measurements.
