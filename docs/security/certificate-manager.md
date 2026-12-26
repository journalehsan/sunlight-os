# Certificate Manager and native TLS

Run `/usr/bin/certificate-manager` through Run. This RAMFS launcher shares
the read-only `/bin/certificatectl` executable used by Files.
Use `certificatectl show --filter ISRG` for all three views in Terminal,
`certificatectl show --file /tmp/bundle.pem` for file inspection, or
`certificatectl list --sort expires --reverse` for sorted subjects.
Both list and show accept the same options. For the original interface use
`/bin/certificatectl gui` through Run or
`certificatectl list` in Terminal. Type to filter the system roots, click
a heading to sort, use arrows or wheel to select, and double-click or
press Enter. Tab cycles General, Details and Certification Path. Escape
returns to the list. Files uses sunlight-libc/src/sun_open.rs for .cer,
.crt, .pem and .der. Open one DER certificate or up to 128 certificate
PEM blocks (256 KiB total). Back shows the bundle. Mixed key files are
rejected. Details identifies repeated DER within a PEM bundle by its
first one-based position. Viewing uses read-only file access and no broker request.
A match is by full DER. No hostname is inferred from the file. Non-anchor
paths are unverified; file order is not chain validation. No personal or
intermediate store is exposed. Loading is synchronous before the window opens.

## Trust and maintenance

Previously successful seeding of GTS R4 and ISRG X1 suppressed the full
fallback. The old TLS_INSTALL operation wrote caller-provided DER to KV.
The daemon now rejects that operation. Legacy tls.ca.* keys are left in
place but **no longer confer trust**. Private deployments relying on these
keys should defer rollout. There is no authenticated migration of local
trust decisions. No new filesystem store or package format is introduced.

Both webpki-roots (policy) and webpki-root-certs (display) are pinned to
1.0.12, published 2026-11-10, Mozilla server roots via rustls, license
CDLA-Permissive-2.0. Include the accompanying LICENSE when distributing
the data. Cargo.lock records registry checksums. Import with
`cargo fetch --locked` and build with the locked workspace. To refresh,
review upstream changes, removals and constraints, change both exact
pins in sunlight-tls and certificatectl, update the displayed version,
resolve Cargo.lock and check both checksums against the registry. Run
the identity and parser tests before shipping. Never regenerate the trust
store from DER: the policy includes an additional name constraint.

sunlight-fetch/src/ipc.rs sends the hostname and network endpoint to
sunlight-tls, which owns TCP via net_server, rustls-rustcrypto and UTC
time. The safe default versions with tls12 enabled permit TLS 1.2 and
1.3. Rustls handles SNI and identity verification. Only HTTP/1.1 is
advertised because fetch has no HTTP/2 framing. No ALPN is also possible.

## Administrative blockers

No approved signed CA repository, freshness ledger, or offline CA package
installer was identified. The existing UAC VFS actions in ipc/src/vfs_consent.rs
do not bind a trust-store operation to a certificate digest. Do not use
RunAs or a general write grant. Installing a CA authorizes it to issue
HTTPS identities. There is no install wizard, update, reinstall, or hot
reload in this build. No consent, replay, expiration, update signature,
interruption, or recovery tests are claimed. A future writer needs broker
support, approved metadata and durable transaction and snapshot ownership.
Use a reviewed OS release to replace distribution roots. For a failed
development deployment only, stop the VM and run `./tools/vm/dev.sh recover`.
That restores a system generation, not a remote CA package. There is no
authenticated stale-root network bootstrap here.

## Verification

```sh
cargo test --locked -p sunlight-tls --target x86_64-unknown-linux-gnu --test policy
cargo test --locked -p certificatectl --target x86_64-unknown-linux-gnu
./tools/vm/dev.sh build
./tools/vm/dev.sh deploy  # stopped installed VM
./tools/vm/dev.sh start --headless --accel tcg
./tools/vm/dev.sh version
./tools/vm/dev.sh verify
./tools/vm/dev.sh ssh
```

In the guest run each separately in a disposable directory; fetch saves
the response locally and multiple hosts may use the same index.html name:

```sh
fetch https://www.bing.com/
fetch https://github.com/
fetch https://api.github.com/
fetch https://example.com/
fetch https://www.mozilla.org/
```

Check guest UTC and configured proxy, separate resolver and TCP errors
from certificate rejection, and correlate each request with
`[SUNLIGHT-TLS] negotiated` in vm/dev/serial.log. Record HTTP status
separately; a 403 is not a certificate failure. Negotiation does not
independently prove SNI on the wire. Offline tests exercise the same
provider with fixed times and a synthetic public test chain, not IPC.

## Installed guest observation, 2026-12-26

Generation 39, Alpha SSH 0.3.11523-alpha.3, build ID
219840d0878def6d5344df403b71db8d99e74587bca260d961294d4f1188d240.
Expected, installed and running identities agreed before the focused
rebuild. The service reported 112 roots. Guest fetch resolved every
name and the native daemon logged TLS 1.3 and HTTP/1.1 ALPN for each
request between guest local 04:23:10 and 04:23:44.

| Host | HTTP | Body observation |
| --- | --- | --- |
| www.bing.com | 200 | Progress observed, save unconfirmed |
| github.com | 200 | fetch panicked after about 407 KiB |
| api.github.com | 200 | 2396 bytes received, save unconfirmed |
| example.com | 200 | Saved 577 bytes |
| www.mozilla.org | 200 | 48532 bytes received, save unconfirmed |

The GitHub panic is unresolved. These are handshake and header results,
not download acceptance. Proxy routing, independent UTC accuracy, wire SNI
and TLS 1.2 were not independently verified. The subsequent native builds
with duplicate reporting and contextual expiration handling were not deployed.
The old tools/network_tls_gate.py fixture assumes an unrestricted CA install
and is incompatible with read-only policy. Do not restore that operation
to make the fixture pass.
