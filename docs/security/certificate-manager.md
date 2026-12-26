# SunlightOS TLS and Certificate Manager

## Installed frontends

SunlightOS ships two native ELF frontends with separate launch identities:

| Frontend | Installed paths | Launch surface | App ID / target |
| --- | --- | --- | --- |
| Certificate Manager | `/bin/certificate-manager`, `/usr/bin/certificate-manager` | Start Menu, Run, certificate file association | `CertificateManager` / `/bin/certificate-manager` |
| `certificatectrl` | `/bin/certificatectrl`, `/usr/bin/certificatectrl` | Terminal | executable `certificatectrl` |

`/bin/certificatectl` remains as a compatibility CLI alias. It no longer owns the graphical launch path.

The Start Menu catalog entry uses the existing Certificate Manager app ID and Sunlight certificate icon. The kernel embeds `certificate-manager` separately from the CLI ELF. The file resolver maps `application/pkix-cert` (`.cer`, `.crt`, `.der` and `.pem`) to `/bin/certificate-manager` and passes the selected path as a read-only argument.

### Reproduced launch defect and fix

Before this change, Start Menu, Run and file associations all resolved to `/bin/certificatectl`. That single binary mixed GUI startup and CLI parsing, and the same embedded ELF was also used for shell commands. The registration looked present, but it did not provide an independently launchable GUI target. After the split, the GUI also had to ignore the launcher's internal `--sunlight-launch=...` trace argument; treating that metadata as the document path produced the observed `Cannot open certificate file` window on a no-file launch. The fix adds a dedicated `certificate-manager` binary, embeds it, adds a separate RAMFS launcher, filters only launcher metadata, and changes the Start Menu and resolver targets. The CLI remains terminal-only.

## CLI

Run from any working directory:

```text
certificatectrl --help
certificatectrl list
certificatectrl list --sort expires --reverse
certificatectrl show --filter ISRG
certificatectrl show --file /tmp/bundle.pem
```

Listing, inspection and file viewing are read-only and do not request UAC. PEM and DER are detected from content; up to 128 PEM certificates and 256 KiB per file are accepted. Private-key blocks, malformed input and unsupported content are rejected. Inspection reports subject, issuer, serial, validity, SANs, key usage, SHA-256 fingerprint and whether the exact DER is a distribution anchor. Parsing a certificate never establishes trust.

## GUI

Launch Certificate Manager from the Start Menu or run `/bin/certificate-manager`. With no argument it opens the system distribution store view. Opening a certificate file selects a read-only viewer. The GUI uses the same parser and Mozilla distribution anchors as the CLI; a file is never installed merely by opening it.

## TLS policy and CA provenance

`sunlight-tls` owns TCP and rustls handshakes. It receives SNI from `sunlight-fetch`, performs hostname and chain validation, checks validity against the Sunlight UTC provider, and enables TLS 1.2 and 1.3 under the existing rustls policy. HTTP status is reported separately from handshake failure. ALPN remains HTTP/1.1 because the fetch client does not implement HTTP/2 framing.

The distribution bundle is the exact `webpki-root-certs = 1.0.12` data set, paired with `webpki-roots = 1.0.12` for verification. Cargo.lock records the registry checksums. The upstream package identifies Mozilla server roots and the CDLA-Permissive-2.0 license. Refreshing the bundle requires reviewing upstream additions/removals and constraints, changing both exact pins, regenerating Cargo.lock with `cargo fetch --locked`, and rerunning the identity and parser tests. The policy bundle is not regenerated from DER so name constraints are preserved.

## Protected operations

The current image has no approved certificate authorization broker, signed CA repository, freshness ledger, transactional distribution update service, or TLS trust-snapshot reload API. Consequently `certificatectrl install`, `certificatectrl add`, `certificatectrl remove` and `certificatectrl update` fail closed with a non-zero status. No GUI install wizard or fake UAC flow is shipped. This preserves the existing capability model and prevents a terminal confirmation from being mistaken for authorization.

When those platform components exist, the operation must bind a single-use capability to the caller/session, destination store, exact DER fingerprint or verified package digest, and revalidate the immutable staged bytes in the privileged service before committing. Distribution, local-machine and current-user stores must remain separate, with transactional replacement and rollback on reload failure.

## Verification

Offline policy and parser tests:

```sh
cargo test --locked -p sunlight-tls --target x86_64-unknown-linux-gnu --test policy
cargo test --locked -p certificatectl --target x86_64-unknown-linux-gnu
cargo test --locked -p sunlight-libc --target x86_64-unknown-linux-gnu sun_open
```

Native build/package steps:

```sh
./tools/build.sh
./tools/vm/dev.sh deploy
./tools/vm/dev.sh start --headless
./tools/vm/dev.sh version
./tools/vm/dev.sh verify
```

The installed guest must be checked as an ordinary user. Required checks are the Start Menu GUI launch, certificate file association, `certificatectrl` help/list/show from an unrelated directory, and comparison of both frontends' read-only output. A host build or source-tree executable does not qualify an installed image.

The existing native interoperability observation recorded successful TLS 1.3 and HTTP/1.1 handshakes for `www.bing.com`, `github.com`, `api.github.com`, `example.com` and `www.mozilla.org`; it also recorded an unresolved GitHub download panic. Those results are handshake/header evidence, not proof of complete body download, wire-level SNI capture, TLS 1.2 coverage, or the new split frontend until the rebuilt image is deployed and rerun.
