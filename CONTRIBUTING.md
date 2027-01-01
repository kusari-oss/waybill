# Contributing to waybill

Thanks for your interest in contributing! waybill is pre-1.0 alpha; we
encourage a quick discussion on non-trivial changes before you open a
PR so we can align on direction.

## Workflow overview (the speckit lifecycle)

For non-trivial changes (new features, behavior changes, large
refactors, ecosystem additions), waybill uses the spec-kit lifecycle:

1. `/speckit.specify` — write the feature spec (what + why)
2. `/speckit.clarify` (optional) — resolve open questions
3. `/speckit.plan` — produce `research.md`, `data-model.md`, `contracts/`
4. `/speckit.tasks` — break work into a checklist
5. `/speckit.analyze` (optional) — cross-check spec ↔ plan ↔ tasks
6. `/speckit.implement` — execute the task list

Each milestone lives at `specs/<NNN>-<short-name>/`. See an existing one
(e.g., [`specs/092-fix-maven-version-extract/`](specs/092-fix-maven-version-extract/))
for a complete example.

Per-skill references are under `.claude/skills/speckit-*/SKILL.md`.

**Small drive-by fixes** (typo corrections, single-line bug fixes,
doc tweaks) skip the lifecycle — just open a PR.

## SBOM quality corpus (milestone 770)

`xtask quality` scans a corpus of pinned public repositories with
`waybill --offline` and gates on hand-authored per-repo ranges. It runs
nightly via `.github/workflows/quality-corpus.yml` and on demand.

```bash
cargo build --release -p waybill --bin waybill
go install github.com/interlynk-io/sbomqs/v2@v2.0.6   # the pinned scorer
cargo run -p xtask --release -- quality               # full corpus
cargo run -p xtask --release -- quality --filter 'gradle-*'
```

The corpus lives at `xtask/corpus/quality-corpus.toml`. Adding a repository
is a configuration-only change; each target records its observed values as
comments so bounds can be authored against real numbers. A target with no
`[targets.expect]` bounds is observed but can never fail the run, so the
corpus can grow before anyone commits to a range.

Full walkthrough: [`specs/770-sbom-quality-corpus/quickstart.md`](specs/770-sbom-quality-corpus/quickstart.md).

## Local development setup

```bash
git clone https://github.com/kusari-sandbox/waybill.git
cd waybill
cargo build --release
```

The `sbom`, `policy`, `attestation`, and related subcommands build
under the **stable** toolchain. The eBPF-based `trace` subcommands
additionally need nightly + bpf-linker — see
[`docs/user-guide/installation.md`](docs/user-guide/installation.md)
for the full setup, including the `waybill-dev` container and Lima VM
options for macOS.

Test fixtures live in a sibling repo (`kusari-sandbox/waybill-test-fixtures`)
and are cloned automatically by `build.rs` on first build into a
per-host cache at `~/.cache/waybill/fixtures/<pinned-sha>/`. The
pinned SHA lives in `tests/fixtures.rev`.

## Pre-PR gate (MANDATORY)

Before opening any PR, **both** of these MUST exit clean:

```bash
./scripts/pre-pr.sh
```

This single script runs, in order:

