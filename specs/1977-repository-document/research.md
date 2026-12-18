# Research: A repository scan's document says what the repository is, under what licence, and who owns each file

Every number below comes from `measurements/`, with the script that produced it beside its output. The baseline is waybill at main `54bee123b`.

## R0 — Baseline on caliptra-sw

**Measured** (`measurements/caliptra.md`, `caliptra_profile.py`):
- **Size:** 810 components and 48 orphan reasons; graph completeness `partial`.
- **Subject:** `pkg:generic/src@0.0.0` (heuristic `synthetic-placeholder`, 0.30). It has no licence, and SPDX 2.3's `downloadLocation` is `NOASSERTION`.
- **#2015:** 38 `unowned-binary` orphans, and one `unowned-archive` (the spreadsheet).
  - **Binaries:** 37 are file components (38 files), every file listed by the submodules' pinned trees.
  - **The 38th** is the stand-in `pkg:generic/libc.so.6` for a library the test bench links, which nothing in the tree is.
  - **Scripts:** 11 file-tier scripts under the submodules are unreachable, with no reason.
- **#2023:** 19 git crates, none licensed. Cargo's checkout cache on this host holds all 8 commits, and 10 of the crates declare a licence.

The prompt's 37 binary components are the file components; the 38th orphan is the link stand-in (measured at implement, `measurements/after.md`).

## R1 — The clean check cannot load the index

**Decision.** The tree's state is read with commands that neither load the index nor write:
- `rev-parse --show-toplevel` and `rev-parse HEAD`;
- `ls-tree -r -z --full-tree HEAD`;
- `hash-object --no-filters --stdin-paths` for each tracked file present;
- `cat-file blob` for tracked symlinks;
- `check-ignore --no-index --stdin -z` for paths HEAD does not list.

Each call carries spec 1530's hardening (`-c core.fsmonitor=false -c core.hooksPath=/dev/null --no-pager`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, a time budget, stdin from a file in the scan's scratch directory).

**Clean** means:
- every tracked file is present, its content hashes to HEAD's blob, and its executable bit matches HEAD's mode;
- every tracked symlink points where HEAD's blob says;
- every gitlink whose directory is checked out is at the pinned commit, and that checkout is clean by the same rule;
- no path outside HEAD's list is outside git's ignore rules.

Ignored files (`target/`) do not count. Staged changes that leave the working tree equal to HEAD do not count, because what was scanned is HEAD's content.

**Measured** (`git_status_safety.sh`, `.txt`): a repository whose own configuration sets `core.fsmonitor` and a `filter.<name>.clean` driver.

| command | ran the repository's program |
|---|---|
| `status --porcelain` | yes (fsmonitor and filter) |
| hardened `status --porcelain` | **yes (filter)** |
| hardened `--no-optional-locks status --porcelain` | **yes (filter)** |
| hardened `diff-index --quiet HEAD` | **yes (filter)** |
| hardened `ls-tree -r HEAD` | no |
| hardened `check-ignore --no-index` | no |
| hardened `hash-object --no-filters --stdin-paths` | no |
| hardened `cat-file --batch` | no |
| hardened `rev-parse HEAD` | no |

