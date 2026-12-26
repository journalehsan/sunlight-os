# Proposed corrected version — Wise Owl Bootstrap Knowledge Corpus

> This file is a proposed correction for OWL-KNOWLEDGE-01B. The original `../README.md` is preserved unchanged.

- **Document ID:** `WOK-CORPUS-001`
- **Domain:** Corpus Governance
- **Subdomain:** bootstrap knowledge authoring
- **Short description:** Indexes the initial human-reviewable knowledge corpus for Wise Owl.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

This directory contains foundational computing and systems knowledge, plus repository-grounded SunlightOS and Wise Owl architecture. It is authored source material for review and later qualification.

## Main content

The corpus covers 13 domains: General Computing, Operating Systems Fundamentals, Processes/Threads/Scheduling/Synchronization, Memory Management and Virtual Memory, Filesystems and Storage, Networking Fundamentals, TCP/UDP/DNS/HTTP/TLS/Unix Domain Sockets, Programming Fundamentals, Rust and Systems Programming, Linux and Unix Concepts, English Language and Technical Terminology, SunlightOS Architecture and User-facing Capabilities, and Wise Owl Architecture and Capabilities.

The Markdown files are not a claim that Wise Owl has learned, indexed, embedded or trained on this corpus. This phase performs knowledge authoring only.

## Definitions and terminology

**Source corpus:** human-reviewable Markdown documents. **Coverage:** subjects represented by authored documents. **Qualification:** later evidence gathering for source accuracy, retrieval behavior and runtime integration. **Known gap:** topic or behavior deliberately left incomplete or uncertain.

## Practical examples

A question about TCP should retrieve the protocol document in `07-network-protocols`; a question about the SunlightOS `net_server` ownership should retrieve the SunlightOS networking document in `12-sunlightos`. The latter must preserve repository-specific limitations even when the generic protocol document is more certain.

## Related concepts

[`TAXONOMY.md`](../TAXONOMY.md); [`TEMPLATE.md`](../TEMPLATE.md); existing Wise Owl ingestion design [`../WISE_OWL_DOCUMENT_INGESTION.md`](../../WISE_OWL_DOCUMENT_INGESTION.md).

## Source references

- RFC Editor standards, POSIX/Open Group specifications, Rust official documentation, Linux kernel/man-pages documentation and Intel/AMD manuals are cited in the relevant topic documents.
- SunlightOS and Wise Owl claims cite repository architecture, design and audit documents in each document’s source section.
- The user task `OWL-KNOWLEDGE-01A` defines the required document structure and scope boundaries.

## Limitations and uncertainty

This corpus does not implement tokenization, embeddings, indexing, a database, model inference, fine-tuning or runtime ingestion. SunlightOS production status, installed-image behavior, persistent storage recovery, broad Helios compatibility and some Wise Owl workflows remain version or qualification dependent.

## Knowledge taxonomy

| Domain | Code | Documents |
|---|---:|---:|
| General Computing | GEN | 3 |
| Operating Systems Fundamentals | OS | 3 |
| Processes, Threads, Scheduling and Synchronization | PROC | 3 |
| Memory Management and Virtual Memory | MEM | 3 |
| Filesystems and Storage | FS | 3 |
| Networking Fundamentals | NET | 3 |
| TCP, UDP, DNS, HTTP and Unix Domain Sockets | PROT | 4 |
| Programming Fundamentals | PROG | 3 |
| Rust and Systems Programming | RUST | 3 |
| Linux and Unix Concepts | UNIX | 3 |
| English Language and Technical Terminology | ENG | 3 |
| SunlightOS Architecture and User-facing Capabilities | SUN | 6 |
| Wise Owl Architecture and Capabilities | OWL | 6 |

## Created Markdown documents

The corpus contains **49 Markdown documents** across 13 domain directories:

