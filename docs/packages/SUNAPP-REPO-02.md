# SUNAPP-REPO-02 — Sunlight Online and native sunpkg

The official registry is reachable at [https://46.249.111.137](https://46.249.111.137/). Registry deployment and hosted qualification passed. Native execution is tracked separately in [the qualification results](SUNAPP-REPO-02-results.json).

The [SunApp-First Distribution Policy](SUNAPP-FIRST-DISTRIBUTION.md) makes this
repository the publication path for every newly ported third-party
application. A release submission must carry its reproducible build recipe,
exact upstream version and source identity, license and redistribution
information, compatibility metadata, application-specific assets in the
bundle, and functional qualification tied to the immutable artifact digest.
Follow **Port → Build → Package → Qualify → Publish → Install** through the
existing SunApp packaging, installation, and repository paths. The native
qualification gaps below remain release gates; hosted registry success does
not establish successful native installation or launch.

## Deployment

Caddy retains the public ports and serves a publicly trusted Let's Encrypt IP certificate. It forwards the IP virtual host to Nginx on the private Docker bridge address `172.18.0.1:18080`. Nginx serves the same website build, proxies API and health requests to Actix on `127.0.0.1:8080`, and serves approved artifact bytes through its internal `X-Accel-Redirect` location. Both Dadgan hostnames continued returning HTTPS 200, and the Dadgan containers retained their original start times.

PostgreSQL 18 uses a Unix socket. SQLx migrations use a dedicated database owner, and the unprivileged `sunlight-online.service` uses a separate peer-authenticated role with the existing runtime grants. Its database configuration, publishing token and index key are systemd credentials. The administrator API listens on `127.0.0.1:8081` and requires its bearer token. Manage it on the VM or through an authenticated SSH tunnel.

| Public endpoint | Observed result |
|---|---|
| [Website](http://46.249.111.137/) and [repository page](https://46.249.111.137/services/package-repository) | 200 HTML with the original build digest |
| [Liveness](https://46.249.111.137/health/live) and [readiness](https://46.249.111.137/health/ready) | 200 JSON |
| [Signed index](https://46.249.111.137/api/v1/repository/index) and [Git search](https://46.249.111.137/api/v1/search?q=git&architecture=x86_64&channel=stable) | 200 JSON |
| [Packages](https://46.249.111.137/api/v1/packages), [Git metadata](https://46.249.111.137/api/v1/packages/org.sunlight.helios.git) and [versions](https://46.249.111.137/api/v1/packages/org.sunlight.helios.git/versions) | 200 JSON |
| [Git 2.56.1+sunlight.1](https://46.249.111.137/api/v1/packages/org.sunlight.helios.git/versions/2.56.1%2Bsunlight.1) | 200 JSON |
| [Git artifact](https://46.249.111.137/api/v1/artifacts/fad4af37-913e-4f0c-953f-6331f72f7c5b/bc14c89df58bb5d938c34dd735a6f8249995dde8ff2ee68a0bb179fea263f18e) | 200 full GET and HEAD, 206 single range |
| Unknown API and public admin paths | 404 JSON |

Trusted HTTPS was verified against the IP SAN. HTTP also serves the website and JSON API. Native repository commands require TLS with certificate verification and reject redirects.

## Native configuration and commands

Provision `<home>/.sunpkg` with mode `0700` and `repository.json` with mode `0600`, owned by the authenticated user. Obtain the public signing key independently from a trusted release operator or the authenticated VM. The example uses the current live key and origin, both defined in configuration.

```json
{
  "origin": "https://46.249.111.137",
  "public_key": "77f933bed16d3843ae2a3786ea1247244c5f5a69a965d9b1df06a4c9153de67a",
  "channel": "stable"
}
```

The key ID is `17d7a363bd0b95a238f4e3457531077df76ee68ecb7abb84a2ef4b7b46114c6b`.

```sh
sunpkg sync
sunpkg search git
sunpkg info git
sunpkg install git --user
sunpkg list --user
```

Local directory-based installation and inspection still use the existing installer and manifest reader. The catalog supplies discovery metadata. For installation, `sunpkg` uses the independently pinned Ed25519 key, RFC 8785 bytes for the v1 signed schema, UTC from the synchronized system time service, and the last accepted sequence. It synchronizes the staged index before atomically replacing the cache and requires a directory sync before reporting success. An expired cache still supplies the sequence floor for the next sync. Same-sequence content conflicts and backward sequences are rejected.

Downloads stream into private staging with a 128 MiB limit. Only the signed origin-relative artifact path is accepted. The client checks the signed length and digest before validating or extracting ustar members. It then checks the manifest, Helios x86_64 ABI and executable mode, and invokes the existing user installer. System scope remains gated by the UAC-bound SM contract. The authenticated home must support durable index publication and executable file modes. The current private FAT backend presents its regular files as `0600`, so that backend cannot preserve the required executable mode.

## Reference release

`org.sunlight.helios.git` version `2.56.1+sunlight.1` is published on stable. The artifact has 15,411,200 bytes and SHA-256 `bc14c89df58bb5d938c34dd735a6f8249995dde8ff2ee68a0bb179fea263f18e`. It includes the corresponding Git, zlib and musl sources, licensing notices and build instructions. [Git upstream release](https://kernel.googlesource.com/pub/scm/git/git.git/+/refs/tags/v2.56.1)

The reference executable reports `git version 2.56.1.sunlight-repo1` and has SHA-256 `10db69c444f16065d50b3ac9eab071a7aea8f4ddb6f6ffd6aae8ed3aa1c3bc28`. The independent native execution check must use the installed user bundle path `<home>/Applications/Git-Repository.sunapp/Program/git` and verify that digest and version.

## Qualification

```sh
cargo test -p sunlight-utils --lib --target x86_64-unknown-linux-gnu --locked sunpkg
```

The hosted suite passed 13 tests, including a test of the live index and artifact retrieved over verified HTTPS. The live test exercised client verification, release selection, archive planning, and manifest and ELF checks. The registry lifecycle and storage protections also passed against isolated PostgreSQL test databases on the VM. The published release remained readable after a registry service restart.

**Native PARTIAL.** The updated native utility compiled with the serial Ed25519 backend. The standard DevVM build and deployment recovered after rebuilding 14 missing embedded binaries using the existing package recipes. Generation 60 booted with matching kernel and resource hashes. The standard verification authenticated the pinned public key as UID and GID 1000 and reached the native shell.

Subsequent SSH sessions were denied because the guest authorization store became unavailable. The requested ACPI shutdown reached storage settlement and was refused with EIO on lease 1, so the clean-boot retry could not run. DevVM remains running on generation 60. Native repository commands, interrupted-download cleanup, and a fresh user installation and launch remain unqualified. The private FAT executable-mode restriction is an independent blocker for installation on this home mount. [Private home permission semantics](../apps/helios-git-authorized-user-storage.md#permission-semantics)
