# The "empty list means walk again" rule (FR-002)

When the shared walk collected no path for yocto or golang, `read_all` passes "no list" and the reader walks the tree itself (`package_db/mod.rs:1917`–`:1930`, `:2032`).

## When the second walk runs

On every scan whose tree has no `go.mod` (for golang) or no Yocto file (for yocto), that is, on most scans. The `other` baseline tree (`tests/five_readers.rs`) is one: both second walks run there.

## Whether it finds anything the shared walk did not

| | Shared walk | The reader's own walk |
|---|---|---|
| Depth limit | 16 | golang 6 (`golang/legacy.rs:45`); yocto 8 (`yocto/recipe.rs:99`) |

The reader's own walk is shallower, so depth gives it nothing. For the skip rules, one probe at the base commit: a tree whose only `go.mod` (or only Yocto layer) sits under a directory of the given name, scanned once.

| Directory | Go component found | Yocto recipe found |
|---|---|---|
| `build/` | no | no |
| `dist/` | no | no |
| `target/` | no | no |
| `vendor/` | no | no |
| `.hidden/` | no | no |
| `out/` | yes | no |
| `third_party/` | yes | yes |

`third_party/` is the control: the probe finds a component where the shared walk reaches. Under the five names the shared walk skips, the second walk found nothing either. (`out/` for Yocto is a difference between the two readers' shared-walk rules, not a fallback effect.)

## Conclusion

No tree was found where the second walk produces a component. That is seven directory names and two depth limits, not a proof, so the rule is kept exactly (plan research R3). It costs an extra walk of the tree, to depth 6 and to depth 8, on every scan without Go or Yocto files; removing it is a candidate for a later change with a wider measurement.
