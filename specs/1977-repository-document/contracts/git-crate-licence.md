# Contract: a git crate's licence from the host's cargo checkout

## When

A `--path` scan (`CatalogContext.scan_mode == Path`), for each cargo lock entry whose source is `LockSource::Git { url, commit }` and which has no licence. Image scans never look.

## Cargo home

`$CARGO_HOME` when set and not empty; else `$HOME/.cargo`, or `%USERPROFILE%\.cargo` on Windows; else no lookup.

## Finding the checkout (origin check by commit)

1. **List:** `<cargo home>/git/checkouts/*/` (not recursive).
2. **Candidates:** in each, subdirectories whose name is a prefix of the commit, at least 7 characters long.
3. **Keep** a candidate only if `.cargo-ok` exists and `.git/HEAD` resolves to exactly the full commit:
   - `HEAD` holding a hex object name is that name;
   - `ref: <ref>` is read from `.git/<ref>`, else from the `.git/packed-refs` line ending ` <ref>`;
   - one level of `ref:`, files only, no git process.
4. **Several survivors:** the first in path order. They hold the same tree.

## The manifest

In the checkout, a walk (depth 6, not entering `.git` or `target`, symlinks not followed, at most 2,000 `Cargo.toml` files) finds the first manifest, in path order, whose `[package].name` and `[package].version` equal the lock entry's.

Its licence is resolved by `resolve_cargo_declared_license`, with a `WorkspaceContext` over the checkout for `license.workspace = true`. `license-file` is not read, as for main modules (spec 1010). No manifest, or no licence: nothing.

## Output

- **Licences:** the entry's `licenses` gains the declared expression.
- **Record:** `extra_annotations` gains C340 `waybill:host-cache-facts` = `{"cache": "cargo-git-checkout", "fields": ["licenses"]}`, a component-scope row, `SymmetricEqual`.

Nothing else changes: not the purl, not the edges, not deps.dev.
