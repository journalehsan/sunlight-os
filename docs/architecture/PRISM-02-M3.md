# PRISM-02-M3 object pipelines

Prism runs these commands inside the existing Terminal console session.

```powershell
Get-ChildItem | Where-Object Length -gt 1000 |
  Sort-Object Length -Descending | Select-Object -First 5
Get-ChildItem -File | Select-Object -Property Name,Length
Get-ChildItem -Recurse -File | ForEach-Object -Process Length | Measure-Object
Get-Item absent -ErrorAction SilentlyContinue; $?; $Error.Count
$Error | ForEach-Object -Process TargetObject
```

A semicolon or newline outside quotes ends a statement. A trailing pipe
continues on the next input line. Each statement uses SunShell's command
and pipeline parser. Redirection, substitutions and compound commands are
rejected. The host limits a chain to 64 stages. Prism binds downstream
parameters before starting the source, including a source that writes files.
A foreground child remains a standalone M1 operation.

## Values and binding

The [host](../../services/sunlight-terminal/src/prism/pipeline.rs) pulls
M2 PipelineObjects. It invokes processors even for empty input. Only the
last stage reaches the console. Text uses the existing console path.
The M2 table formatter sizes ordinary tables from the final rows. For a
stream ending in Where or ForEach it writes rows immediately, reserving
columns for file lengths and dates and restarting headers on type changes.
Select projections expose their fields in requested order. Measure exposes
all five statistics. No stage consumes formatted lines.

Names ignore ASCII case. Named arguments accept `-Name value` or
`-Name:value`. Switches stand alone. A dash followed by a known parameter
name starts a parameter. Unknown alphabetic names are binding errors.
Negative numbers are values, so `-Value -1` binds and `-Tail -5` fails
count validation. Sort and Select split `-Property Name,Length` on commas.
The [M2 parameter table](../../services/sunlight-terminal/src/prism/commands.rs)
still binds paths, destinations, child paths and values.

| Command | Execution and result |
| --- | --- |
| Get-ChildItem | Streams breadth first with pending directories and a single directory listing. The namespace lists and sorts names per directory. Wildcard roots are expanded up front. The walk keeps the 4096-node and 1 MiB path limits. Copy and removal retain their separate M2 plans. |
| Other M2 sources | Retain bounded command results. Wildcard file operations can continue at the next path after an operational error. |
| Where-Object | Streams in original order. Use `-Property Name -Operator eq -Value file`, `Name eq file` or `Name -eq file`. Missing fields fail the predicate quietly. Literals convert to the field type. Conversion failures are per-row errors. |
| ForEach-Object | Streams. The required `-Process Identity` passes objects through. `-Process Name` reads a field. Missing and null results emit nothing. Arrays emit their members, nested objects retain their types, and scalar results expose Value. Strings become StringValue. |
| Sort-Object | Buffers all input. Requires one or more property keys, positional or named. Missing keys report an error and skip that row. Stable lexicographic sort, optionally descending. Unique keeps the first row per equal key tuple. |
| Select-Object | Streams Skip then First and stops pulling when satisfied. Last retains the requested suffix of that window. Unique remembers previously emitted projections. Property is optional, positional or named. Result types gain a Selected. prefix. |
| Measure-Object | Buffers all input. A named Property counts only numeric values and skips absent or nonnumeric values. Without Property, Count includes all rows and numeric Value fields supply statistics. GenericMeasureInfo contains Count, Average, Sum, Minimum and Maximum. Empty input yields zeros. Statistics use double precision. |

Where supports eq, ne, gt, ge, lt, le, like, notlike, match, notmatch,
contains and notcontains. String comparisons are case insensitive. Like
matches the whole value with * and ? wildcards. Match uses the Rust regex
engine with a 1 MiB compiled size limit. Contains tests membership, treating
a scalar as a singleton. Sort orders numbers before strings, then booleans,
dates, null, objects by type and arrays by length. Equal keys retain input
order. CaseSensitive disables lowercase folding for sort keys.

## Errors and status

Every catalog cmdlet binds ErrorAction. A parse or binding failure stops
the statement and prints the command and message. Operational failures
set `$?` to False across the entire statement. A new statement updates its
own status. Only foreground children update `$LASTEXITCODE`.

| ErrorAction | Console error | Record | Continue |
| --- | --- | --- | --- |
| Continue (default) | yes | yes | yes |
| SilentlyContinue | no | yes | yes |
| Stop | yes | yes | no |
| Ignore | no | no | yes |

The host writes diagnostics through ConsoleApi's error channel. M1 conhost
displays both channels on the same console. Errors never become success
rows. Each session starts with an empty `$Error` array. Its latest 32
ErrorRecord objects run oldest to newest. Use `$Error.Count` or pipe the
array to inspect Exception, CategoryInfo, FullyQualifiedErrorId and
TargetObject. Stop cancels pulls and suppresses downstream aggregates.

## Boundaries

FilterScript, script blocks, functions and Invoke-Expression need a scripting
language. Positional ForEach members, MemberName and method calls need a
member invocation contract. ErrorVariable requires writable variables and
WarningAction requires a warning stream. ExpandProperty, Tee-Object,
Out-File and redirection await M4 projection and file sink rules. Explicit
Format-Table and Format-List need a view contract. Structured converters,
process control, jobs, remoting and modules remain outside this pipeline.

For hosted reproduction use the [M2 commands](PRISM-02-M2.md#reproduction).
The [M3 results](../qualification/PRISM-02-M3-results.json) distinguish the
console package license gate from a separate check of the new regex edge.
For the latter, copy the workspace Cargo.lock and tools/prism-test/deny.toml
to an isolated MIT Cargo package with an empty library, a standalone
workspace and only Terminal's regex dependency declaration. Resolve from the
lock with cargo tree --offline --target x86_64-unknown-none, then run
cargo deny --target x86_64-unknown-none check.
