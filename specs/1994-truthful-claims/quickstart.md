# Quickstart: check spec 1994

```sh
cargo build -p waybill --bin waybill
specs/1994-truthful-claims/measurements/probe.sh target/debug/waybill specs/1994-truthful-claims/measurements/trees <scratch>/head
```

Read against `measurements/specify-time.md` (main):

- **`brew-bad`, `alpm-bad`, `helm-lock-bad`, `helm-subchart-bad`, `rpm-wal` (non-empty `-wal`):**
  - one C255 record each (`unreadable-entry`, `wal-unread`);
  - C104 `partial`, with C105 naming `cataloger-input-partial`;
  - the same components as today.
- **`hpack-defaults`:** no `complete` claim for the root's dependencies, and C105 names `manifest-partial: 1 haskell`.
- **`tier --tier=source-and-binary`:** the executable and its libraries, with the pypi component.
- **`split-one`:** its document in `--output-dir`, and nothing in the working directory.
- **`rpm-bdb --include-legacy-rpmdb`:** a non-zero exit naming the removal. With only the variable set, a warning and a normal scan.
- **`opkg-ambiguous`:** `waybill:scan-ambiguity` in all three formats.
- **The controls** (`hpack-plain`, `rpm-plain`, `opkg-rootfs`, `split-two`, `tier --tier=all`) are equal to main after masking.

The suite form of the same checks: `cargo nextest run --workspace -E 'binary(truthful_claims)'`.
