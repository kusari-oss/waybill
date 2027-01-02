# Research: how to split waybill-cli into crates

The maintainer (2026-12-29) on Principle VI:

> The intent of Principle VI was … so that not everything ends up in one crate, but also so that not everything sprawls across a bunch of random crates. … in a perfect world it probably would be 60-ish crates or even more for the ecosystems. However, I worry that it would make it very difficult to have you or other agents figure out what's going on across multiple crates. … common stuff remains in common, the cli should be focused purely on the cli interface bit, and then maybe something else for all these ecosystems.

## R1. How other large Rust workspaces split (surveyed 2026-12-29)

| Project | Crates | Split axis | Plugin-like units |
|---|---|---|---|
| uv | 92 | responsibility (version parsing, resolver, installer, …), plus command families | n/a |
| ruff | 56 | layer × language | one crate: about 784 lint-rule files in `ruff_linter`, in 60 family modules |
| rust-analyzer | ~44 | layer: syntax, then semantics, then IDE, then LSP | one crate per feature family: 134 assists in `ide-assists` |
| cargo | ~20 | the main crate plus helper libraries | modules: `src/sources/{registry,git,path,…}` |
| biome | 109 | language × phase | one crate per language; its rules are modules |
| oxc | 46 | layer | one crate: 886 rule files in `oxc_linter` |
| deno | ~65 | strict layers | one crate per extension (31) |
| wasmtime | ~58 | component | instruction sets are modules in `cranelift-codegen`, behind features |
| vector | ~30 | the main crate plus shared libraries | 49 sources, 55 sinks and 19 transforms as modules, one Cargo feature each |
| nushell | 45 | layer | about 32 command categories in one `nu-command` crate |
| helix | ~15 | layer | 341 languages as data, not crates |

The principles that recur:

1. **Plugins are modules, grouped by family, inside a crate that owns their shared interface.** Seen in ruff, oxc, rust-analyzer, biome, vector, cranelift and cargo. None of these projects gives each of 50 or more plugins its own crate.
2. **A unit gets its own crate when it is large, used on its own, or a separate process.** Seen in deno's extensions, wasmtime's WASI proposals and biome's languages.
3. **Cargo features, not crates, slim the build per plugin.** Seen in vector and cranelift.
4. **The layers are written down, including what a crate must not know.** rust-analyzer: "`rust-analyzer` is the only crate that knows about LSP". deno: "lower layers must not depend back up".
5. **The binary crate is thin.** uv's keeps "process initialization, command dispatch, top-level diagnostics".
6. **A flat `crates/` directory, each crate named after its directory, with one shared prefix,** so that "`ls ./crates` gives immediate bird's eye view" (matklad).
7. **Splits follow measured rebuilds, not size.** uv's command split made paired rebuilds 30–43% faster, median of 3 (astral-sh/uv#22199).
8. **Navigation aids are maps and commands, not tours:** deno's "where to make a change" table, and the scaffolding commands in oxc, biome and ruff.

No surveyed project tests its internal dependency direction. Cargo rejects cycles; everything else is review.

Sources:
- https://matklad.github.io/2021/08/22/large-rust-workspaces.html
- https://matklad.github.io/2021/09/04/fast-rust-builds.html
- https://github.com/astral-sh/uv/pull/22199
- https://blog.rust-lang.org/2025/09/10/rust-compiler-performance-survey-2025-results
- Each project's repository tree and architecture document.

## R2. Agents in multi-crate repositories

- **Context files don't measurably help.** Gloaguen et al., ICLR 2026 (https://arxiv.org/html/2602.11988), found that context files "do not generally improve task success rates". Repository overviews didn't shorten an agent's path to the right file. LLM-written files lowered success by 0.5–2% and raised cost by 20–23%.
- **The nearest context file applies.** Claude Code loads a subdirectory's CLAUDE.md on demand, and AGENTS.md's convention is that the file nearest the edit wins (oxc keeps 18 of them).
- **No study measures crate boundaries directly.** Practice points to a short crate list, consistent naming, one map with a "where to change X" table, and a scaffolding command. Each of these replaces exploration with lookup.

## R3. The readers' own structure (main 690363ab1)

`scan_fs/package_db` holds three kinds of module.

- **Ecosystem readers, in families that share code within the family:**

  | Family | Members | Lines |
  |---|---|---|
  | OS package databases | dpkg, opkg, ipk, rpm (three modules), apk, alpm, brew, Yocto, sharing `control_file` | about 16k |
  | JVM | Maven (four modules), Gradle, the Kotlin DSL, Scala, and Bazel through `maven_install` | about 19k |
  | JavaScript | npm and Deno, which reuses npm | about 16k |
  | Go | `golang`, `go_binary`, `go_crypto` | about 18.5k |
  | C and C++ builds | CMake, CMake download, Conan, vcpkg, installed libraries, TheRock, git submodules | about 20k |
  | Pants | six modules sharing `pants_common` and `pants_resolve` | about 9k |
  | Single ecosystems | Nix (32k), pip (11k), Haskell (7k), Cargo (7k), NuGet (6k) | |
  | Small ecosystems | gem, composer, CocoaPods, Swift, Dart, Erlang, Elixir, Helm | 1–4k each |

- **Helpers shared across families,** about 15: path exclusion (27 users), declared licences (14), identity records (12), version requirements (12), project roots, authors, dependency hints, workspaces, licence files, name validation and templates.
- **Passes across all ecosystems:** file hashes, owned files, copyright, entry passes.

Couplings across families are few:
- **nix** is used by cargo, golang and haskell, for nix-built packages;
- **pip** is used by pants, nix and installed libraries;
- **golang** is used by gem and gradle, which looks like a helper misplaced inside the Go reader.

`waybill-common` already holds the shared vocabulary, behind its `std` feature: package URLs, licences, hashes, CPEs, bom-refs and `annotation_keys`. Its kernel-shared part stays `no_std`.

## R4. What follows

- **Readers become modules of an ecosystem-family crate, not crates of their own** (R1.1, R2). About 60 per-ecosystem crates would be the sprawl the maintainer warns about, and no surveyed project does it.
- **Not one crate for all readers either.** The readers are 190k lines. The binary's 236k product lines peak at 3.72 GB, and its test build at 5.75 GB (spec 2024). A 190k-line readers crate with its tests would likely miss the 2.5 GB-per-compile target. That is inference from those two figures, not a measurement.
- **The family is the unit,** as biome splits by language and deno by extension. The families in R3 make about 12 to 15 crates of 3–32k lines. Small ecosystems with no family share one crate.
- **The layers, top to bottom:**
  1. `waybill-cli`: the command line only;
  2. features usable on their own (enrichment, attestation, tracing, editing);
  3. `waybill-sbom`: the document writers (since phase 4g, with the document code they use: the cross-tier binding and the format-parity extractors; constitution 5.2.0);
  4. `waybill-scan`: orchestration, the reader registry, binaries, archives and image pulls;
  5. the ecosystem families;
  6. the cataloger interface every reader implements, with the cross-family helpers;
  7. `waybill-common`: the vocabulary, plus the kernel's event structs.

  That's about 20 to 25 crates in all, on one screen.
- **What helps agents and people find their way:** a `crates/` map naming each crate's job, what it may depend on, and where to change things; one scaffolding command for a new reader; and a test of the dependency direction, which no surveyed project has.

Inference, to be measured in the plan: the compile time and peak memory of a family crate against one readers crate. A prototype of one family (OS packages, the most self-contained) measures both before the rest follows.
