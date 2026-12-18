# Contract: the index-free clean check

## Commands

Every call:
- carries `-C <repo> -c core.fsmonitor=false -c core.hooksPath=<null device> --no-pager`;
- runs with `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, stdin from a scratch file or null, and spec 1530's 30 s budget per call.

The shared runner refuses at the call site:
- any of `ls-files`, `status`, `diff`, `diff-index`, `diff-files`, `add`, `commit`, `checkout`, `describe`, `update-index`, `stash`, `reset`;
- `hash-object` without `--no-filters`, or with `-w`;
- `check-ignore` without `--no-index`.

| Step | Command |
|---|---|
| top level | `rev-parse --show-toplevel` (canonical result must equal the canonical scan root) |
| commit | `rev-parse HEAD` (40 or 64 lowercase hex, else `no-commit`) |
| HEAD's entries | `ls-tree -r -z --full-tree HEAD` |
| tracked content | `hash-object --no-filters --stdin-paths` (paths of present, non-symlink blobs, one per line) |
| symlinks | `cat-file blob <oid>` per tracked symlink |
| untracked | `check-ignore --no-index --stdin -z` (candidate paths; directories with a trailing `/`) |
| submodules | the same steps in each gitlink directory that is a checkout's top, after `rev-parse HEAD` equals the pin |

## Verdict

**Clean** when every tracked blob is present and hashes to its oid, its executable bit (Unix, unless `core.fileMode` is `false`) matches mode `100755`, every tracked symlink's target equals its blob, every checked-out gitlink is at its pin and clean, and every untracked candidate is ignored.

Anything else is **modified**, counted by kind. A gitlink not checked out counts as nothing, as for git.

## Untracked candidates

The walk skips `.git` and gitlink directories. A directory holding no tracked path is a candidate as a whole; it is entered only when `check-ignore` does not report it ignored. A path HEAD does not list is a candidate.

## Never

- a command that loads the index (research R1);
- writing into the tree or `.git` (spec 1975): `hash-object` without `-w` writes no object.
