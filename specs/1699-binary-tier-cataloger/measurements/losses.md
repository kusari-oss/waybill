# Ways the binary tier's output goes missing (FR-002)

## The whole tier

| Path | Tree | Document today |
|---|---|---|
| `--no-binary-scan=all` | `no-binary-scan-all` | no binary-tier component; `waybill:binary-scan-suppressed=all` |
| package readers switched off (`--no-package-db`) | `no-package-db` | no binary-tier component; nothing says the tier did not run |

Searched for others: `binary::read` returns no `Result`; nothing in `scan_fs/binary/` catches a panic, so a panic ends the process with no document; the walk skips a directory it cannot read and goes on. **No whole-tier loss was found that leaves a document without saying so, other than `--no-package-db`**, where the operator turned the readers off. No C255 entry for a whole-tier loss is added by this spec.

Found, not changed: with `--no-package-db` the document does not say the binary tier did not run.

## One binary (out of scope, listed for #1864)

| Path | What happens | Document |
|---|---|---|
| a file smaller or larger than the size limits | skipped | nothing |
| a file with a binary's magic that does not parse | WARN `skipping binary parse` | nothing for the parse; a Go binary's BuildInfo may still be read (tree `go-binary`: the warning and the modules both appear) |
| a fat Mach-O that does not parse | logged | nothing |
| a file that cannot be read | skipped | nothing |
| an archive that cannot be read | WARN `archive unreadable; not reported` | nothing |
| a directory that cannot be listed | the walk skips it | nothing |
