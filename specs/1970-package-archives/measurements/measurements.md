# Spec 1970 measurements (2026-12-17)

## Hashes (research R5)

- `anyhow-1.0.102.crate` (local Cargo cache): SHA-256 `7f202df8…b842c`, equal to this
  repository's `Cargo.lock` checksum for `anyhow 1.0.102`.
- `debug-1.11.0.gem` (rubygems.org): SHA-256 `1425db64…1aef2`, equal to the `sha` that
  `https://rubygems.org/api/v1/versions/debug.json` publishes for 1.11.0 (`ruby`).

## Crate manifests (research R4): `crate_manifests.py`, output `crate_manifests.txt`

2,041 crates in the local `~/.cargo/registry/cache`: every one has exactly one
`<top>/Cargo.toml` one directory deep, with string `[package] name` and `version`, the top
directory `<name>-<version>`, and the file name `<name>-<version>.crate`. `Cargo.toml`
size: min 359, median 1,954, max 69,072 bytes.

## Gem metadata (research R4): `gem_metadata.sh`

| Gem | `metadata.gz` decompressed | name, platform |
|---|---|---|
| debug-1.11.0 | 2,621 | debug, ruby |
| aws-sdk-ec2-1.500.0 | 4,098 | aws-sdk-ec2, ruby |
| mime-types-data-3.2025.0107 | 4,555 | mime-types-data, ruby |
| nokogiri-1.18.8-x86_64-linux-gnu | 10,813 | nokogiri, x86_64-linux-gnu |
| tzinfo-data-1.2025.2 | 31,831 | tzinfo-data, ruby |
| rubocop-1.75.2 | 46,936 | rubocop, ruby |

Members of `debug-1.11.0.gem`: `metadata.gz`, `data.tar.gz`, `checksums.yaml.gz` (plain
tar). The YAML's top value is tagged `!ruby/object:Gem::Specification`; `version` is
tagged `!ruby/object:Gem::Version` with a `version` string.

`yaml_probe.rs` (a throwaway binary against `serde_yaml = "=0.9.34"`, the workspace's
version) read all six: top tag `!ruby/object:Gem::Specification`, and the expected name,
version and platform each time.

## Census Cellar, main `0ebb326` (run 49935696962): research R9

- 29 `.gem` files under `ruby@3.4/3.4.13/lib/ruby/gems/3.4.0/cache/`, each a
  `pkg:generic/<file>.gem?file-sha256=` component, and each also reported installed as
  `pkg:gem/<name>@<version>` (29 of 29).
- Found inside them: 29 `pkg:generic/data.tar.gz?file-sha256=` components, 10 main
  modules `pkg:gem/<name>@0.0.0-unknown` (each with declared licences), the main module
  `pkg:gem/resolv-replace@0.1.1` (merged with its installed copy), and
  `pkg:generic/47@0.0.0-unknown`.
- Root `pkg:gem/debug@0.0.0-unknown`, heuristic `ecosystem-priority`, confidence 0.7.
- The installed gems carry no licences (`pkg:gem/debug@1.11.0`: none), while
  `pkg:gem/debug@0.0.0-unknown` declares `Ruby`, `BSD-2-Clause`.
- No other census document (Linux, Windows) mentions a `.gem` or `.crate`.

## Fixture and corpus caches (research R10)

`find ~/.cache/waybill/{fixtures,corpus} -name '*.gem' -o -name '*.crate'`: 0 files.