Spec 1530 measured `core.fsmonitor`, `core.pager` and `core.hooksPath`, and found its `-c` overrides enough for `status`. Filter drivers were not in that probe. `git status` re-hashes a file whose stat data changed, through the file's clean filter, and no `-c` option names every filter a repository can define. The prompt's `git --no-optional-locks status` (spec 1975's finding that it does not write) is therefore rejected: not writing is necessary, not sufficient.

**Correct against git** (`clean_check.py --oracle`, `clean_check_controls.sh`, `.txt`): 11 of 11 control cases agree with `git status` on a synthetic repository with a submodule:
- clean;
- ignored files only;
- a modified, untracked, deleted, mode-changed or retargeted file;
- an untracked file in a new directory;
- a modified or untracked file inside the submodule;
- the submodule at another commit.

caliptra-sw is clean by both.

**Cost** (`clean_check_cost.sh`, `clean_check.py`, `.txt`, three runs each):

| tree | tracked files | bytes | time |
|---|---|---|---|
| caliptra-sw with both submodules | 6,056 + 4 symlinks | 110 MB | 1.79 s cold, then 0.51, 0.51 |
| haskell-language-server | 1,933 | 13 MB | 0.38, 0.11, 0.11 |
| opentelemetry-go | 1,628 | 34 MB | 0.48, 0.13, 0.12 |

The check runs only when the subject would otherwise be the placeholder (R2), so a scan whose subject is a project pays nothing.

**Limits, both in the safe direction:**
- A file git stores through a filter (LFS, `eol` conversion) hashes differently from its blob, so the tree reads as modified and the subject stays `0.0.0`.
- On macOS, a name whose Unicode normalisation differs from the index's reads as untracked, with the same result.

**Alternatives rejected:**
- `git status` with more `-c` overrides: filter names are the repository's.
- Parsing `.git/index` in Rust: the format has four versions, split indexes and path compression, and the check still has to hash content.
- Hashing in Rust: `sha1` is only a transitive dependency. Git also picks the object format (SHA-1 or SHA-256) per repository, and `hash-object` follows it.

## R2 — The repository subject takes the placeholder's place

**Decision.**
- **Where it sits:** a new subject, `Repository`, takes the placeholder's place in `select_root`'s ladder. It applies only where the ladder would return `SyntheticPlaceholder` on a `--path` scan, so every scan whose subject is a project, an override, an image, a Nix package, a workspace root, a TheRock release or a Maven coordinate is unchanged. Its heuristic is new, `repository-checkout` (confidence 0.90). C69 records it as it records any heuristic: only when main modules lost to it.
- **When it applies:** the scan root is its repository's top (canonical `rev-parse --show-toplevel` equals the canonical scan root), HEAD names a commit, and the tree is clean (R1). With `--repo <url> --git-ref <ref>`, the operator's URL and ref are used and no check runs. `--repo` alone takes the URL from the flag and the commit from a clean HEAD.
- **Identity:** spec 1530's `git_submodule::identity`. GitHub, GitLab, Bitbucket and Codeberg remotes give their forge purl type; any other remote gives `pkg:generic/<repo>@<commit>?vcs_url=git+<url>`; no remote gives `pkg:generic/<directory>@<commit>`. Credentials are stripped as for submodules. The remote is the one the scan already chooses (`origin`, `upstream`, first listed).
- **When the tree is dirty:** the subject stays `pkg:generic/<directory>@0.0.0`. A forge purl at `0.0.0` would name a version the forge never had.
- **Download location:** with a commit, SPDX 2.3's `downloadLocation` and SPDX 3's `software_downloadLocation` are `git+<https url>@<commit>`, the VCS form SPDX 2.3 §7.7 defines. CycloneDX carries the commit in the purl and keeps its existing `vcs` reference.

**What is recorded** (new row C339 `waybill:source-checkout`, document scope) whenever the rule was consulted:
- `{"commit", "state": "clean"}` when the subject took the commit;
- `{"commit", "state": "modified", "differences": {kind: count}}` when it did not;
- `{"state": "unverified", "reason"}` when git could not answer: `git-not-found`, `refused` (spec 1530's dubious ownership), `timed-out`, `git-failed` or `no-commit`;
- `{"state": "operator"}` for `--repo`/`--git-ref`.

**Where it runs.** A command pass, `pass:repository-subject`, after the exclude-scope filter and before `pass:orphan-reasons`. Components are final there, so the pass can ask `select_root` whether the subject would be the placeholder. It writes a `DocumentFact`, `REPOSITORY_SUBJECT_DOC`, whose rows are C339. Every `select_root` caller reads it from the document facts: CycloneDX metadata, both SPDX documents and annotation sets, graph completeness, OpenVEX and the orphan pass. Passes that call `select_root` earlier (`pass:scope-seeds`, `pass:root-cpes`) pass none. For their uses (seeds, ecosystem roots, the `--root-cpe` refusal) a synthesized subject is the same as the placeholder.

**`--split`** documents drop the fact. Each has its own subject, and the repository is the whole document's.

**Alternatives rejected:**
- *A component emitted by a cataloger, picked by a ladder rung* (TheRock's precedent). The component would exist whether or not it was picked, and a picked project would leave it in the document as a second main module.
- *A cataloger computing the state on every scan:* 0.1–1.8 s on scans that never use it.
- *Emitting C339 on every scan of a checkout top:* it changes every corpus golden (the harness names its roots) and documents nothing the subject uses.

**Committed documents.** The corpus harness passes `--root-name` and `--root-version` on every target, so corpus subjects are operator overrides and do not change. Committed baselines change only for test trees built as git repositories whose subject would be the placeholder (listed by a task before any code). Their commit hashes depend on the clock unless the test fixes `GIT_AUTHOR_DATE`/`GIT_COMMITTER_DATE`, as `cataloger_inputs` and `document_facts` do; `common::git_fixture` gains the fixed dates.

## R3 — The root licence: exact body, or text

**Decision.** Spec 1713's classifier (`licence_files::text::classify`) gains one step between the Debian copyright file and the `LicenseRef`: an exact-body match against six known licences (Apache-2.0, MIT, BSD-2-Clause, BSD-3-Clause, ISC, MPL-2.0). The classifier is shared, so installed-tree licence files get the same step.

The rule (`licence_match.py`):
- **Normalisation:** lowercase; quote and dash variants made one character; `https://` read as `http://`; whitespace runs collapsed. The SPDX matching guidelines treat all of these as equal.
- **Body:** each licence runs from a fixed start phrase to a fixed end phrase, taken from the SPDX text. Its SHA-256 must equal the embedded hash (`licence_bodies.py`, `.txt`, SPDX license-list-data `v3.27.0`).
- **Before the body:** blank lines, copyright notices ("copyright", "(c)", "©", "all rights reserved") and one-line titles of at most 80 characters containing "licen".
- **After the body:** nothing, except Apache-2.0's "APPENDIX: How to apply".

Only hashes are embedded, no licence text, and they are reproducible from the pinned tag. The body hashes distinguish BSD-2 from BSD-3. Variable parts (BSD-3's named holder, an older Apache wording) are not matched: SPDX's templates allow them, an exact rule does not.

**Measured** on every root licence file of the 17 cached corpus repositories, caliptra-sw and caliptra-rtl (`licence_match.txt`):
- **Identified:** 15 files: Apache-2.0 ×11 (with or without the appendix), MIT ×3, BSD-3-Clause ×1.
- **Not identified:**
  - `aeson` (BSD-3 naming "the author … his contributors");
  - `cobra` (Apache text cut off before "END OF TERMS AND CONDITIONS");
  - `pants_backend_clojure` (an older Apache wording, "to the Licensor");
  - `security-advisories` (a CC0 dedication in prose);
  - ripgrep's `COPYING` (a two-line dual-licence note) and `UNLICENSE` (not among the six).

Each unidentified file is a `LicenseRef` carrying its text, the safe direction.

A first version of the probe dropped every line beginning "copyright" and deleted a line of the Apache text itself ("copyright notice that is included…"). Notices are therefore allowed only before the body.

**Attachment.** Root licence files are files at the scan root named `LICENSE*`, `LICENCE*` or `COPYING*`, ignoring ASCII case (spec 1713's names, without `NOTICE` and `copyright`).
- The `licence_files` cataloger already receives them (its walker dispatch counted 4 on caliptra-sw) and drops them: `placement` requires `share/doc/<name>/`. It now also returns them, classified, as an internal fact, `ROOT_FILES`. `read_all` puts that in the document facts as `ROOT_LICENCES_DOC` (no rows, parent only).
- `pass:repository-subject` attaches the licence. With one file, its identifier (or `LicenseRef` and text) becomes the subject's declared licence, with C263 `waybill:licence-files` naming it. With several, nothing is declared: there is no evidence whether they combine with AND or OR.
- C339's `licence-files` lists every file with its result.
- A subject that is a project keeps its own declared licence, and an operator-named subject gets none. C264 is unchanged: it records installed-tree files only, and root files were never in it.

**Committed documents:** no committed fixture holds a real licence text under `share/doc/` (searched), and corpus subjects are overrides, so the shared step changes none of them. Licence files of installed trees not in the repository (the ROCm SDK) may change from `LicenseRef` to an identifier; that is measured at implement.

**Alternatives rejected:**
- *The `spdx` crate's `text` feature:* every SPDX text in the binary, and still a matching rule to write.
- *SPDX's XML matching templates:* a template engine for six licences.
- *A separate root-only classifier:* two answers for one file.

## R4 — Files a pinned submodule tracks

**Decision.**
- **Listing:** for each gitlink whose directory is the top of a checkout, `git_submodule` runs `ls-tree -r -z --name-only --full-tree <pinned commit>` there, through its own hardened runner, which already allows `ls-tree`. That is the pinned commit's content, not the checkout's or the index's, so untracked build output inside the directory is never listed. A pin whose objects are missing gives no list, and the files stay as today.
- **The fact:** the lists travel as an internal document fact, `git_submodule::TRACKED_DOC` (no rows): submodule purl → root-relative paths.
- **Containment:** a new command pass, `pass:submodule-files`, after `pass:resolved-phase` (so file-tier components exist) and before `pass:ci-scope`. It sets `parent_purl` on every binary-file, archive or file-tier component that has no container yet and whose every path is listed by a submodule's pinned tree.
  - A component listed by two submodules is copied, one copy per further submodule (spec 1714's `contain_listed` rule, after spec 1536).
  - Nested submodules: a parent's tree lists the nested submodule as one gitlink entry, never its files, so only the innermost submodule's list holds them.
- **What is not contained:** package components (crates, Go modules) inside a submodule. They are projects with identities of their own, and spec 1973's owner index already treats the submodule as their owner for declared requirements.

**Measured** (`caliptra.md`): the two pinned trees list 5,158 paths, including all 38 binary files, the spreadsheet and the 11 scripts. Listing a 228k-entry tree took 0.31 s in spec 1530 (R4).

**Effects:** the CycloneDX emitter nests by `parent_purl`, and SPDX writes `CONTAINS`/`contains`. Reachability follows containment (spec 1541, `add_containment_edges`), so the 37 binary file components lose `unowned-binary`. Whether file-tier components nest is checked at implement on the CycloneDX builder and both SPDX writers.

**Committed documents:** the corpus target with submodules (haskell-language-server) has none checked out, so its golden does not change. Test trees with checked-out submodules (`document_facts`, `cataloger_inputs`) change only if a binary, archive or file-tier component sits inside one (listed by the same task).

## R5 — Office documents are not archives

**Decision.** `archive::detect::classify`, given `ArchiveKind::Zip`, opens the zip's central directory with the `zip` crate (0.6, already a direct dependency for jars). A document is not an archive candidate:
- **Office Open XML:** `[Content_Types].xml` and one of `word/document.xml`, `xl/workbook.xml`, `ppt/presentation.xml`;
- **OpenDocument:** a first entry named `mimetype`, stored uncompressed, whose content begins `application/vnd.oasis.opendocument.`.

A document gives no component and no C252 record. A zip the crate cannot read stays an archive, as today.

**Measured** (`office_probe.py`, `.txt`) on public and tool-made files:
- **Office Open XML:** caliptra's `Caliptra_TestPlan.xlsx`; Apache POI's `sample.docx`, `sample.pptx` and `SampleSS.xlsx`; a `.docx` made by macOS `textutil`.
- **OpenDocument:** POI's `SampleSS.ods` and a `textutil` `.odt`.
- **Controls:** Newtonsoft.Json 13.0.3 `.nupkg` and Project Gutenberg #84 `.epub`.

Findings:
- `[Content_Types].xml` is in the NuGet package too, and in caliptra's spreadsheet it is past the first 1 KiB (its first entry is `xl/comments1.xml`, and the central directory starts at byte 106,893). The magic-byte read cannot decide, and the central directory can.
- The OOXML rule matches the 5 Office files and neither control. The NuGet package has `_rels/`, `package/` and a `.nuspec`, and none of the main parts.
- The OpenDocument rule matches both ODF files. The EPUB's `mimetype` is `application/epub+zip`.

Today waybill makes all nine files archive components with C252 records (base binary, `docs-in` scan). The file tier lists archives by extension (`.zip`, `.jar` and similar), and Office extensions are not among them, so a recognised document is listed nowhere.

**Committed documents:** no committed fixture and no cached corpus tree holds an Office or OpenDocument file (searched), so none changes.

## R6 — A git crate's licence from cargo's checkout cache

**Decision.**
- **When:** on a `--path` scan, the cargo reader looks up each git-sourced lock entry (`LockSource::Git { url, commit }`) that has no licence in the host's cargo home: `$CARGO_HOME`, else `$HOME/.cargo` (`%USERPROFILE%\.cargo` on Windows).
- **Origin check, by commit identity:** a candidate is any `git/checkouts/*/<first 7 hex>*` directory. It counts only if `.cargo-ok` exists and `.git/HEAD` resolves to the full pinned commit, following one `ref:` through `.git/refs/…` or `.git/packed-refs`, read as files, with no git process.
  - A git commit names its whole tree, so a checkout at that commit holds exactly the pinned content, whatever repository it was fetched from. That settles the same-named-fork question without reproducing cargo's directory hash, which cargo changed in 1.85.
  - A checkout of another commit, of the fork or of upstream, fails the check.
- **The manifest:** the checkout's `Cargo.toml` whose `[package]` name and version are the lock entry's, found by a bounded walk (depth 6, not `.git` or `target`). Its licence is read by the cargo reader's own `resolve_cargo_declared_license`, which handles `license.workspace = true` against the checkout's workspace root.
- **The record:** the entry gains its declared licence and C340 `waybill:host-cache-facts` = `{"cache": "cargo-git-checkout", "fields": ["licenses"]}`. Constitution XII asks external data to carry its provenance; the host's cache is outside the scanned tree.
- **Not changed:** image scans (the host's cache is not the image's), a missing cache, a checkout failing the check, and a manifest declaring nothing.

**Measured** (`caliptra.md`):
- All 8 checkouts have `.git/HEAD` as `ref: refs/heads/<branch>` and loose refs naming the pinned commits, plus `.cargo-ok`.
- The `korran/ufmt` fork is cached as `ufmt-31be2446ebe43c2a/1d0743c/`. No upstream `ufmt` checkout is present on this host.
- 10 of the 19 crates declare a licence (cargo's own reading, `cargo metadata --no-deps --offline` in each checkout), 4 of them by workspace inheritance.

**Narrowed from #2023 (spec amended):**
- **Description:** not read. Components have no description field: C279 `waybill:description` is a property for supplement-provided text, not a native description. Giving components one is a cross-format change of its own, and goes to a follow-up issue.
- **Repository:** not read. The forks' manifests name their upstream (`sfackler/rust-openssl`, `japaric/ufmt`), while the lockfile fetched `clundin25/rust-openssl` and `korran/ufmt`. The purl's `vcs_url` already names the fetched repository (spec 1971).

**Test isolation:** no committed lockfile other than waybill's own has a git source, and no test scans waybill's root. Spec 1971's git-crate tests use `example.com` URLs that no cache holds. Tests that exercise this lookup set `CARGO_HOME` to a synthetic home for the waybill process they start.

## R7 — `ci-tools/` (#2051): documentation, no rule

**Measured** (`caliptra.md`):
- **Runtime from `ci-tools/` alone:** 136 cargo crates and 47 Go modules are pinned only by its lockfiles and are runtime; 42 more crates are shared with the root lockfile.
- **The workaround:** `--exclude-path ci-tools` gives 608 components instead of 810.
- **How common:** 1 of 18 cached corpus targets has a non-dot CI directory with manifests (measured at specify).

**Decision** (clarification): no rule. `docs/user-guide/cli-reference.md`'s `--exclude-path` section gains the case and these numbers.

## R8 — Go main modules at `v0.0.0-unknown`

**Measured:** caliptra-sw's 862 tags are release tags. None is a `<module dir>/vX.Y.Z` tag, the only kind that versions a nested Go module, so fetching them changes nothing.

**Decision:** no change, no issue. Go names such a module by a pseudo-version, which the milestone 053 ladder does not build; that is a separate feature if wanted.

## R9 — What changes where (prediction method)

- **Corpus goldens:** none predicted:
  - subjects are overrides (R2);
  - no Office files (R5);
  - no git crates (R6);
  - the one corpus tree with submodules has none checked out (R4).

  The final read-only corpus run confirms; no `regen_goldens` dispatch is expected.
- **Committed baselines:** a task before any code enumerates each suite that builds a git repository at its scan root. It records, per baseline, whether the subject is the placeholder and whether a checked-out submodule holds a file component. Prediction: subject, C339 and containment changes there only. After regeneration, `check.py` (adapted from spec 1976's) masks exactly those fields; controls are a non-subject change, a removed component and a changed licence.
