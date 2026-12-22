# SSH-1F evidence

- `baseline-ring.log` and `baseline-aws-excerpt.log`: unmodified SSH-1E profile
  failures. The full AWS-LC compiler log is retained locally at
  `target/ssh1f/baseline-aws.log`.
- `app-locked.log`: intermediate ring build that reached the linker and exposed
  the missing ELF assembly and stack guard ABI. `app-final.log` and
  `link-elf.log`: final locked release link and static ELF inspection.
- `final-tree.log` and `final-inverse-tree.log`: the selected native dependency
  closure. An empty inverse tree for registry libc means it did not resolve
  for this application target.
- `positive-tcg` and `positive-kvm`: five successful cases from the same
  hashed ISO. The app's stdout appears as hex records in the serial traces
  and decoded in the TCG result. Mio and socket2 log directly to serial.
- `denied-tcg` and `denied-kvm`: two successful negative cases from a second
  hashed ISO with kernel entropy available, ring-3 rand omitted, and no NIC.
- `provenance.log` and the per-image build identities record the hashes.
  Paths under `target/ssh1f` are local artifacts, not files to commit.
- `host-upstream-*.log`: CryptoVec unit tests and doctests, ring's focused
  hosted tests, and the full ring suite's missing test vectors. These runs
  used the respective published crates' own lockfiles. The hosted smoke
  run uses the SSH-1F lockfile.