- [`01-general-computing/wok-gen-001-computer-systems-as-layers.md`](../01-general-computing/wok-gen-001-computer-systems-as-layers.md)
- [`01-general-computing/wok-gen-002-data-representation-and-encoding.md`](../01-general-computing/wok-gen-002-data-representation-and-encoding.md)
- [`01-general-computing/wok-gen-003-hardware-and-software-boundaries.md`](../01-general-computing/wok-gen-003-hardware-and-software-boundaries.md)
- [`02-operating-systems/wok-os-001-operating-system-responsibilities.md`](../02-operating-systems/wok-os-001-operating-system-responsibilities.md)
- [`02-operating-systems/wok-os-002-privilege-system-calls-and-protection.md`](../02-operating-systems/wok-os-002-privilege-system-calls-and-protection.md)
- [`02-operating-systems/wok-os-003-boot-services-and-interprocess-communication.md`](../02-operating-systems/wok-os-003-boot-services-and-interprocess-communication.md)
- [`03-processes-threads-scheduling/wok-proc-001-processes-and-threads.md`](../03-processes-threads-scheduling/wok-proc-001-processes-and-threads.md)
- [`03-processes-threads-scheduling/wok-proc-002-scheduling-and-responsiveness.md`](../03-processes-threads-scheduling/wok-proc-002-scheduling-and-responsiveness.md)
- [`03-processes-threads-scheduling/wok-proc-003-synchronization-deadlock-and-signals.md`](../03-processes-threads-scheduling/wok-proc-003-synchronization-deadlock-and-signals.md)
- [`04-memory-management/wok-mem-001-physical-memory-and-allocation.md`](../04-memory-management/wok-mem-001-physical-memory-and-allocation.md)
- [`04-memory-management/wok-mem-002-virtual-memory-paging-and-protection.md`](../04-memory-management/wok-mem-002-virtual-memory-paging-and-protection.md)
- [`04-memory-management/wok-mem-003-caching-reclaim-and-swap.md`](../04-memory-management/wok-mem-003-caching-reclaim-and-swap.md)
- [`05-filesystems-storage/wok-fs-001-filesystems-namespaces-and-paths.md`](../05-filesystems-storage/wok-fs-001-filesystems-namespaces-and-paths.md)
- [`05-filesystems-storage/wok-fs-002-storage-i-o-caches-and-flushes.md`](../05-filesystems-storage/wok-fs-002-storage-i-o-caches-and-flushes.md)
- [`05-filesystems-storage/wok-fs-003-metadata-permissions-and-crash-consistency.md`](../05-filesystems-storage/wok-fs-003-metadata-permissions-and-crash-consistency.md)
- [`06-networking-fundamentals/wok-net-001-network-layers-and-ip-delivery.md`](../06-networking-fundamentals/wok-net-001-network-layers-and-ip-delivery.md)
- [`06-networking-fundamentals/wok-net-002-ethernet-routing-nat-and-dhcp.md`](../06-networking-fundamentals/wok-net-002-ethernet-routing-nat-and-dhcp.md)
- [`06-networking-fundamentals/wok-net-003-sockets-and-i-o-models.md`](../06-networking-fundamentals/wok-net-003-sockets-and-i-o-models.md)
- [`07-network-protocols/wok-prot-001-tcp-and-udp.md`](../07-network-protocols/wok-prot-001-tcp-and-udp.md)
- [`07-network-protocols/wok-prot-002-dns-name-resolution.md`](../07-network-protocols/wok-prot-002-dns-name-resolution.md)
- [`07-network-protocols/wok-prot-003-http-and-tls.md`](../07-network-protocols/wok-prot-003-http-and-tls.md)
- [`07-network-protocols/wok-prot-004-unix-domain-sockets.md`](../07-network-protocols/wok-prot-004-unix-domain-sockets.md)
- [`08-programming-fundamentals/wok-prog-001-programming-models-types-and-state.md`](../08-programming-fundamentals/wok-prog-001-programming-models-types-and-state.md)
- [`08-programming-fundamentals/wok-prog-002-data-structures-and-algorithms.md`](../08-programming-fundamentals/wok-prog-002-data-structures-and-algorithms.md)
- [`08-programming-fundamentals/wok-prog-003-errors-testing-and-debugging.md`](../08-programming-fundamentals/wok-prog-003-errors-testing-and-debugging.md)
- [`09-rust-systems-programming/wok-rust-001-rust-ownership-borrowing-and-lifetimes.md`](../09-rust-systems-programming/wok-rust-001-rust-ownership-borrowing-and-lifetimes.md)
- [`09-rust-systems-programming/wok-rust-002-rust-traits-errors-and-concurrency.md`](../09-rust-systems-programming/wok-rust-002-rust-traits-errors-and-concurrency.md)
- [`09-rust-systems-programming/wok-rust-003-unsafe-rust-no-std-and-systems-boundaries.md`](../09-rust-systems-programming/wok-rust-003-unsafe-rust-no-std-and-systems-boundaries.md)
- [`10-linux-unix/wok-unix-001-unix-process-model-and-sessions.md`](../10-linux-unix/wok-unix-001-unix-process-model-and-sessions.md)
- [`10-linux-unix/wok-unix-002-files-descriptors-and-the-shell.md`](../10-linux-unix/wok-unix-002-files-descriptors-and-the-shell.md)
- [`10-linux-unix/wok-unix-003-linux-abi-and-compatibility-environments.md`](../10-linux-unix/wok-unix-003-linux-abi-and-compatibility-environments.md)
- [`11-english-technical-terminology/wok-eng-001-technical-english-precision-and-scope.md`](../11-english-technical-terminology/wok-eng-001-technical-english-precision-and-scope.md)
- [`11-english-technical-terminology/wok-eng-002-explaining-commands-and-procedures.md`](../11-english-technical-terminology/wok-eng-002-explaining-commands-and-procedures.md)
- [`11-english-technical-terminology/wok-eng-003-uncertainty-versioning-and-source-quality.md`](../11-english-technical-terminology/wok-eng-003-uncertainty-versioning-and-source-quality.md)
- [`12-sunlightos/wok-sun-001-sunlightos-platform-overview.md`](../12-sunlightos/wok-sun-001-sunlightos-platform-overview.md)
- [`12-sunlightos/wok-sun-002-kernel-and-user-space-ownership.md`](../12-sunlightos/wok-sun-002-kernel-and-user-space-ownership.md)
- [`12-sunlightos/wok-sun-003-boot-login-and-sessions.md`](../12-sunlightos/wok-sun-003-boot-login-and-sessions.md)
- [`12-sunlightos/wok-sun-004-sunlightos-filesystems-and-storage.md`](../12-sunlightos/wok-sun-004-sunlightos-filesystems-and-storage.md)
- [`12-sunlightos/wok-sun-005-sunlightos-networking-and-services.md`](../12-sunlightos/wok-sun-005-sunlightos-networking-and-services.md)
- [`12-sunlightos/wok-sun-006-sunlightos-applications-desktop-and-user-controls.md`](../12-sunlightos/wok-sun-006-sunlightos-applications-desktop-and-user-controls.md)
- [`13-wise-owl/wok-owl-001-wise-owl-memory-layers.md`](../13-wise-owl/wok-owl-001-wise-owl-memory-layers.md)
- [`13-wise-owl/wok-owl-002-wise-owl-document-ingestion-and-lexical-retrieval.md`](../13-wise-owl/wok-owl-002-wise-owl-document-ingestion-and-lexical-retrieval.md)
- [`13-wise-owl/wok-owl-003-wise-owl-memorydb-identity-and-provenance.md`](../13-wise-owl/wok-owl-003-wise-owl-memorydb-identity-and-provenance.md)
- [`13-wise-owl/wok-owl-004-wise-owl-runtime-context-and-grounding.md`](../13-wise-owl/wok-owl-004-wise-owl-runtime-context-and-grounding.md)
- [`13-wise-owl/wok-owl-005-wise-owl-policy-confirmation-and-actions.md`](../13-wise-owl/wok-owl-005-wise-owl-policy-confirmation-and-actions.md)
- [`13-wise-owl/wok-owl-006-wise-owl-graphical-console-and-current-limits.md`](../13-wise-owl/wok-owl-006-wise-owl-graphical-console-and-current-limits.md)
- [`README.md`](README.md)
- [`TAXONOMY.md`](../TAXONOMY.md)
- [`TEMPLATE.md`](../TEMPLATE.md)

