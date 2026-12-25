# Feature Specification: every checkout scan says what was scanned (#2073), and same-named projects keep both projects' evidence (#2150)

**Feature Branch**: `2010-checkout-and-same-names`
**Created**: 2026-12-25
**Status**: Draft
**Input**: Feature work, item 2 (the maintainer, 2026-12-25): #2150 and #2073.

## Measured on the base (`main` at `8337db7`)

`measurements/probe.py <waybill> <dir>`: 11 synthetic trees, scanned `--offline` (`base.txt`).

**#2073:**
- **A package subject:** a clean checkout whose subject is a package (`pkg-subject-clean`, `pkg-subject-dynamic`) has no C339 `waybill:source-checkout`. Its only `vcs` reference is the `repo:` identifier's URL, with no revision, and SPDX's root download location is `NOASSERTION`. The commit scanned is nowhere in the document. A modified checkout (`pkg-subject-modified`) records nothing either.
- **The repository subject (`repo-subject-clean`):** C339, a package URL naming the commit, and a download location `git+<url>@<commit>`.
- **The cause:** `repository::decide` reads the checkout only when the subject would otherwise be the placeholder, and not at all with a root override (`--root-name`).

**#2150:** two projects with one package URL at `x/app` and `y/app`.

| Reader | `source-files` | What else is lost |
|---|---|---|
| npm | `x/app` | nothing else; both projects' dependencies are kept |
| gem | `x/app` | nothing else; both Gemfiles' declarations are in C341 |
| cargo | `x/app` | `y/app`'s lockless declaration, missing from C341 |
| go | `x/app/go.mod` | `y/app`'s requirement: its module is emitted, and nothing depends on it |
| pip | `x/app`, `y/app` | nothing |
| maven | `x/app`, `y/app` | nothing |

The losses are in each reader, not the deduplicator, which unions `source_file_paths` (a read of the code, `classify.md`):
- npm folds the second main module into the first without its path;
- gem's and cargo's main-module dedups drop it (cargo's second manifest takes the lock-entry augment branch);
- Go's main-module insert drops it.

## Clarifications

### Session 2026-12-25 (with the maintainer)

- Q: same-named projects → A: one component per package URL, with both directories in `source-files` and both projects' evidence kept.
- Q: a version the manifest leaves to the build (`dynamic`) → A: it stays `0.0.0-unknown`.
- From #2073, as filed:
  - every `--path` scan of a checkout writes C339, whatever the subject;
  - a clean checkout's subject carries the commit natively: a CycloneDX `vcs` reference that names the revision, and SPDX's download location.

### Decided by default (agent), for review in the PR

- **D1, C339 with a root override:** an operator-named subject (`--root-name`) is still a scan of that checkout, so C339 is written. C339's `licence-files` stays limited to where the repository rule would make the subject (the placeholder case). Elsewhere the subject's licence is its own.
- **D2, the native form:**
  - CycloneDX gets a `vcs` external reference `git+<url>@<commit>`, commented "the commit scanned". That is the form TheRock's submodules (spec 1705) and git crates (spec 1971) already use;
  - SPDX 2.3 and SPDX 3 get the same string as the root's download location;
  - it is written only for a clean checkout with a remote, with the remote's credentials removed, and only where the root has no download location of its own;
  - the `repo:` identifier's reference stays beside it.
- **D3, the repository subject is unchanged:** its package URL already names the commit, so it gets no second `vcs` reference.
- **D4, the fold:** the second project's manifest paths and dependencies join the first's. Its annotations do not: the first's stay, as before. For cargo, a second `Cargo.toml` no lock governs also records its declarations as C341 `cargo-lock-absent`, as the first does. A second manifest is told from a lock entry it augments by the package URLs earlier manifests made, not by the `main-module` role, which a lock entry can carry too (`dependency_claims/cargo-lock-outside`).
- **D5, the cost:** the checkout is now read on every checkout scan, where before only placeholder-subject scans read it. Reading it hashes the tree's files. Measured on this branch, median of 3, from waybill's own `source checkout` log line:
  - `python-pytorch`: 0.90 s, 21,622 files;
  - `go-kubernetes`: 1.42 s, 31,295 files;
  - `ruby-rails`: 0.22 s, 4,854 files.

  The whole scans took 5–7 s, 21–22 s and 1–2 s in one earlier quality run, a single run each, so scale only (`measurements/cost.md`).

## Requirements

- **FR-001**: A `--path` scan whose root is a checkout's top level MUST write C339, with or without a root override.
- **FR-002**: For a clean checkout with a remote, a subject that is not the repository MUST carry `git+<url>@<commit>` as a CycloneDX `vcs` reference and as SPDX 2.3's and SPDX 3's root download location. The URL MUST carry no credentials.
- **FR-003**: A modified or unverified checkout MUST NOT name a commit natively.
- **FR-004**: Two projects with one package URL MUST be one component whose `source-files` lists both projects' paths, and whose dependencies and C341 declarations include both projects', for npm, gem, cargo and go. pip and maven MUST be unchanged.
- **FR-005**: A `dynamic` version MUST stay `0.0.0-unknown`.
- **FR-006**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree behaves as FR-001 to FR-005 say (`measurements/after.md`). The not-a-checkout tree, the repository subject and the pip and maven trees are unchanged.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each decision point fails a test when removed.

## Out of scope

- What `0.0.0-unknown` means, for any reader.
- The `repo:` identifier.
- Making the checkout read cheaper.