1. `python3 scripts/check-homoglyphs.py` — no confusable characters.
2. `bash scripts/check-walker-audit.sh` — the walker allow-list is current
   (see [Walker-audit CI gate](#walker-audit-ci-gate) below).
3. `python3 -I -B scripts/check-held-temp-paths.py` — no held temporary
   paths.
4. `python3 -I -B scripts/check-test-hygiene.py` — no new repeat loop,
   host path or silent environment skip in a test (spec 2022; exceptions
   in `waybill-cli/tests/test-hygiene.allowlist`, each with its reason).
5. `cargo clippy --workspace --all-targets -- -D warnings` — zero
   clippy warnings (warnings become errors).
6. `cargo clippy -p waybill --no-default-features -- -D warnings` — the
   build without default features (no registry pull) compiles, with zero
   warnings (#2265).
7. `cargo nextest run --workspace --no-fail-fast --color never` — the
   `Summary` line names no failure.
8. `cargo test --workspace --doc` — every doctest suite reports
   `0 failed`.

One exception: `make verify-local` runs steps 1 to 4 itself before it calls
the script. It passes `WAYBILL_PREPR_STATIC_CHECKED`, a fingerprint of the
tree they passed on (`scripts/verify/tree-fingerprint.sh`). The script skips
them only while the tree still has that fingerprint, and its log says
`not run again`. Run any other way, it runs all eight.

These are what CI's Linux lane enforces. The macOS test parts run step 7 as
`--lib --test '*'`, all but the waybill binary's unit tests (spec 2024), and
the Windows lane runs clippy and `scan_windows_smoke`. Running the script
locally first saves a CI round-trip.

**Read the script's own exit status, and a positive signal in its
output.** A shell pipeline reports its *last* command's status, so
`./scripts/pre-pr.sh | grep ...` tells you about `grep`. Redirect and
check `$?`:

```bash
./scripts/pre-pr.sh > /tmp/prepr.log 2>&1; echo "EXIT=$?"
```

Then look for `>>> all pre-PR checks passed.` and the per-target
`test result: ok. N passed; 0 failed` lines. The absence of the word
FAILED proves nothing: a run that died in clippy before compiling a
single test also contains no failures, and its summary reads
`targets= passed= failed=` — which looks like a formatting quirk rather
than the alarm it is. The general form: **a check that did not run looks
identical to a check that passed.**

`--no-fail-fast` is load-bearing. Without it cargo stops after the first
failing test *binary*, so a clean-looking tail can hide failures in the
targets that never ran.

For PRs that touch SBOM emission or output formats, also opt-in to the
SPDX-3 conformance validator:

```bash
WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 ./scripts/pre-pr.sh
```

This requires the JPEWdev `spdx3-validate` Python package pinned in
`.venv/spdx3-validate/`. If the validator isn't installed locally,
the gate skips silently — but CI runs it strictly on release branches,
so test locally before a release PR.

## Review + merge (`review-gate`)

`main` requires four checks — `ci-ok`, `realistic-ok`, `bpf-linker pin
consistency` and `review-gate`. The first three are the ones your own work
has to satisfy. On a pull request that changes only documentation and spec
records (Markdown outside the crates, examples and test trees, and anything
under `docs/` or `specs/`; `scripts/changed-code.sh`), `ci-ok` skips the
macOS, Windows and keyless lanes and needs only Linux's lint and tests, which
include the tests that read the docs. Every lane still runs on `main`. `review-gate` passes only when a maintainer has reviewed
the pull request and signed an approval of its exact content with a
hardware-held key. The approval is published in the repository's own refs
and verified from there, so it needs no secrets and behaves the same for
pull requests from forks.

**Contributors need nothing for it.** No commit signing, no tooling, no
account setup — an ordinary pull request is enough. Until a maintainer
approves, the check sits red with:

```
review-gate — not approved: gittuf's log has no entry for pr/<N>
```

That is the gate working, not a problem with your branch, and there is
nothing for you to fix. Make sure the other checks are green and say so
in the PR; a maintainer takes it from there.

Two consequences worth knowing:

- **Pushing after approval invalidates it.** The approval covers one exact
  tree. New commits — including a merge of `main` — mean it is reviewed
  again, so get the branch into its final shape before asking.
- **The branch must be current with `main`.** An approval of a tree that
  `main` has since moved past would not be an approval of what lands, so
  the gate asks you to merge `main` in and push first.

Maintainers merge with the control plane's merge command, which records
the new `main` in the repository's log. The GitHub merge button is not
used.

See [`GOVERNANCE.md`](GOVERNANCE.md#how-a-change-merges) for the policy
this implements.

## Walker-audit CI gate

If your PR adds code under `waybill-cli/src/scan_fs/`, or under the `src/` of
any other crate of the program (`waybill-catalog`, `waybill-os-packages` and
every crate spec 2025 adds, not `waybill-common` or `waybill-ebpf`), read this section
**before** writing the new filesystem-walking logic. The walker-audit gate
fails fast (under one second) when an unauthorized `fn walk_*` shows up
outside the shared helper or the documented exception list.

### What the gate enforces

The post-milestone-114 invariant is that every ecosystem-discovery
filesystem walker in the scan's code (`waybill-cli/src/scan_fs/` and every
other program crate's `src/`) goes through the shared
`waybill_catalog::walk::safe_walk` helper (`scan_fs::walk::safe_walk`). Hand-rolled `read_dir`
recursion bypasses the canonicalize-keyed visited-set + depth-bound +
exclusion-set + skip-debug-log machinery that lives in one place for
auditability.

The CI step (in `.github/workflows/ci.yml`'s `Lint (linux-x86_64)`
job, between `actions/checkout` and `Install stable Rust`) runs, over
`waybill-cli/src/scan_fs/` and every other program crate's `src/` (`$SEARCH`
in the script):

```bash
grep -rEn --include='*.rs' 'fn walk[_(]' $SEARCH \
  | LC_ALL=C sort -u
```

and `diff`s the result against the committed allow-list at
`waybill-cli/src/scan_fs/walk.audit-allowlist.txt`. Either-direction
drift (new walker without an allow-list entry, OR stale entry pointing
at deleted code) fails the build.

The check lives in `scripts/check-walker-audit.sh`. CI calls it, and so does
`./scripts/pre-pr.sh`, so a local pre-PR run catches it before CI does. To run
it alone: `bash scripts/check-walker-audit.sh`.

### What to do when your PR turns red on `Walker-audit allow-list check`

The CI log shows you a unified-diff hunk. Two paths from there:

**Scenario A — you added a walker by accident.** You wrote a one-off
`read_dir` recursion when `safe_walk` would have worked. Refactor the
new code to call `safe_walk`:

```rust
use crate::scan_fs::walk::{safe_walk, WalkConfig};

let cfg = WalkConfig {
    max_depth: 6,
    should_skip: &|p, _| {
        // your skip predicate
        false
    },
    exclude_set,
};
safe_walk(rootfs, &cfg, |path| {
    // your per-path visit logic
});
```

See `waybill-catalog/src/walk.rs`'s module-level comment block for
the full API + the documented exceptions that already exist. The
five-minute walkthrough in
[`specs/114-safe-walk-migration/quickstart.md`](specs/114-safe-walk-migration/quickstart.md)
covers `max_depth` / `should_skip` / callback shape choices.

**Scenario B — your function name starts with `walk_` but doesn't
walk the filesystem.** Common false-positive class: in-memory
iterators (`walk_nested_archives_in_bytes` iterates ZIP entries
parsed from a `Vec<u8>`), tree-page walkers (`walk_schema_page`
walks SQLite B-tree pages), or `#[test]` functions whose name
shares the prefix of the unit under test. The grep gate can't
distinguish these from real filesystem walkers — it's a literal
`fn walk[_(]` match.

Opt out at the function definition site with a sigil comment on
the line IMMEDIATELY above the `fn` signature:

```rust
// walker-audit: false-positive — iterates in-memory zip entries, no filesystem traversal
fn walk_nested_archives_in_bytes(...) { ... }
```

The text after `// walker-audit:` is free-form developer audit
trail (kept short — one phrase explaining what the function does
instead of walking the filesystem). The CI gate's pre-filter
drops any match whose preceding line carries the
`// walker-audit:` sigil before the allow-list diff runs, so the
allow-list file stays minimal and only documents the genuine
filesystem-walking exceptions.

**Don't reach for the allow-list here**: an entry in
`walk.audit-allowlist.txt` says "this fn is a real walker we
accept"; a sigil says "this fn isn't a walker at all". The two
are different audit categories. Issue #378 (the milestone-133
follow-on) introduced the sigil escape hatch precisely so the
allow-list can shrink to only the real walkers.

**Scenario C — your walker legitimately can't fit `safe_walk`.** Rare,
but possible (per-descent stateful pruning, parent-name-aware recursion,
…). In the SAME PR, do two edits:

1. Append the new grep-output line to
   `waybill-cli/src/scan_fs/walk.audit-allowlist.txt`, sorted with
   `LC_ALL=C sort -u`. The easiest path is to regenerate the whole
   file:
   ```bash
   SEARCH="waybill-cli/src/scan_fs/"
   for d in waybill-*/; do
     if [ "$d" = waybill-cli/ ] || [ "$d" = waybill-common/ ] || [ "$d" = waybill-ebpf/ ]; then continue; fi
     if [ -d "${d}src" ]; then SEARCH="$SEARCH ${d}src/"; fi
   done
   grep -rEn --include='*.rs' 'fn walk[_(]' $SEARCH \
     | sed 's/^\([^:]*\):[0-9]*:/\1:/' \
     | LC_ALL=C sort -u \
     > waybill-cli/src/scan_fs/walk.audit-allowlist.txt
   ```
   (The `sed` step strips the absolute line-number column so position
   drift from unrelated code insertions doesn't perturb the allow-list.
   Milestone 117 / issue #347.)
   `git diff` should show **exactly one** added line. More than one
   means either upstream drift (rebase first) or you added more than
   one walker.
2. Add a one-sentence reason in the comment block at the top of
   `waybill-catalog/src/walk.rs`'s "Documented known exceptions"
   subsection naming the new walker + why it can't delegate.

The gate enforces step 1 mechanically; step 2 is reviewer-policed. The
reviewer will see both the allow-list change AND the code change in
one diff and evaluate the new exception's justification at the same
time as the code change.

### When NOT to interact with the gate

- Refactoring inside an existing walker file (renames, helper
  extractions): as long as no NEW `fn walk_*` appears, the gate
  stays quiet.
- Adding a function named `fn walker_*` or `fn walking_*`: the regex
  `'fn walk[_(]'` only matches `fn walk_` or `fn walk(` exactly; longer
  prefixes don't match.
- Working in `waybill-common/` or `waybill-ebpf/`, or in `waybill-cli/src/`
  outside `scan_fs/`: the gate searches `waybill-cli/src/scan_fs/` and every
  other program crate's `src/` only.

### Why this is a CI gate and not a clippy lint

The gate is a single-line POSIX shell pipeline that runs in <500 ms on
the existing Linux CI runner. A clippy lint would be more "Rusty" but
would also require a Cargo build to fail. The shell gate fails before
any toolchain is installed, short-circuiting clippy + `cargo test` on
the way to maintainer review. The flat-text allow-list is human-
editable in any editor without schema knowledge.

For the design rationale, see
[`docs/architecture/scanning.md` § "Shared-walker reader registry"](docs/architecture/scanning.md).

### Performance benchmarks (opt-in)

**Authoring a perf-focused waybill spec?** Read
[`docs/development/perf-methodology.md`](docs/development/perf-methodology.md)
first. It codifies the per-phase-tracing decomposition every perf
spec's Motivation section MUST cite before invoking `/speckit.specify`
— codified after milestone 772 hit the "wrong bottleneck" case
(spec+plan+implementation targeted a subsystem that turned out to be
0.3% of the observed cost). Skipping the decomposition step wastes
hours of spec-authoring effort; running it takes 5 minutes.

Wall-clock perf benchmarks (`triple_format_perf.rs`, `dual_format_perf.rs`)
do NOT run in the default pre-PR gate or in the per-PR CI lanes — they
inherit shared-CI-runner thermal/scheduler noise that false-fails
intermittently on macOS-latest at ~14–22% measured-reduction vs the
25% gate. Blocking PR merges on those flakes hurts more than the perf
signal helps (see [`specs/094-deflake-perf-tests/`](specs/094-deflake-perf-tests/)
for the architectural rationale).

Instead, [`.github/workflows/perf.yml`](.github/workflows/perf.yml) runs
them:

- **Daily at 06:00 UTC on `main`** — catches background regressions
  within ~24h.
- **On manual `workflow_dispatch`** — `gh workflow run perf.yml`.
- **On PRs labeled `perf`** — opt-in for PRs that touch the scan
  pipeline, output dispatch, or per-format emission.

The perf lane uses `nick-fields/retry@v3` with 3 attempts per test to
absorb runner-noise spikes. It is NOT required for PR merge.

To run perf benchmarks locally:

```bash
cargo test --workspace -- --ignored --test-threads=1
```

`./scripts/pre-pr.sh` and the default `cargo test --workspace`
skip `#[ignore]`'d tests automatically, matching CI default-lane
behavior.

A deterministic structural-correctness sibling test
([`waybill-cli/tests/triple_format_structural.rs`](waybill-cli/tests/triple_format_structural.rs))
DOES run in the default lane. It catches single-pass dispatch
regressions binary pass/fail via stderr log-line counting of the
existing `"scan starting"` info-line, plus triple-vs-sequential output
byte-equivalence — no wall-clock semantics, no thresholds, no
flakiness.

### Expected-value artifacts (goldens + baselines)

Two artifacts in this repo record an expected value that a gate then
compares against. Both are generated, not written, and both have burned
days of debugging when generated in the wrong place:

- **Public-corpus goldens** —
  [`docs/development/refreshing-corpus-goldens.md`](docs/development/refreshing-corpus-goldens.md)
- **Performance baseline** —
  [`docs/perf/refreshing-the-baseline.md`](docs/perf/refreshing-the-baseline.md)

Read the relevant one **before** regenerating. The short version for
both: generate through CI, never locally, because the content depends on
the host. The long version is why that rule keeps getting broken anyway
— see #818 (nine days of failures from a macOS-recorded baseline) and
#832 (three nights, two wrong diagnoses, an LFS-dependent fixture).

Refreshing a golden without reading every diff is how a regression
becomes the expected output. If a target is failing for a reason other
than accumulated drift, regenerating its golden encodes the fault
permanently.

## Project principles + where to find them

The canonical source-of-truth for project principles is
[`.specify/memory/constitution.md`](.specify/memory/constitution.md).
Twelve principles to be aware of:

- **I. Pure Rust, Statically Linked** — waybill authors no C
  anywhere; `aya` provides the eBPF stack. A third-party crate that
  vendors and compiles C is allowed only when no viable pure-Rust
  equivalent exists and it links statically — say in the PR what you
  evaluated and rejected. Released binaries must not pick up a
  dynamic dependency on a host C library.
- **II. eBPF-Only Observation** — eBPF tracing is the trust-rooted
  dependency-discovery path; external sources (lockfiles, registries)
  only ENRICH what was observed.
- **III. Fail Closed** — never gap-fill with heuristics when the
  trace loses data; exit non-zero and surface the gap.
- **IV. Type-Driven Correctness** — newtype wrappers for PURL,
  hashes, license expressions; no `.unwrap()` in production code
  (use `anyhow` / `thiserror`).
- **V. Specification Compliance** — CycloneDX 1.6 + SPDX 2.3 +
  SPDX 3.x conformance is non-negotiable. **Standards-native fields
  take precedence over `waybill:*` properties** — every new
  `waybill:*` field MUST first audit each target format for an
  existing native construct.
- **VI. Crates by Responsibility** — crates split by responsibility,
  in layers from the command line down to `waybill-common`'s shared
  vocabulary; dependencies point down only, and
  `crate_layers::every_dependency_points_down` enforces it. Each
  ecosystem is a module of its family's crate; a family may be one
  ecosystem, and a crate grown too large splits further. The map is
  [`docs/architecture/crates.md`](docs/architecture/crates.md).
- **VII. Test Isolation** — privilege-dependent tests (eBPF) gated
  behind CAP_BPF; unprivileged unit tests run in CI without privileges
  (all of them on Linux).
- **VIII. Completeness** — minimize false negatives; every observed
  fetch must appear in the SBOM.
- **IX. Accuracy** — minimize false positives; flag low-confidence
  matches via spec-native confidence/evidence fields.
- **X. Transparency** — surface every limitation (overflow events,
  inferred edges, heuristic matches) via spec-native mechanisms.
- **XI. Enrichment** — license, VEX, supplier metadata when
  available; never block SBOM emission on unavailable enrichment.
- **XII. External Data Source Enrichment** — lockfiles / registries /
  hash databases MAY enrich observed components but MUST NOT
  introduce components the eBPF trace didn't observe.

If your change touches any principle, link to it from your PR
description and explain how the change preserves the principle. The
mandatory pre-PR template (`.github/pull_request_template.md`) has
a checkbox for this.

## Pull request etiquette

- Open one PR per logical change. The PR title should match the
  format `<type>(<scope>): <subject>` (e.g., `fix(092): Maven pom.xml
  version-extraction`).
- Include a `## Test plan` section in the PR description with the
  commands you ran locally.
- Run `./scripts/pre-pr.sh` clean before requesting review.
- If an AI assistant helped write a commit, end it with an
  `Assisted-by:` trailer in the [Linux kernel's
  form](https://docs.kernel.org/process/coding-assistants.html#attribution):
  `Assisted-by: AGENT_NAME:MODEL_VERSION [TOOL1] [TOOL2]` — for example
  `Assisted-by: Claude:claude-opus-5-5`. Not `Co-Authored-By:`: authorship
  carries copyright and responsibility, which a model cannot hold. Earlier
  commits used `Co-Authored-By:` and are left as they are (#787).
- For changes that regenerate byte-identity goldens, mention the
  expected diff symmetry in the PR description. Goldens state a
  placeholder for waybill's own version (spec 1691), so a version bump
  changes none of them. Use `./scripts/regen-goldens.sh` to
  refresh every golden in one pass — it runs the workspace test
  suite under all three `WAYBILL_UPDATE_*` env vars at once, which
  covers per-test pinned goldens outside the three main regression
  targets. Narrowing cargo to the `cdx_regression::`,
  `spdx_regression::` and `spdx3_regression::` tests silently skips those.

## Reporting issues + security

- Bugs / feature requests: use the structured templates at
  https://github.com/kusari-sandbox/waybill/issues/new/choose.
- Vulnerabilities: see [`SECURITY.md`](SECURITY.md) — do **not**
  open a public issue.

## License

By contributing, you agree your contributions are licensed under
Apache-2.0 (the project's license — see [`LICENSE`](LICENSE)).

## Key code landmarks

### Maven (most complex)
- `waybill-jvm/src/maven.rs`
  - `parse_pom_xml` — XML traversal; captures self/parent coords, properties, dependencies, dependencyManagement
  - `EffectivePom`, `build_effective_pom` — parent-chain walker with memo + cycle guard
  - `resolve_dep_version`, `resolve_dep_group` — use effective POM for placeholder resolution
  - `bfs_transitive_poms` — BFS over M2 cache driven from direct-dep seeds
  - `walk_jar_maven_meta` — JAR-embedded pom walker
  - `MavenRepoCache::discover` — probes `$HOME/.m2`, `<rootfs>/root/.m2`, etc.

### deps.dev enrichment
- `waybill-cli/src/enrich/deps_dev_client.rs` — HTTP client; `get_dependency_graph` hits `:dependencies` endpoint
- `waybill-cli/src/enrich/deps_dev_system.rs` — PURL-ecosystem→system mapping + Maven-aware `deps_dev_package_name`
- `waybill-cli/src/enrich/deps_dev_graph.rs` — post-scan enricher; substitutes local versions, tags declared-not-cached
- `waybill-cli/src/enrich/depsdev_source.rs` — existing license enricher (now using the Maven-aware name format)

### Go
- `waybill-go/src/golang/`
  - `GoModCache::discover` — cache-root discovery for source scans
  - `build_entries_from_go_module` + `cache_lookup_depends` — walks `<cache>/@v/*.mod` files
  - `escape_module_path` — capital letters → `!x` for cache path lookup
- `waybill-go/src/go_binary.rs`
  - `decode_buildinfo` — reads inline-format BuildInfo from Go 1.18+ binaries
  - `detect_is_go` — section lookup via `object` crate, fallback memmem for stripped binaries

### Cache / SQLite
- `waybill-os-packages/src/rpmdb_sqlite/` — pure-Rust SQLite subset reader

### Orchestration
- `waybill-cli/src/cli/scan_cmd.rs` — wires scan_fs → enrichment → SBOM serialization
- `waybill-cli/src/scan_fs/mod.rs` — `scan_path` entry, relationship resolution + dangling-target filter

---

*Moved here from `docs/architecture/overview.md` when that document was retired (#827). This is orientation for someone new to the codebase, which is what this file is for.*