## Coverage summary

The 46 topic documents provide three focused documents in each general domain, four protocol documents, six SunlightOS documents and six Wise Owl documents. The three control documents are this index, the taxonomy and the template. The split keeps independent topics maintainable and gives retrieval a stable unit smaller than a general architecture chapter.

## Source and citation quality report

- Protocol and platform claims use primary or near-primary references where practical: RFC Editor documents, POSIX/Open Group specifications, Rust’s official documentation, Linux kernel/man-pages documentation, Intel/AMD manuals and IEEE 754.
- SunlightOS and Wise Owl claims cite repository architecture, design and audit documents. The corpus distinguishes source wiring from runtime proof and labels proposals and unverified paths.
- Citations are kept at document scope. Exact section anchors should be added during review only after they are checked against the cited version.
- An external standard citation describes the standard’s semantics; it does not imply that SunlightOS implements the entire standard.

## Known gaps and uncertain topics

- Advanced IPv6, routing protocols, Wi-Fi, VPNs, HTTP/3 deployment, certificate operations and distributed-systems failure models need focused documents if retrieval demand justifies them.
- SunlightOS production status, installed-image behavior, persistent storage recovery, concurrent-user isolation, headless access, broad Helios compatibility and some graphical integrations remain qualification dependent.
- Wise Owl semantic retrieval, embeddings, model providers, learned procedures and autonomous workflows are outside the current documented capability boundary.
- Some repository references describe proposals or roadmap items. Retrieval should preserve the accompanying status and limitation text.

## Approximate corpus size

Measured on 2026-12-26 with `wc -w` and `wc -c`: **14,982 whitespace-delimited words and 123,345 bytes in 49 Markdown files**. This includes 46 topic documents plus `README.md`, `TAXONOMY.md` and `TEMPLATE.md`; the template is not an ingestable knowledge source. The count includes the index, taxonomy and template and should be regenerated after editorial review.

## Qualification recommendations

1. Review each SunlightOS and Wise Owl document against the intended source baseline.
2. Check every external reference and add exact section anchors only when verified.
3. Run a deterministic inventory for unique IDs, required headings, relative links and duplicate definitions.
4. Import a small reviewed subset through the existing ingestion path only after human review; compare source digest, parser/chunker/tokenizer versions and provenance.
5. Measure lexical retrieval for representative questions, including questions whose correct answer is “unknown” or “not verified.”
6. Keep tokenizer, embedding and runtime-ingestion decisions in the qualification phase.
