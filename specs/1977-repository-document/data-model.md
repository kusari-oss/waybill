# Data model: A repository scan's document says what the repository is, under what licence, and who owns each file

Nothing here persists beyond the emitted documents. Everything is in process for one scan.

## Checkout state (`scan_fs/repository`, new)

`CheckoutState`, read once by `pass:repository-subject` when the subject would otherwise be the placeholder:

| Variant | Fields | Meaning |
|---|---|---|
| `Clean` | `commit: String` (40 or 64 hex) | the working tree equals HEAD (research R1) |
| `Modified` | `commit`, `differences: BTreeMap<Difference, usize>` | it does not |
| `NotVerified` | `reason: NotVerified` | git could not answer |

`Difference` is a closed enum:

| Variant | Wire value |
|---|---|
| `Modified` | `modified` |
| `Deleted` | `deleted` |
| `ModeChanged` | `mode-changed` |
| `TypeChanged` | `type-changed` |
| `SymlinkChanged` | `symlink-changed` |
| `Untracked` | `untracked` |
| `SubmoduleCommit` | `submodule-commit` |

Each difference inside a submodule counts under its own kind.

`NotVerified` is a closed enum:

| Variant | Wire value | When |
|---|---|---|
| `GitNotFound` | `git-not-found` | `git` did not start |
| `Refused` | `refused` | git: "detected dubious ownership" (spec 1530) |
| `TimedOut` | `timed-out` | a call ran past its budget |
| `GitFailed` | `git-failed` | any other non-zero exit |
| `NoCommit` | `no-commit` | the repository has no commits |
| `NotTopLevel` | (not recorded) | the scan root is not the repository's top: the rule does not apply |

## Repository subject (`generate/root_selector`, new)

`RepositorySubject`:

| Field | Type | From |
|---|---|---|
| `purl` | `Purl` | `git_submodule::identity(url, None, root, commit)` (research R2) |
| `name` | `String` | the identity's name |
| `version` | `String` | the commit, or `--git-ref` |
| `download_location` | `Option<String>` | `git+<https url>@<commit>` when the URL is a forge or `https` URL |
| `licences` | `Vec<SpdxExpression>` | the one root licence file's result (R3) |
| `licence_file` | `Option<String>` | its root-relative path, for C263 |
| `licence_text` | `Option<(String, String)>` | `(LicenseRef id, text)` when the file was not identified |

`ResolvedRootSubject::Repository(Box<RepositorySubject>)` is the new subject. `RootSelectionHeuristic::RepositoryCheckout` gives wire name `repository-checkout` and confidence 0.90. `select_root` gains a parameter, `repository: Option<&RepositorySubject>`, and returns `Repository` exactly where it would otherwise return `SyntheticPlaceholder` on a `Path` scan.

## Repository fact (`REPOSITORY_SUBJECT_DOC`, new `DocumentFact`)

`RepositoryRecord { subject: Option<RepositorySubject>, record: SourceCheckout }`:
- **Inserted by** `pass:repository-subject`.
- **Across archives:** `ParentOnly`.
- **In split documents:** removed by `--split`'s document builder.
- **Rows:** C339.

## Root licence files (`licence_files::ROOT_FILES` fact, then `ROOT_LICENCES_DOC`, new, no rows)

`Vec<RootLicenceFile { path: String, licence: FileLicence }>`:
- **What:** files directly under the scan root named `LICENSE*`, `LICENCE*` or `COPYING*`, ignoring ASCII case, classified by `text::classify`, sorted by path.
- **Not included:** OS-claimed files, as for spec 1713.

`FileLicence` (existing) has `Stated(Vec<SpdxExpression>)`, `Text { reference, text }` and `Unread(Unread)`. `Stated` now also comes from an exact body (R3).

## Known licence bodies (`licence_files::known`, new)

`KNOWN: [(id, start phrase, end phrase, sha256 hex)]`, six rows (`measurements/licence_bodies.txt`), plus Apache-2.0's allowed suffix ("appendix: how to apply"). `identify(text) -> Option<SpdxExpression>`.

## Submodule tracked files (`git_submodule::TRACKED_DOC`, new `DocumentFact`, no rows)

`Vec<TrackedSubmodule { purl: String, dir: String, paths: BTreeSet<String> }>`:
- **Contents:** one per gitlink whose directory is a checkout and whose pinned tree could be listed. `dir` and `paths` are root-relative and `/`-separated.
- **Across archives:** `ParentOnly`.

## Containment (existing field)

`ResolvedComponent.parent_purl` is set by `pass:submodule-files` to the submodule's purl, with one copy per further submodule. Candidates are those with no `parent_purl` and one of:
- a binary-file purl (`?file-sha256=`);
- an archive (`BinaryRole::Archive`);
- a file-tier component (`pkg:generic/file-tier?content-sha256=`).

## Git crate licence (cargo reader, new)

`git_checkout::licence_for(name, version, commit, cargo_home) -> Option<CheckoutLicence>`, with `CheckoutLicence { licences: Vec<SpdxExpression> }`. The lookup is memoised per `(commit, name, version)` for one scan.

Checkouts are found by `checkouts_at(cargo_home, commit) -> Vec<PathBuf>`: the `git/checkouts/*/<prefix>*` directories whose `.cargo-ok` exists and whose `HEAD` resolves (`resolve_head`) to `commit`.

## Records (document output)

| Row | Key | Scope | Value |
|---|---|---|---|
| C339 (new) | `waybill:source-checkout` | document | `contracts/repository-subject.md` |
| C340 (new) | `waybill:host-cache-facts` | component | `{"cache": "cargo-git-checkout", "fields": ["licenses"]}` |
| C263 (existing) | `waybill:licence-files` | component | now also on the repository subject, `["LICENSE"]` |
| C69 (existing, new value) | `waybill:root-selection-heuristic` | document | `{"heuristic": "repository-checkout", "confidence": 0.9}` |
