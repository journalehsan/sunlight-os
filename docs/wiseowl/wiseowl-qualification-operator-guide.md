# Wise Owl qualification operator guide

Run from the repository root as the operator who owns the private fixture directory. The scripts use the existing host launcher and make private state, cache, config and Unix sockets for each trial. Keep the corpus and database copies under an ignored target path.

## Build and launch

```sh
export CARGO_TARGET_DIR="$PWD/target/owl-qualification-build"
cargo build --release --offline --locked --target x86_64-unknown-linux-gnu \
  -p wiseowl-memory -p wiseowl-memorydb -p wiseowl-index -p wiseowl-brain -p wiseowl-console

bin="$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release"
evidence=$(mktemp -d "$PWD/target/owl-qualification.XXXXXXXX")

python3 tools/wiseowl-qualification-01/qualify.py --bin "$bin" --out "$evidence/arch-live-final"
python3 tools/wiseowl-context-02/bench.py --bin "$bin" --out "$evidence/arch-scale" \
  --max-corpus-documents 100 --interval-ms 10
```

The runner uses `context-bench`, which clears inference settings and selects local independent synthesis and the scoped fixture profile. Avoid `wiseowl-host.sh run` for qualification, since it uses the usual development profile. Env and executable identities are recorded in the results. For an Arch workstation use `systemd-run --user` with `Delegate=yes`, `DelegateSubgroup=observer`, `MemoryAccounting=yes` and `RestrictAddressFamilies=AF_UNIX` around the headless driver to collect service-only cgroup measurements. The `/proc` fallback still records process PSS, private residency and CPU ticks.

## Isolated Arch userspace

The container is a reproducible compatibility environment. It uses the official Arch base and host-built release binaries. It shares the host Linux kernel and does not recreate a standalone Arch boot.

```sh
docker build --target headless --iidfile "$evidence/arch-image-id" \
  -f tools/wiseowl-qualification-01/Arch.Dockerfile tools/wiseowl-qualification-01
docker build --target graphical --iidfile "$evidence/arch-gui-image-id" \
  -f tools/wiseowl-qualification-01/Arch.Dockerfile tools/wiseowl-qualification-01

arch_image=$(cat "$evidence/arch-image-id")
runner=tools/wiseowl-qualification-01/arch-run.sh
"$runner" "$arch_image" "$bin" "$evidence" python tools/wiseowl-qualification-01/qualify.py \
  --bin /build --out /evidence/arch-live-final
```

Package versions and build images are recorded in the raw evidence. The rolling repository can change future image builds. Runtime uses `--network none`, an unprivileged user, a read-only source and artifact mount, and one private writable evidence mount. No model or corpus download is required. The graphical variant exposes the single parent Wayland socket and a render node when available.

```sh
gui_image=$(cat "$evidence/arch-gui-image-id")
OWL_QUAL_WAYLAND=1 "$runner" "$gui_image" "$bin" "$evidence" \
  tools/wiseowl-qualification-01/gui-run.sh /build /evidence/arch-gui /parent-wayland

OWL_QUAL_WAYLAND=1 "$runner" "$gui_image" "$bin" "$evidence" \
  tools/wiseowl-qualification-01/gui-run.sh /build /evidence/arch-controls-final /parent-wayland controls
```

The private compositor is visually separate. The driver validates its socket, matches the Console PID, captures its own workspace and requests orderly exit. Run each graphical trial separately so the outer compositor does not divide the available space between trials.

## Test and monitor

- Run the existing release hosted tests for the Wise Owl crates with `cargo test --release --locked --offline --target x86_64-unknown-linux-gnu`. Use the live `thinking-check`, `thinking-evidence-check`, and `refinement-check` launcher modes in isolated runs. Set `WISEOWL_INDEPENDENT_SYNTHESIS=1 WISEOWL_LOCAL_ONLY=1` for `refinement-check`. The unconfigured, extractive-only profile is a separate route.
- The Arch knowledge probe takes a prebuilt `wiseowl-index --test knowledge_evaluation` test executable at `test-bins/knowledge_evaluation` under the evidence directory. Then run `arch-knowledge.sh "$arch_image" "$bin" "$evidence" arch-knowledge-reviewed` using the launcher under `tools/wiseowl-qualification-01/`. It exercises revision and outage checks and launches a distinct synthetic UID for the socket test.
- Run `premise-order.py --bin /build --out /evidence/arch-premise-order` through the same Arch wrapper for 24 explicit-premise orderings and their essential-premise removal controls.
- Read `*.events` for the process census, `*.log` for readiness and real Guidance and Thinking traces, and `qualification.json` or `results.json` for latency, correctness and process accounting. The analysis script reads the evidence files listed in its input manifest and writes raw archives and summarized results. Pass `--plots` with matplotlib available to regenerate the charts.

```sh
"$runner" "$arch_image" "$bin" "$evidence" python tools/wiseowl-qualification-01/qualify.py \
  --bin /build --out /evidence/arch-endurance-a --stage A

"$runner" "$arch_image" "$bin" "$evidence" python tools/wiseowl-qualification-01/qualify.py \
  --bin /build --out /evidence/arch-endurance-b --stage B \
  --previous /evidence/arch-endurance-a/endurance.json
```

Monitor each stage's `endurance.json`. To queue Stage B while the isolated A process is still running, use `endurance-follow.sh` with the image, release directory and evidence directory. It starts B only after it reads a passing A result. Checkpoints record monotonic time every minute and are replaced atomically. Stage B requires a passing, identity-matched Stage A. Stage C requires passing Stage B and an operator-approved 24-hour window. To restart after interruption, retain the previous results and launch the same stage in a fresh directory. Time from multiple attempts stays separate. Stop the owned controller or container for an orderly shutdown. Never stop a production profile or native incident guest to run these tests.

If the workspace filesystem cannot sustain diagnostics, run a new stage in an owned tmpfs directory. Copy only the previous completed stage checkpoint for eligibility. Report the changed storage substrate separately. The optional endurance archive watcher mirrors tmpfs checkpoints to a private gzip archive and exits when the named local user unit stops.
