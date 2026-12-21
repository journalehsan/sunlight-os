# SunlightOS CLI stream compatibility

Source baseline for SUNLIGHT-UTILS-POSIX-01. Scope: installed native text
filters, comparisons, byte tools and related producers in sunlight-utils.
See [qualification](sunlight-utils-posix-01.md) for the tested subset.
The inventory follows the standalone entry points in
[sunlight-utils/src/bin](../../sunlight-utils/src/bin), their same-name
modules in [src](../../sunlight-utils/src), and the multicall dispatch
in [main.rs](../../sunlight-utils/src/main.rs). It does not infer commands
from shell help or from a host PATH. No native sed, awk, diff, less or
more filter was identified in this set. Shell builtins can differ.

Input **both** means default stdin and an explicit dash. **In** means
stdin-only, **dash** requires an operand, and **default** means omit the file.
Output describes fd 1 unless stated. Filter means a potential middle
stage, source a producer and sink a consumer. **err** means diagnostics
use fd 2 when emitted; it does not promise that all failures are detected.
Statuses list normal success first, then failure codes. Record tools are
not transparent binary transports even when they accept NUL.

| Utility | Input | Output / pipeline | Diagnostics | Binary behavior and limits | Status |
|---|---|---|---|---|---|
| cat | both | raw filter | err | exact bytes; only terminal stdin recognizes Ctrl+D | 0 / 1 |
| head | default | prefix filter | err | newline count, can read ahead; dash opened as path, writes unchecked | 0 / 1 / 2 usage |
| wc | both | count filter | err | byte counting supports binary; padded fields, writes unchecked | 0 / 1 |
| cksum | both | checksum filter | err | binary input; emits text, not original bytes | 0 / 1 |
| cmp | two paths | difference source | err | compares bytes; no stdin substitution | 0 equal / 1 differ / 2 error |
| cut | both | selection filter | err | byte and field selection; line rules, not Unicode graphemes | 0 / 1 |
| fold | both | wrapping filter | err | adds line breaks; byte or column accounting | 0 / 1 |
| expand | both | tab filter | err | transforms tabs and tracks columns | 0 / 1 |
| grep | both | matches/count filter | err | bounded 8192-byte lines; restricted regex engine | 0 match / 1 none / 2 error |
| sort | both | filter or output file | err | 256 records, 1024-byte lines; no spill | 0 / 1 |
| uniq | both | filter or output file | err | adjacent records, 4096-byte line limit | 0 / 1 |
| comm | dash | column filter | err | two sorted inputs; 4096-byte line limit | 0 / 1 |
| join | dash | join filter | err | one stdin only, 4096-byte records, groups of eight | 0 / 1 / 2 usage |
| paste | both | delimiter filter | err | record oriented, at most eight inputs | 0 / 1 / 2 usage |
| tr | in | translation filter | err | byte sets; deletes or squeezes by request | 0 / 1 / 2 usage |
| tee | in | copy filter and files | err | scans even pipes for 0x04, unsafe for arbitrary bytes | 0 / 1 / 2 usage |
| nl | both | numbering filter | err | line and section semantics | 0 / 1 / 2 usage |
| od | both | dump filter | err | binary input, formatted text output | 0 / 1 / 2 usage |
| split | both | file sink, no payload on stdout | err | byte or line chunks, bounded names | 0 / 1 / 2 usage |
| xargs | in | command sink, child output | err | token limits, 0x04 handling can truncate pipes | 0 / child result, 1 failure, 2 usage, 127 unresolved |
| echo | none | line source | no ordinary diagnostic | literal string arguments, ignores failed writes | 0 |
| printf | none | format source | err | format escapes, argv cannot contain NUL | 0 / 1 / 2 usage |
| basename, dirname | none | path sources | err | argv components, newline terminated | 0 / 1 / 2 usage |
| find | none | traversal source | err | names and paths, not file contents; use standalone | 0 / nonzero |
| ls | none | directory source | err | plain raw rows off TTY, embedded newlines ambiguous | 0 including broken pipe / 1 access failure |
| tail | none | diagnostic stub | stdout | no filter implemented | 1 |

The utility-specific Io traits expose different contracts. Some return
write results that callers discard. Others hide partial writes behind
libc write_all, which yields on Again. Several readers bound Again retries;
these are not a shared readiness contract. The startup helper native.rs
collects arguments, not input. For new byte filters borrow fd 0, close
only opened paths, block on the ordinary inherited descriptors, consume
only the reported prefix, finish short writes, and keep fd 2 separate.
Never treat a byte as EOF on redirected input. Test empty and mixed
operands, binary data through a real pipe, a closed reader, and reaping
separately from the last stage's status.

The previous UX-01B broad host run reported comm and regex hangs.
The presence of a source path here does not clear those failures or
qualify all flags. Other utilities and their output conventions are
unchanged in this milestone.
