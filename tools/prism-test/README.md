# PRISM-TEST-01

Run from the repository root on Linux with procfs, GNU cmp and cargo-deny.

```sh
cd tools/prism-test
cargo test --locked --target x86_64-unknown-linux-gnu --test console_conformance --test console_pressure -- --nocapture
cmp golden/dump.json target/dump.json
cmp golden/dump.json target/after.json
cargo deny --target x86_64-unknown-linux-gnu check
```

For a standalone run use `cargo run --locked --target x86_64-unknown-linux-gnu --bin console_pressure`
or substitute `console_conformance`. The integration tests launch these same binaries.
The isolated package builds the service host, pipe adapter and grid from their
production sources without the desktop or shell. Only the existing host encodes
internal stream updates. Clients use Console calls with VT processing disabled.

The conformance child exits 42. Its parent checks the received grid, EOF and both
dumps. Positions in the golden use [row, column]. Calls take (x, y). The supplied
rectangle text starts at its left edge, so those two rows omit the blank at
column zero. Attribute coordinates remain absolute. The cursor on a full line
stays at the last column until the next printable character.

Pressure samples RSS from /proc/self/smaps_rollup after each line and bounds
growth over the pre-host baseline. The grid reports reserved history bytes.
Resize checks count fresh allocations during the call. Reallocating existing
vectors can move storage. The test compares the oldest retained row and every
redrawn cell. See the [recorded gates](../../docs/architecture/PRISM-TEST-01-results.json).
