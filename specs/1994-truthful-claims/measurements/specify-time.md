# Probe output at specify time

Main `ce8275e` (waybill 0.22.1-dev, debug build), macOS arm64, 2026-12-23. `./probe.sh <waybill> trees <out>`: each tree is scanned `--offline --no-deep-hash` with a fresh `HOME`, in all three formats. The rows are read from the CycloneDX document, the `WARN` lines from the scan's log, and the SPDX document-name warning appears for every tree without a root name. The rpm trees are built from the fixtures cache (`tests/fixtures.rev`) and the tier tree's binary is a copy of `/bin/ls`, both at run time.

## Corpus reach

- **Partial hpack manifests:** no committed corpus golden has one. All seven `hpack-*` targets carry the root's own `complete` claim with `waybill:hpack-read-outcome`'s `manifests-partial` empty. The same filter reports 1 partial manifest and the root's `complete` claim in `hpack-defaults` (positive control).
- **No** corpus target scans with `--tier`, `--split` or `--include-legacy-rpmdb` (the harness passes none of them). No golden of the 28 holds a `pkg:brew`, `pkg:alpm`, `pkg:opkg`, `pkg:helm` or `pkg:rpm` component; the same filter finds them in this probe's `brew-bad` (1) and `rpm-plain` (11).

## Output

```text
== alpm-bad
  exit=0
  C104=complete  C105=-
  C255=-
  components: alpm=1 generic=1
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
  WARN waybill::scan_fs::package_db::alpm: pacman: failed to read desc file, skipping package path=<trees>/alpm-bad/var/lib/pacman/local/waybill-fixture-bad-1.0-1/desc error=stream did not contain valid UTF-8
  WARN waybill::scan_fs::package_db::alpm: pacman: missing files manifest, skipping file-claim registration path=<trees>/alpm-bad/var/lib/pacman/local/waybill-fixture-bad-1.0-1/files
  WARN waybill::scan_fs::package_db::alpm: pacman: missing files manifest, skipping file-claim registration path=<trees>/alpm-bad/var/lib/pacman/local/waybill-fixture-good-1.0-1/files
== brew-bad
  exit=0
  C104=complete  C105=-
  C255=-
  components: brew=1 generic=1
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
  WARN waybill::scan_fs::package_db::brew: brew: failed to parse INSTALL_RECEIPT.json, skipping formula path=<trees>/brew-bad/opt/homebrew/Cellar/waybill-fixture-bad/1.0/INSTALL_RECEIPT.json
== helm-lock-bad
  exit=0
  C104=partial  C105=transitive-edges-unresolvable: helm
  C255=-
  components: generic=1 helm=2
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
  WARN waybill::scan_fs::package_db::helm: failed to parse Chart.lock; falling back to Chart.yaml-only version resolution path=<trees>/helm-lock-bad/Chart.lock error=dependencies[0]: invalid type: string "unclosed", expect
== helm-subchart-bad
  exit=0
  C104=partial  C105=transitive-edges-unresolvable: helm, npm
  C255=-
  components: generic=1 helm=2 npm=1
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
  WARN waybill::scan_fs::package_db::helm: failed to process subchart tarball; parent chart continues path=<trees>/helm-subchart-bad/charts/waybill-fixture-sub-1.0.0.tgz error=failed to process subchart tarball at <trees>/
== hpack-defaults
  exit=0
  C104=partial  C105=transitive-edges-unresolvable: hackage
  C255=-
  components: hackage=2
  scan-ambiguity mentions: 0
  WARN waybill::scan_fs::package_db::haskell: haskell: package.yaml uses a construct outside the modelled subset, so its dependency set may be incomplete (FR-001b) path=<trees>/hpack-defaults/package.yaml construct="defaul
== hpack-plain
  exit=0
  C104=partial  C105=transitive-edges-unresolvable: hackage
  C255=-
  components: hackage=4
  scan-ambiguity mentions: 0
== opkg-ambiguous
  exit=0
  C104=complete  C105=-
  C255=-
  components: generic=1 opkg=1
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
== opkg-rootfs
  exit=0
  C104=complete  C105=-
  C255=-
  components: generic=1 opkg=1
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
== rpm-bdb --include-legacy-rpmdb
  exit=0
  C104=unknown  C105=cataloger-input-unsupported: rpm; cataloger-input-unavailable: binary, go_binary, licence_files, maven, pass:binary-join, pass:licence-attach
  C255=[{"cataloger":"binary","input":"maven","reason":"input-unavailable"},{"cataloger":"binary","input":"rpm","reason":"input-unavailable"},{"cataloger":"go_binary","input":"maven","reason":"input-unavailable"},{"cataloger":"go_binary","input":"rpm","reason":"input-unavailable"},{"cataloger":"licence_files","input":"maven","reason":"input-unavailable"},{"cataloger":"licence_files","input":"rpm","reason":"input-unavailable"},{"cataloger":"maven","input":"rpm","reason":"input-unavailable"},{"cataloger":"pass:binary-join","input":"binary","reason":"input-unavailable"},{"cataloger":"pass:licence-attach","input":"licence_files","reason":"input-unavailable"},{"cataloger":"rpm","file":"var/lib/rpm/Packages","reason":"unsupported-database-format"}]
  components: generic=1
  scan-ambiguity mentions: 0
  WARN waybill::cli::scan_cmd: --include-legacy-rpmdb (WAYBILL_INCLUDE_LEGACY_RPMDB) currently has no effect: a Berkeley DB rpm database is not read, and is recorded in the document as a known gap
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
  WARN waybill::scan_fs::catalog::dispatch: cataloger failed; its results are not in the document cataloger="rpm" error=the rpm database is in the Berkeley DB format, which is not read
  WARN waybill::scan_fs::package_db::rpm: detected legacy rpmdb (Berkeley DB) — BDB is not supported in this waybill version; regenerate on rpmdb.sqlite-based RHEL ≥8 to scan path=<trees>/rpm-bdb/var/lib/rpm/Packages
== rpm-plain
  exit=0
  C104=complete  C105=-
  C255=-
  components: generic=1 rpm=11
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
== rpm-wal
  exit=0
  C104=complete  C105=-
  C255=-
  components: generic=1 rpm=11
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
  WARN waybill::scan_fs::package_db::rpm: rpmdb.sqlite is in WAL journaling mode — companion `-wal`/`-shm` present. Waybill's pure-Rust sqlite reader walks only the main file; tables created in the WAL may be invisible. Wo
== split-one --split --output-dir
  exit=0
  in the working directory: waybill.cdx.json 
  in --output-dir: 
== split-two --split --output-dir
  exit=0
  in the working directory: 
  in --output-dir: split-manifest.json waybill-fixture-a.npm.cdx.json waybill-fixture-b.npm.cdx.json 
== tier --tier=all
  exit=0
  C104=partial  C105=transitive-edges-unresolvable: generic, pypi
  C255=-
  components: generic=5 pypi=1
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
== tier --tier=source-and-binary
  exit=0
  C104=partial  C105=transitive-edges-unresolvable: pypi
  C255=-
  components: generic=1 pypi=1
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
== tier --tier=source-only
  exit=0
  C104=partial  C105=transitive-edges-unresolvable: pypi
  C255=-
  components: generic=1 pypi=1
  scan-ambiguity mentions: 0
  WARN waybill::generate::spdx::document_name: Cannot derive SPDX document name: no reliable root name/version or repository identity; supply --root-name and --root-version, --repo and --git-ref, or --scan-target-name. Usi
```
