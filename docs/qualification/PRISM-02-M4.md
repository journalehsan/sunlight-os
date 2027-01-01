# PRISM-02-M4 qualification

Run the [M2 reproduction commands](../architecture/PRISM-02-M2.md#reproduction)
and compare raw counts with M3A. The five-package suite includes the Prism
goldens and the scoped broker tests. Run both MIT checks from M3A. For the
second, isolate the Terminal regex dependency in a scratch MIT crate with
the same lock versions and features, copy tools/prism-test/deny.toml, and
run `cargo deny --target x86_64-unknown-none check`. Record the release
ELF digest separately from installed identity.

## Execution contracts

A block has at most 64 expression and member nodes. The scanner balances
nested braces, but the evaluator accepts only expressions. Semicolons
separate results. A missing field in a block yields null, so a directory
does not satisfy the file length test. Select expansion uses M3 lookup
errors. Tee captures typed objects for the session. General variable
lookup remains unavailable.

The host and file sinks share M2 presentation, including its trailing
blank line and CRLF console conversion. Format-List and Format-Table use
the same default view. AutoSize and Wrap preserve M2 sizing and truncation.
Property selects an ordered view before rendering. Format commands collect
one text object per nonempty rendering.

The broker checks the grant before source execution and rechecks every
mutation. The first pull precedes file creation so a lazy listing can
snapshot its names. Scalars and fixed-width Where and ForEach rows write
as they arrive. For adaptive tables, truncating sinks publish each M2
prefix, appending the new suffix when possible and replacing that output
when widths change. This retains the group and can cost quadratic CPU
time. A mixed stream may read back its own preceding scalar output.
Append uses the broker's append mode without reading or rewriting old
bytes. For adaptive tables only, append waits for the group's final widths
because later columns could otherwise require rewriting earlier rows.
Empty Out-File creates or truncates the file unless appending.

## Required installed gates

Record every step in the results ledger. A blocked step stays open. A
failed sync fails persistence. Do not retry on the preserved generation
63 disk, force power off, repair storage or substitute a live image.

1. Once SUNFS-POSIX-01 provides a cleared installed development system,
   record dev.sh status, version, verify and apps. Use dev.sh update terminal
   when supported, otherwise use the normal full update. Close Terminal
   normally, reopen it, and record version terminal and verify terminal
   with the installation UUID, generation and selected and live digests.
2. Run the M3A broker matrix in a trusted native test host on that build.
   Use disposable sibling roots with distinct sentinel files. Run read,
   replace, exclusive create, rename and delete separately in each column
   below with fresh inputs. Check both endpoints of rename. Compare bytes
   and directory contents after each denial. Record actual Failure values.
   The normal Windows tab cannot manufacture grants or stale handles.
   Hosted tests alone cannot satisfy this step.

   | Context | Read | Each mutation |
   | --- | --- | --- |
   | Full | allow | allow |
   | Read-only | allow | ReadOnly |
   | Outside grant | Denied | Denied |
   | Absent endpoint | Unavailable at connect | Unavailable at connect |
   | Unknown bundle | UnknownBundle | UnknownBundle |
   | Closed or foreign handle | Stale | Stale |
   | Parent traversal | Denied | Denied |
   | Intermediate and leaf symlink | Denied | Denied |

   Include a missing reply handle (Malformed), reissued handle (Stale),
   and read-only append and mkdir. If a link cannot be provisioned, record
   that cell as open. Require all cells before passing the matrix.
3. In a fresh Windows tab create and enter a new directory under the
   Documents/Prism grant. Write a file named big with 1001 ASCII x bytes
   using Set-Content -NoNewline and a file named small with one byte.
   Compare the console and file bytes at the same width, including line
   endings. Require True after each successful write.

       Get-ChildItem | Where-Object { $_.Length -gt 1000 } | ForEach-Object { $_.Name.ToUpper() } | Out-File names.txt
       $?
       Get-Content names.txt
       Get-Content names.txt | Tee-Object -FilePath tee.txt
       Get-Content tee.txt > copy.txt
       Get-Content tee.txt >> copy.txt
       Get-Content copy.txt

   Require BIG followed by CRLF in names.txt and tee.txt and two copies
   in copy.txt. Verify no BOM. Record each command and readback separately.
4. Close file users. Through the authorized storage owner record successful
   sync, clean unmount and remount of the test storage independently.
   Verify the same files through the same grant after remount.
5. Request ordinary shutdown via powerd and powerctl(0). Require serial
   confirmation of sync and release of both leases, successful settlement
   and automatic power-off. Require an unattended cold installed start,
   dev.sh verify, matching running Terminal identity and a repeat of all
   three file checks without manual recovery. Record each outcome.
