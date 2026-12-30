# PRISM-02-M2 file and object commands

[Prism Shell](../../services/sunlight-terminal/src/prism.rs) still runs in
Terminal's conhost. It binds a single command, collects typed results, then
renders them at the console's current column count. The
[command catalog](../../services/sunlight-terminal/src/prism/commands.rs)
defines the parameter sets. The [alias file](../../services/sunlight-terminal/src/prism/aliases.toml)
supplies dispatch and Get-Command. Try these lines individually in a writable session.

```powershell
New-Item notes -ItemType Directory
cd notes
Set-Content hello.txt 'سلام' -NoNewline
Add-Content hello.txt ' world'
ls -File -Filter '*.txt'
(Get-Item hello.txt).Length
Get-Content hello.txt
Copy-Item hello.txt second.txt
Move-Item second.txt saved.txt
Remove-Item saved.txt -Confirm
```

Property names ignore ASCII case. Missing properties yield Null and an
ErrorRecord. A cmdlet error prints one line, sets `$?` to False and leaves
the command exit status at zero. `$LASTEXITCODE` tracks foreground children.
An explicit `exit N` returns N. File times use UTC. The current profile has
no local-time selection. The golden table intentionally ends in a blank line.

## Authority and limits

The M1 conhost receives console pipes and a palette. It has no Windows
bundle identity or broker-issued filesystem grant. The Windows audit
describes a future broker. The Documents opt-in in sun_exec is for
Chronos. **A Windows bundle broker handoff remains open.**

The [Terminal namespace](../../services/sunlight-terminal/src/storage/scoped.rs)
takes a trusted directory and DriveAccess. A read-only root can further
restrict that grant. Mutations use the same ensure_writable check as
Chronos mounts, including both endpoints of rename and copy destinations.
The native adapter reuses Terminal's UID-bound directory resolver and
Sunlight VFS operations. Native storage assumes a VFS without symlink objects.
Hosted storage pins parent descriptors and rejects symlinks and multiply
linked files. Cmdlets see only virtual paths. These checks cover cmdlets.
M1 external children still run with the process's own authority.

The standalone Terminal profile requests read/write access beneath
`~/Documents/Prism` on SunlightOS and `~/.local/share/sunlight/prism`
on Linux. Both `/` and `~` mean that root. Writable sessions provision a
private `/tmp` for M1 navigation. Hosted tests inject isolated directories
and exercise both grants. The Linux adapter requires procfs. Its no-force
rename checks for conflicts before rename and can race another writer.
Native no-force moves use rename_no_replace.

Only final-segment byte patterns with * and ? expand. Use -LiteralPath
for literal wildcard characters. Recursive walks plan up to 4096 nodes
and 1 MiB of path bytes. Get-Content accepts UTF-8 with a 1 MiB command
budget and up to 8192 lines. Copy reads up to 1 MiB per file. Recursive
changes can leave completed items in place on a later error.

## Deferred work

| Commands or feature | Reason |
| --- | --- |
| Pipeline operators, Where-Object, ForEach-Object, Sort-Object, Select-Object, Group-Object | M3 owns stream composition, projection and ordering. |
| Measure-Object, Compare-Object | Aggregation and comparison need stream semantics. |
| Format-Table, Format-List, Out-File | Explicit views and output sinks need formatting and encoding contracts. |
| Import-Csv, Export-Csv, ConvertTo-Json, ConvertFrom-Json | Structured codecs need schema and resource limits. |
| Get-Process, Start-Process, jobs | Process enumeration, new launch authority and job ownership belong to later milestones. |
| Invoke-Expression, breakpoints | Evaluation and debugging require a script execution model. |
| Invoke-Command, New-PSSession, remoting | Remote identity, transport and authorization are pending. |
| Invoke-WebRequest, other network operations, WMI | No network or management capability is part of M2. |
| Snap-ins, modules | Discovery, trust and loading policy are pending. |
| -ErrorAction including Stop | Terminating errors require control flow and unwinding rules. |

## Reproduction

Run the M1 hosted suite and build the native Terminal ELF from the repository root.

```sh
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features sunlight-ui-terminal/hosted -p sunlight-terminal -p sunlight-tty -p sunlight-ui-chronos -p chronos-core -- --nocapture
RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone" cargo build --release -p sunlight-terminal --features default-fira,default-symbols
cd tools/prism-test
cargo test --locked --target x86_64-unknown-linux-gnu -- --nocapture
cmp golden/dump.json target/dump.json
cmp golden/dump.json target/after.json
cmp target/dump.json target/after.json
cargo run --locked --release --target x86_64-unknown-linux-gnu --bin console_pressure
cargo deny --target x86_64-unknown-linux-gnu check
```

The [results](../qualification/PRISM-02-M2-results.json) separate the
MIT-only console package check from the Terminal workspace build. M2 adds
no crates or dependencies. Native deployment remains unverified because
DevVM generation 63 refused filesystem synchronization during shutdown
in [M1](PRISM-02-M1-results.md). No deployment was attempted for M2.
