# Close-out (T036, 2026-12-21)

## Corpus goldens (run 50858631460, `regen_goldens`, scanned `eb3b97160`)

- **What it regenerated:** 88 golden files. 82 are byte-identical to the committed ones, the six targets this machine could not scan included.
- **What differs:** the six predicted files, maven-guice and go-opentelemetry in three formats each. They are committed here.
- **maven-guice:** byte-identical to the local diff's head.
- **go-opentelemetry:** differs from the local run, as Go goldens do between macOS and Linux CI (264 orphans on CI, 1 here). Against the committed golden, only `codespell`'s claim and C105's `transitive-edges-unresolvable: pypi` change.
- **Whole-document check against the committed goldens** (`check.compare_masked`, nothing masked): every file `ok`, with claim notes (30 maven-guice, 1 go-opentelemetry) and C105 only.
- **The corpus tests:** 45 passed, 0 failed.

## Success criteria, against the diff and the measurements

| SC | Evidence |
|---|---|
| SC-001 | `after.md` probes: every unread row `complete` → `unknown` with C104 `partial`; every control unchanged |
| SC-002 | `corpus-local.md` and the regeneration above: maven-guice's 30 `pom.xml` leaves and go-opentelemetry's `codespell`; maven-guice's in-tree modules and python-flask unchanged. Also predicted after T029: `bazel` named |
| SC-003 | `after.md`: guava `complete` with 6 edges online, `unknown` offline |
| SC-004 | `after.md`; `us2_*` tests; swift's C104 is `unknown`, per spec 1981's rule when a document has no components (spec updated) |
| SC-005 | `after.md`; `spec1986_*bom*` tests (offline, 404, failure, parent precedence) |
| SC-006 | `after.md`; `spec1986_hashes_*` tests (flag on and off, tree repository, mixed roots, all three formats, no host path) |
| SC-007 | `baselines.md` (87 files, 0 unpredicted), `corpus-local.md`, `nightly.md`. Three quality-corpus rows were not predicted; each is explained from its documents, and one of them led to a fix (ruby-rails' gemspecs, `eb3b97160`) |

## Tasks

Each ticked task was checked against the diff. T001–T036 are done; T037 is the final read-only corpus run, after this commit.
