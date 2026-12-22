# Research: cargo host reads (spec 1988)

Read-only surveys at main `32bbb97`. Line numbers are from that commit; re-read each site before changing it.

## R1. The gate

- **Decision:** `--cargo-host-cache`, a `sbom scan` flag, off by default. It becomes `CargoOptions.host_cache: bool` (`scan_fs/package_db/cargo/configured.rs`), built in `cli/scan_cmd.rs` beside `configurations` (near line 3689), and reaches the reader as `CatalogContext.cargo`. `CARGO_OPTIONS_OFF` has it false. Both host reads run only when `ctx.scan_mode == ScanMode::Path && ctx.cargo.host_cache`.
- **Rationale:** the cargo options already reach the reader explicitly through the catalog context, with no environment bridge. Spec 1987's Gradle gate needed a variable only because Gradle's options are read from the environment (spec 1690). One flag for both caches (A1).
- **Alternatives:** an environment variable (not needed, and a second channel for one decision); a gate inside each read function (the image check would be duplicated).

## R2. The cargo home

- **Decision:** one function, `cargo_home()`: `$CARGO_HOME` if set and non-empty, else `$HOME/.cargo`, else `%USERPROFILE%\.cargo`. It moves from `cargo/git_checkout.rs` (lines 31–37, today's) into a module both reads use.
- **Rationale:** FR-003. The checkout read already finds the cargo home as cargo does; the registry read (`cargo.rs::registry_cache_authors`, line 861) reads `$HOME` only.

## R3. The registry read moves to a post-pass

- **Today:** `registry_cache_authors(&pkg.name, &pkg.version)` is called while each `Cargo.lock` package becomes an entry (`cargo.rs` line 732), with no access to the catalog context, so it runs in every scan mode. Its result is `maintainer`, which becomes `supplier`.
- **Decision:** the call is removed from the entry builder. A post-pass, `registry_src::apply(entries, &cargo_home)`, runs in the cargo reader's `finalize` next to `git_checkout::apply`, under R1's condition. For each crates.io entry (`cargo::from_crates_io(purl, source_type)`, the test `registry::may_claim_registry` uses for cargo) it reads `registry/src/<index>/<name>-<version>/Cargo.toml` and, when `package.authors` is non-empty:
  - sets the internal authors key (R4), not `maintainer`;
  - adds C340 (R5).
- **Which index directories:** only crates.io's, `index.crates.io-*` (sparse, cargo ≥ 1.70) and `github.com-1ecc6299db9ec823` (its git index). An alternate registry's directory can hold a same-named crate.
- **Supplier:** without `maintainer`, the supplier comes from `scan_fs/mod.rs::supplier_from_purl`, `crates.io`, with or without the opt-in (FR-004).
- **Alternatives:** pass the context into the entry builder (it has many callers, and the read would still run per package rather than once per scan).

## R4. Authors reach the formats' author fields

- **Decision:** an internal annotation key, `waybill:manifest-authors`, registered as `KeyKind::Internal` in `waybill-common`'s annotation key list, so it never reaches a document as a property. Its value is a JSON array of `{name, email?}`, parsed from each `authors` string (`Name <email>` gives both, anything else is a name). The writers turn it into native fields:
  - **CycloneDX 1.6:** component `authors[]`, each an `organizationalContact` (`name`, `email`);
  - **SPDX 2.3:** `originator`, `Person: <name> (<email>)`, for the first author. SPDX 2.3 has one originator per package;
  - **SPDX 3:** `originatedBy`, one `Person` element per author, deduplicated like the `Organization` suppliers (`generate/spdx/v3_agents.rs`, whose `originated_by` slot exists and is never filled today).
- **The mapping row:** A5 (`author (person)`), today "omitted — waybill's resolution layer does not currently surface an originator/author signal" in all three formats. It is filled. Its extractor, today `empty` on all three sides, compares the first author's name across the three formats (SymmetricEqual); CycloneDX and SPDX 3 carry the full list, which the row states.
- **Rationale:** A2. The internal-key route has a precedent: `waybill:licence-sources` is read by the CycloneDX writer into native `licenses[].url` and withheld as a property. A new field on `PackageDbEntry` and `ResolvedComponent` would touch about 200 struct literals (129 and 74) for one reader.
- **Alternatives:**
  - a native field on both structs (above);
  - joining all authors into one SPDX 2.3 `originator` (not the field's `Person: name (email)` form);
  - CycloneDX's deprecated `author` string, which A5 names today (1.6 deprecates it for `authors[]`).

## R5. The record

- **Decision:** C340, extended. A crate that takes its authors from the registry cache carries `{"cache": "cargo-registry-src", "fields": ["authors"]}`, beside `{"cache": "cargo-git-checkout", "fields": ["licenses"]}`. A crate is registry-sourced or git-sourced, never both, so one value per component suffices. The C340 extractor (`parity/extractors/mod.rs` line 970, SymmetricEqual) needs no change; the mapping row's text gains the value.
- **Rationale:** A3. C340 is the record of a fact a component took from a host cache.

## R6. What changes, and where (plan-time measurements, `measurements/plan-time.md`)

- **Committed documents:** one file names a host-sourced cargo supplier, `public_corpus/rust-ripgrep` (`cdx.json`, `spdx-2.3.json`; `spdx-3.json` by the same component): `shlex@1.3.0`. The other census hit, `subject_and_reach/projects/root-purl/o.spdx.json`, is the scanned root crate's supplier from its own manifest, not a host read. No committed fixture names C340.
- **The corpora's cargo targets on this machine** (main's binary, empty against warm `~/.cargo`, three formats, documents equal once suppliers are removed):
  - `rust-ripgrep`: 14 of 60 cargo components change supplier;
  - `rust-zizmor`: 191 of 450;
  - neither has a git dependency, so no C340.
- **The harnesses:**
  - **the public corpus** (`tests/public_corpus.rs`) scans with the runner's `HOME`, after the workflow builds waybill (`cargo build --release`), so the runner's `registry/src` holds what that build compiled. Predicted: the `rust-ripgrep` goldens change in `shlex@1.3.0` only, its supplier becoming `crates.io`, in all three formats;
  - **the quality corpus** (`xtask/src/quality/measure.rs` line 73) scans with an isolated `HOME`. Predicted: no metric changes on any target;
  - **the bench** scans with the runner's `HOME`, but `cargo-workspace-medium`'s crates are synthetic: empty and warm `HOME` give the same bytes (89,516) and no non-crates.io supplier. Predicted: unchanged.
- **CI's runner cache is not predicted crate by crate:** of `rust-ripgrep`'s 12 crates that waybill's own `Cargo.lock` pins at the same version, all 12 take authors here, but the committed golden shows one. The prediction above does not need it: without the opt-in, a document no longer reads the cache at all.

## R7. Tests

- **Isolation:** `tests/common/normalize.rs::apply_fake_home_env` sets `CARGO_HOME` to an absent directory and `HOME` to a fake one. A test that scans a cargo tree without it inherits the developer's `HOME`; the full-suite census finds any baseline that held a host author.
- **New suite:** `tests/cargo_host_reads.rs`, on the probe's tree as committed fixtures (a cargo home holding both caches, `waybill-fixture-*` names), each scan with a fresh `HOME` and `CARGO_HOME` removed or set.

## R8. Docs and follow-ups

- **Docs:** `sbom-format-mapping.md` rows A5 and C340; `docs/ecosystems.md`'s cargo section; `CHANGELOG.md`; `docs/development/spec-notes.md`.
- **Follow-up, not in scope:** the gem reader also turns a gemspec's `authors` into `maintainer`, and so into `supplier` (`gem.rs` line 836). That reads the scanned tree, not the host, so it is a field question, not a host read. To raise with Mike; no issue filed.

## R9. A third host read: cargo's own resolver (found at tasks time; measured at implement time)

- **What:** on a scan without `--offline`, the cargo reader runs `cargo metadata --format-version 1 --offline --locked` in each workspace (`cargo.rs::resolve_activated_deps_via_cargo_metadata`, called near line 2368; milestone 205). cargo resolves against the host's index and unpacked `registry/src` under the host's cargo home. Its answer decides which declared-optional dependencies are activated, and so their lifecycle classification. With `--offline`, the subprocess is skipped (#771, #1302).
- **So:** the spec's constraint "without the opt-in, the cargo reader reads nothing outside the scan root" does not hold for online scans while this runs by default. A cold host makes cargo fail and the reader falls back; a warm one gives the resolved set. Neither spec 1987's inventory (`specs/1987-jvm-host-reads/measurements/host-reads.md`) nor this spec's input lists it.
- **Decision (Mike, at analyze, C1):** tracked separately. Gating it by `--cargo-host-cache` would change every default online cargo document's optional-dependency classification, a trade-off that needs its own measurement. This spec's constraint and FR-002 are worded for waybill's own reads and `--offline` scans, which every corpus and harness scan is (public corpus except the nix-closure target, `xtask/src/quality/measure.rs` line 34, `xtask/src/bench/run.rs` line 156). An issue is drafted for Mike's approval (tasks T024). `--cargo-build-args` (spec 1976) also runs cargo, but only when the operator passes it, as `--gradle-resolve` does.
- **Measured (T024, the branch head, online with `--no-deps-dev --no-clearly-defined --enrich-no-cache`):** the committed `optional_dep/cargo` fixture, scanned with an empty `HOME` and with this machine's. Five of its eight crates (`proc-macro2`, `quote`, `serde_derive`, `syn`, `unicode-ident`) are `required` with the empty `HOME`, and `excluded` with `waybill:lifecycle-scope` `build` (`proc-macro`) with the warm one. Both documents say `complete`. The issue is drafted for Mike's approval.
