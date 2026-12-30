# SUNPRINT-00 evidence and replay

Use an isolated checkout of each revision in the results ledger under
`target/sunprint00/{yindle,ipp.rs,app,cups,pdf-writer,advisory-db}`. Verify
`git rev-parse HEAD` before building. Run from repository root with its
nightly toolchain. Populate Cargo caches with `cargo fetch --locked` in
each workspace first. No installer, server, system printer command or guest
is needed. No server was started. The HTTP tests use in-process exchanges.

```bash
R=$PWD
E=$R/docs/architecture/sunprint-00-evidence
cd target/sunprint00
mkdir -p fixture/src net/src app-meta
cp "$E/Cargo.toml.in" fixture/Cargo.toml
cp "$E/main.rs" fixture/src/
# Scope standalone packages outside the ancestor Cargo workspace in scratch only
cp app/Cargo.toml app-meta/
ln -s ../app/src app-meta/src
printf '\n[workspace]\n' >>app-meta/Cargo.toml
cp "$E/app.lock" app-meta/Cargo.lock
printf '\n[workspace]\n' >>pdf-writer/Cargo.toml
for w in yindle ipp.rs app-meta pdf-writer; do
  (cd "$w" && cargo metadata --format-version 1 --locked >../"$w".json)
  cargo audit --db "$PWD/advisory-db" --no-fetch -f "$w/Cargo.lock" --json
done
for p in ipp-codec mime-db cups-config httpd; do
  (cd yindle && cargo test --offline --locked --target x86_64-unknown-linux-gnu -p "$p")
done
cargo run --offline --manifest-path fixture/Cargo.toml --target x86_64-unknown-linux-gnu
printf '[workspace]\n[package]\nname="netprobe"\nversion="0.0.0"\nedition="2021"\n[dependencies]\nhttpd={path="../yindle/crates/httpd"}\n' >net/Cargo.toml
sed -n '/^\[patch/,$p' "$R/tools/tokio-tcp/Cargo.toml" | sed "s|../vendor|$R/tools/vendor|" >>net/Cargo.toml
echo 'pub use httpd::*;' >net/src/lib.rs
cp "$E/net.lock" net/Cargo.lock
build_sunprint_probe() {
  local project=$1
  shift
  bash "$R/tools/build_native_std.sh" build --manifest-path "$PWD/$project/Cargo.toml" \
    --release --offline --target-dir "$PWD/yindle/target" "$@"
}
build_sunprint_probe yindle -p ipp-codec
build_sunprint_probe yindle -p mime-db
build_sunprint_probe fixture
build_sunprint_probe ipp.rs --locked --lib -p ipp --no-default-features
build_sunprint_probe pdf-writer --locked --lib
# Expected failures, run separately
build_sunprint_probe yindle -p cups-config
build_sunprint_probe yindle -p httpd
build_sunprint_probe net
```

The net control is a separate resolution, including newer macros, not a
single-variable patch. The app resolution uses a manifest copy and source
symlink because no lock was tracked. PDF uses its committed lock. Original
host runs used -j4, native Yindle builds used the default workspace output
directory. Transient ENOSPC interrupted the first MIME test, codec build
and metadata/audit attempts. Reruns after space became available produced
the recorded outcomes, using a separate shallow RustSec checkout. No
project cache cleanup. Host outputs replace the checkout prefix with ROOT.
Native output is selected compiler diagnostics and finish lines. The host
custom-target cfg warning is expected. Hashes identify the local artifact,
not reproducible build guarantees. No ELF is distributed.

graph.tsv is a directed adjacency list from each Cargo member to declared
dependencies, with dev/build edges separated. dependencies.tsv projects
registry packages from Cargo metadata (default workspace resolution, all
targets, includes development and inactive target rows). links and custom
build targets flag further review, not installed native libraries. Audit
JSON scans the wider lockfiles including unused entries. Host package
metadata is read-only comparison data. Names are package-level license
declarations, not findings about individual dynamic libraries.
