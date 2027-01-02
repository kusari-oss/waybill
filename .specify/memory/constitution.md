<!--
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 5.2.0 → 5.3.0
  Bump rationale: MINOR — Principle VI's document-writer layer is
  materially expanded: a rule replaces the list of the code it
  holds besides the writers.

  Why (spec 2025, phase 4h): the writers also use the operator
  supplement, which merges into the document, two enrichment
  modules (the deps.dev outcome annotation they emit and the
  ecosystem-to-system table it reads), and the image source they
  record, which the command line selects. Dependencies point down the
  layers, so that code sits in the writers' layer or below it,
  though layers above (enrichment, the command line) use it too. The layer named
  only the binding and the parity extractors, so each such move
  would have needed an amendment.

  Changes:
    - Principle VI: "with the document code they use: the
      cross-tier binding and the format-parity extractors" becomes
      "with the code they use that no lower layer needs, even when a
      feature above also uses it (the cross-tier binding, the
      format-parity extractors, the operator supplement, the
      deps.dev outcome annotation, and the image source they
      record)".
    - Last Amended field: 2027-01-02.
  Templates: none affected. `docs/architecture/crates.md`'s layer-3
  row says the same.
  ============================================================
  Previous report (5.1.0 → 5.2.0) follows.
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 5.1.0 → 5.2.0
  Bump rationale: MINOR — Principle VI's document-writer layer is
  materially expanded: it now also holds the document code the
  writers use, which it did not name.

  Why (spec 2025, phase 4g): the document writers name the
  cross-tier binding outside their tests and the format-parity
  extractors in them. Dependencies point down the layers, so that
  code sits in the writers' layer or below it; it is document code,
  so it sits with them, in `waybill-sbom`. The layer said only
  "the document writers".

  Changes:
    - Principle VI: "The document writers (CycloneDX, SPDX,
      OpenVEX)" gains "with the document code they use: the
      cross-tier binding and the format-parity extractors".
    - Last Amended field: 2027-01-01 (unchanged date, new version).
  Templates: none affected. `docs/architecture/crates.md`'s layer-3
  row says the same.
  ============================================================
  Previous report (5.0.0 → 5.1.0) follows.
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 5.0.0 → 5.1.0
  Bump rationale: MINOR — Pre-PR Verification gains a fourth
  mandatory command. No principle changes.

  Why (#2265): `cargo check -p waybill --no-default-features` had not
  compiled since #624, and no CI lane or pre-PR step built it. The fix
  (#2270) adds the build to CI's Linux lint job, and the table says
  its commands are the exact commands that lane executes, so the
  table and `scripts/pre-pr.sh` carry it too. Measured: 12, 8 and 8 s
  locally, rebuilding `waybill` and `waybill-scan` each time.

  Changes:
    - Pre-PR Verification: new step 2, `cargo clippy -p waybill
      --no-default-features -- -D warnings`; nextest and the
      doctests become steps 3 and 4; "all three" → "all four".
    - Last Amended field: 2026-12-29 → 2027-01-01.
  Templates: none affected. CLAUDE.md, CONTRIBUTING.md and
  `scripts/pre-pr.sh` list the step.
  ============================================================
  Previous report (4.3.0 → 5.0.0) follows.
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 4.3.0 → 5.0.0
  Bump rationale: MAJOR — Principle VI is redefined. "Exactly three
  crates" becomes crates by responsibility, in layers whose
  dependency direction a test enforces.

  Why (spec 2025): the maintainer (2026-12-29) said Principle VI's
  intent was "that not everything ends up in one crate, but also so
  that not everything sprawls across a bunch of random crates."
  Measured: `waybill-cli` is one 379k-line compile; with its unit
  tests its peak rustc memory reached 5.75 GB, and it swapped the
  7 GB macOS runner (spec 2024). 96% of its lines form one
  dependency cycle (specs/2025-crate-split/research.md). The
  principle also no longer matched the workspace, whose members
  are `waybill-cli`, `waybill-common` and `xtask`, with
  `waybill-ebpf` built outside it.

  Changes:
    - Principle VI: "Three-Crate Architecture" → "Crates by
      Responsibility": seven layers, top to bottom, with
      ecosystems as modules of family crates (a family may be one
      ecosystem, and a crate grown too large splits further); `waybill-ebpf` and
      `xtask` outside them; dependencies point down only
      (`crate_layers::every_dependency_points_down`); the map is
      `docs/architecture/crates.md`.
    - Principle VI's rationale keeps the `aya` kernel and user
      split and the shared-struct reason, and replaces "prevents
      premature modularization" with the measured costs of one
      crate and of a crate per ecosystem.
    - Last Amended field: 2026-12-29 (unchanged date, new version).
  Templates: none affected. Specs: 2025 implements the layers, one
  crate per pull request.
  ============================================================
  Previous report (4.2.0 → 4.3.0) follows.
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 4.2.0 → 4.3.0
  Bump rationale: MINOR — the Pre-PR Verification section's
  guidance is expanded: it now says what each CI lane runs. No
  principle changes, and the three Pre-PR commands and their
  passing conditions are unchanged.

  Why (spec 2024): Pre-PR Verification said its commands "are the
  exact commands CI executes". CI's Linux test parts run them
  exactly. The Windows lane has run clippy and `scan_windows_smoke`
  only since milestone 100, and with spec 2024 the macOS test parts
  run all but the waybill binary's unit tests (`--lib --test '*'`),
  whose build made the 7 GB macOS runner swap
  (specs/2024-macos-no-unit-tests/measurements/results.md).

  Changes:
    - Pre-PR Verification: "These are the exact commands CI
      executes" → "These are the exact commands CI's Linux lane
      executes", with what the macOS and Windows lanes run.
    - Last Amended field: 2026-12-08 → 2026-12-29.
  Templates: none affected. Active specs: 2024 implements the
  change.
  ============================================================
  Previous report (4.1.0 → 4.2.0) follows.
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 4.1.0 → 4.2.0
  Bump rationale: MINOR — Principle V's CycloneDX requirement is
  materially expanded (a second spec version may be emitted); no
  principle is removed or redefined.

  Why (spec 1708): CycloneDX 1.7 is the current release, and some
  consumers ask for it. Measured before the change: all 245
  committed CycloneDX documents and two ROCm SBOMs validate against
  the official 1.7 schema with only `specVersion` changed
  (specs/1708-cyclonedx-1-7/measurements/probe.md). 1.6 stays the
  default; 1.7 is emitted on request (`--cyclonedx-version 1.7`).

  Changes:
    - Principle V: "CycloneDX 1.6" → "CycloneDX 1.6 (the default)
      or 1.7, on request", each validated against its own official
      schema.
    - Principle V, same line: the claim that CycloneDX is
      serialized "via `cyclonedx-bom` or the `sbom-rs` ecosystem"
      was not true (waybill writes the JSON itself,
      `generate/cyclonedx/builder.rs`) and is corrected. "or XML"
      is dropped for the same reason: waybill writes CycloneDX as
      JSON only.
    - Last Amended field: 2026-11-25 → 2026-12-08.
  Templates: none affected. Active specs: 1708 implements the
  change; no other open spec names a CycloneDX version.
  ============================================================
  Previous report (4.0.2 → 4.1.0) follows.
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 4.0.2 → 4.1.0
  Bump rationale: MINOR — no principle changes, but the Pre-PR
  Verification gate (a mandated workflow section) changes its test
  command and passing condition and gains a third step.

  Why (spec 1658, #1718): `cargo test` runs test binaries one at a
  time. `cargo nextest run` runs them in parallel. Measured on one
  machine (18 cores, same tree, 3 runs each): 334.1 / 351.6 / 353.7 s
  for `cargo test` against 123.0 / 124.4 / 126.0 s for nextest, with
  identical counts (9,294 passed, 56 ignored) and no failure seen
  under only nextest. See specs/1658-nextest-trial/measurements/.

  Changes:
    - Pre-PR table step 2: `cargo nextest run --workspace
      --no-fail-fast --color never`; passing condition is nextest's
      `Summary` line naming no failure.
    - New step 3: `cargo test --workspace --doc`, because nextest
      does not run doctests.
    - Build & Test Commands: the unit-test row names both commands.
    - `--color never` is required: CI sets CARGO_TERM_COLOR=always,
      which would put escape codes in the Summary line.
    - Last Amended field: 2026-10-29 → 2026-11-25.
  Templates: none affected. CLAUDE.md's Pre-PR section updated in
  the same change.
  ============================================================
  Previous report (4.0.0 → 4.0.1) follows.
  ============================================================
  Version change: 4.0.0 → 4.0.1
  Bump rationale: PATCH — no principle is added, removed or
  redefined, and no guidance is materially expanded. The
  Pre-PR Verification table printed two commands that were
  not the commands it claimed to print. Correcting them is a
  wording fix against the clause's own normative content:
  "These are the exact commands CI executes."

  Why (issue #1189): both rows carried a `+stable` toolchain
  argument. `cargo +stable` is a rustup dispatch that
  overrides the pin in `rust-toolchain.toml`, so the gate ran
  on whatever the stable channel resolved to that day rather
  than on the compiler CI uses. In #1189 that was 1.99.0
  locally and in CI while the pin said 1.98.1 — three
  doctest targets failed with `error[E0514]: found crate ...
  compiled by an incompatible version of rustc` and the tree
  had to be cleaned and rebuilt. `.github/workflows/ci.yml`
  (lines 348, 351, 454, 457, 525, 553, 615, 618) and
  `scripts/pre-pr.sh` (lines 51-52) have named no toolchain
  since that fix; the constitution's table is the last place
  that still did.

  Step 2 also gains `--no-fail-fast`, which `scripts/pre-pr.sh`
  and every CI lane pass. Without it cargo stops after the
  first failing test binary, so the row's own passing
  condition — "Every suite reports `ok. N passed; 0 failed`"
  — is not observable for the suites that never ran.

  Modified sections:
    - Development Workflow → Pre-PR Verification (MANDATORY):
      both table rows; a paragraph naming #1189 and
      forbidding the reintroduction of a `+toolchain`
      argument.

  Added sections: none.
  Removed sections: none.
  Principles: unchanged.

  Templates requiring updates:
    - .specify/templates/plan-template.md        ✅ no update needed
    - .specify/templates/spec-template.md        ✅ no update needed
    - .specify/templates/tasks-template.md       ✅ no update needed
    - .specify/templates/agent-file-template.md  ✅ no update needed
    - .specify/templates/checklist-template.md   ✅ no update needed

  Live documents corrected in the same change (step 3 of the
  amendment procedure — every artifact that hands a reader a
  command to run):
    - CONTRIBUTING.md                            ✅ the pre-PR contract
    - README.md                                  ✅ incl. the claim about
      what CI enforces
    - docs/TESTING.md                            ✅
    - docs/architecture/resolvers.md             ✅
    - docs/cisa-2026-coverage.md                 ✅
    - four `#[test]` file headers carrying copy-paste
      opt-in invocations                         ✅

  Deliberately NOT rewritten:
    - `specs/**` for merged milestones (≈590 files). They
      record what was run at the time, and #1189's lesson is
      that the pin moved under those runs. Falsifying them
      would delete the evidence.
    - `CHANGELOG.md`, `docs/audits/**`, and CLAUDE.md's
      auto-generated Active Technologies lines — dated
      records, same reason.
    - `rust-toolchain.toml:19`, which describes the problem
      correctly and is not an instruction.

  Follow-up TODOs:
    - specs/1217-must-pass-registry/plan.md: its Constitution
      Check row records this deviation as open. Once this
      merges, that row should cite the amendment instead.
      Tracked on PR #1231.
  ============================================================
-->
<!--
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 3.0.0 → 4.0.0
  Bump rationale: MAJOR — Principles II, III and XII and Strict
  Boundary 1 are REDEFINED: they now apply to trace mode only.
  The Governance section names "Principle removed, redefined, or
  made incompatible with prior interpretation" as a MAJOR
  trigger. Conduct v3.0.0 forbade without exception —
  discovering components from manifests and lockfiles — is
  permitted in scan mode.

  Why (issue #987): `waybill sbom scan` has discovered components
  from manifests, lockfiles and package databases since milestone
  002. The constitution was written end to end around the trace,
  with no scan-mode carve-out, so the product's main mode
  contradicted two MUSTs for ~130 milestones. Milestone 985's
  Constitution Check surfaced it, and `/speckit.analyze` correctly
  flagged it CRITICAL. The trace-first reasoning is sound and is
  kept in full for trace mode: a lockfile must not be able to
  inflate a build observation with packages the build never
  fetched.

  Modified principles:
    - II. eBPF-Only Observation → scoped to trace mode; scan-mode
      paragraph added.
    - III. Fail Closed → scoped to trace mode; a failed trace
      MUST NOT degrade into a scan; scan-mode analogue (report,
      never pad) added.
    - XII. External Data Source Enrichment → constraints 1 and 4
      scoped to trace mode; scan-mode resolution of declared
      dependencies through external sources permitted, subject to
      the unchanged provenance constraint 2.
    - Strict Boundaries preamble → a mode named inside a boundary
      is part of the boundary, not a circumvention of it.
    - Strict Boundary 1 → "No lockfile-based dependency discovery
      in trace mode". Boundary numbering unchanged.
    - VIII. Completeness → unchanged; applies to both modes.

  Added sections:
    - Operating Modes (before Core Principles): the two modes,
      their trust roots, the requirement that every document
      state its mode (C21 `waybill:generation-context`, already
      emitted in all three formats), and no silent crossover.

  Removed sections: none.

  Templates requiring updates:
    - .specify/templates/plan-template.md        ✅ no update needed
    - .specify/templates/spec-template.md         ✅ no update needed
    - .specify/templates/tasks-template.md        ✅ no update needed
    - .specify/templates/agent-file-template.md   ✅ no update needed
    - .specify/templates/checklist-template.md    ✅ no update needed
    - docs/architecture/attestations.md           ✅ cites Principle II
      for the trace path, still accurate
    - docs/ecosystems.md                          ✅ cites Strict
      Boundary 3, numbering unchanged

  Follow-up TODOs:
    - Close #987 on merge.
    - specs/985-nix-haskell-runtime-closure: its CRITICAL
      Constitution Check finding is resolved by this amendment
      (scan mode, declared closure resolved through nixpkgs, with
      provenance annotations).
  ============================================================
-->
<!--
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 2.1.0 → 3.0.0
  Bump rationale: MAJOR — Principle I is REDEFINED, which the
  Governance section names explicitly as a MAJOR trigger
  ("Principle removed, redefined, or made incompatible with
  prior interpretation"). Conduct that v2.1.0 forbids without
  exception — depending on a crate that compiles vendored C —
  becomes permissible under stated conditions. Any plan or
  review that previously rejected a dependency by citing
  Principle I alone must be re-reasoned against the new test.
  This is the constitution's first MAJOR bump since ratification.

  Renamed principle:
    - I. Pure Rust, Zero C → I. Pure Rust, Statically Linked

  What changed normatively:
    - First-party code: UNCHANGED and still absolute. waybill
      authors no C anywhere — main codebase, build scripts, or
      eBPF. `aya` remains the only kernel-compatibility path.
    - Third-party dependencies: RELAXED. A crate that vendors
      and compiles C MAY now be adopted when no viable pure-Rust
      equivalent exists, provided the adopting PR records the
      alternatives it rejected.
    - New hard constraint replacing the old one: such a
      dependency MUST link statically, and released binaries
      MUST NOT acquire a dynamic-link dependency beyond an
      explicitly enumerated per-OS platform baseline (Linux:
      libc/libm/libpthread/libdl/librt + loader; macOS:
      libSystem, OS-supplied /usr/lib dylibs, /System/Library
      frameworks; Windows: UCRT + System32 DLLs). The baseline
      is spelled out rather than left to judgment because
      waybill's current macOS binary already links libiconv,
      CoreFoundation and CoreServices — a vague boundary would
      have made the shipping product ambiguously non-compliant
      on the day this amendment merged. Linking against a
      host-supplied third-party library (OpenSSL, libbpf,
      libgit2, libxml2, libz) stays forbidden outright, and
      `*-sys` crates MUST be pinned to vendored/static mode with
      pkg-config probing disabled.
    - A C compiler in the BUILD environment is now explicitly
      permitted; v2.1.0 banned "C compiler toolchains ... in the
      build pipeline".

  Why now: the 2026-09-10 evaluation of `sigstore/sigstore-rust`
  measured the cost the ban was assumed to be avoiding and found
  it negative. `aws-lc-sys` compiles ~400 vendored C files and
  links statically; cold release builds were FASTER than the
  incumbent pure-Rust stack (ubuntu-latest 90s vs 104s;
  windows-latest MSVC 209s vs 234s) and 212s on Windows with
  NASM removed from PATH, ruling out a hidden assembler
  requirement. Runtime cost is zero because the linkage is
  static. The ban was therefore costing capability — see the
  SBOM Author Signature element in Principle V, whose keyless
  path has been carried on a maintained fork of `sigstore-rs`
  since milestone 222 — to avoid a penalty that does not exist.

  Modified sections:
    - Principle I: retitled and rewritten (first-party half
      unchanged; third-party half relaxed; static-linkage
      requirement added; rationale replaced and evidence cited).
    - Strict Boundaries item 3: "No C code" → "No first-party C,
      no dynamic linkage against host C libraries".
    - Version field: 2.1.0 → 3.0.0.
    - Last Amended field: 2026-07-30 → 2026-09-10.

  Added sections: none.
  Removed sections: none.

  Templates requiring updates:
    - .specify/templates/plan-template.md          ✅ no update needed
                                                    (Constitution Check
                                                    is generic; cites no
                                                    principle by number)
    - .specify/templates/spec-template.md          ✅ no update needed
    - .specify/templates/tasks-template.md         ✅ no update needed
    - .specify/templates/agent-file-template.md    ✅ no update needed
    - .specify/templates/checklist-template.md     ✅ no update needed
    - .specify/templates/constitution-template.md  ✅ no update needed
    - CONTRIBUTING.md                              ✅ updated — the
                                                    principle-summary
                                                    bullet restated the
                                                    old absolute ban
    - CLAUDE.md                                    ✅ no update needed
                                                    (Principle I appears
                                                    only inside
                                                    auto-generated
                                                    per-milestone Active
                                                    Technologies lines,
                                                    which are historical
                                                    records of what those
                                                    milestones did and
                                                    remain accurate)

  Deferred / follow-up TODOs:
    - TODO(LINKAGE_CI_GATE): the static-linkage requirement is
      today verified by review, not by machinery. A release-lane
      check asserting the built binaries carry no unexpected
      DT_NEEDED (Linux), LC_LOAD_DYLIB (macOS) or import-table
      (Windows) entries beyond the platform baseline would make
      it enforceable. Tracked as a follow-up issue; deliberately
      NOT a merge blocker for this amendment, because the
      amendment narrows what is permitted at review time and the
      gate only automates it.
    - TODO(SIGSTORE_TRUST_ROOT_REVISIT): the `[patch.crates-io]`
      comment in the workspace `Cargo.toml` justifies both the
      vendored Sigstore trust keys and the `kusari-sandbox`
      fork partly on Principle I grounds (the
      `sigstore-trust-root-*` feature pulls `aws-lc-rs` via
      `tough`). That justification no longer holds on its own.
      Whether to retire the vendored keys, the fork, or both is
      an engineering decision with its own risk profile and is
      NOT settled by this amendment; it is left to the
      sigstore-rust adoption milestone.
    - 319 files under `specs/` cite Principle I. They are
      completed per-milestone plans asserting facts about work
      already shipped ("zero new Cargo dependencies"), which
      remain true. Per Governance step 3 they were reviewed;
      none is an ACTIVE plan and none requires amendment.
  ============================================================
-->

<!--
  ============================================================
  SYNC IMPACT REPORT
  ============================================================
  Version change: 2.0.0 → 2.1.0
  Bump rationale: MINOR — Principle V (Specification Compliance)
  first bullet's normative content materially updated: the
  compliance-target-of-record for waybill's SBOM emission is
  advanced from "CISA 2025 Minimum Elements" to the
  "CISA 2026 Minimum Elements for a Software Bill of Materials"
  (TLP:CLEAR, published 2026-07-29). The 2026 revision is a
  strict superset of the 2025 baseline: adds 9 data-field
  elements (SBOM Author Signature, SBOM Data Format Name,
  SBOM Data Format Version, SBOM Generation Context, SBOM Tool
  Name, SBOM Tool Version, SBOM Version, Component Hash Value,
  Component Hash Algorithm, Component License), renames three
  (Supplier Name → Component Producer, Depth → Coverage, Known
  Unknowns → Explicitly Identifying Unknown Information), and
  drops SWID from Machine-Processable Data. No principle is
  removed, redefined, or made incompatible with prior
  interpretation; every principle's NORMATIVE CONTENT other
  than Principle V bullet 1 is unchanged.

  Milestone 221 (feature `221-cisa-2026-elements-audit`,
  merged as PR #643 at commit 2822ced) landed the full
  compliance work — the machine-verified per-emitter matrix
  at `docs/cisa-2026-coverage.md`, opt-in `--sign-key <PATH>`
  for SBOM Author Signature (US2a; Sigstore keyless deferred
  to US2b), document-scope SBOM Generation Context in SPDX
  2.3 + SPDX 3 (US3), and `--sbom-version <N>` for SBOM
  Version (US4). This amendment brings the constitution's
  stated compliance target in line with the shipped code.

  Modified sections:
    - Principle V bullet 1: "CISA 2025 Minimum Elements" →
      "CISA 2026 Minimum Elements"; added cross-reference to
      `waybill_common::attestation::metadata::GenerationContext::as_cisa_2026_lifecycle`
      (the mapping from waybill's variants to CISA's
      before-build/build/after-build vocabulary) and to
      `docs/cisa-2026-coverage.md` (the machine-verified
      per-emitter matrix).
    - Version field: 2.0.0 → 2.1.0.
    - Last Amended field: 2026-07-21 → 2026-07-30.

  Added sections: none (the amendment is scoped to a single
  bullet + boilerplate updates).
  Removed sections: none.

  Templates requiring updates:
    - .specify/templates/plan-template.md          ✅ no update needed
    - .specify/templates/spec-template.md          ✅ no update needed
    - .specify/templates/tasks-template.md         ✅ no update needed
    - .specify/templates/agent-file-template.md    ✅ no update needed
    - .specify/templates/checklist-template.md     ✅ no update needed
    - CLAUDE.md                                    ✅ auto-generated
                                                    Active Technologies
                                                    section already
                                                    references feature
                                                    221 as of m221
                                                    merge
    - README.md                                    ✅ "Standards &
                                                    compliance" section
                                                    already references
                                                    docs/cisa-2026-coverage.md
                                                    as of m221 merge

  Follow-up TODOs: none. m221 shipped the code; this amendment
  is the paperwork.

  ============================================================
  PRIOR SYNC IMPACT HISTORY (preserved below verbatim)
  ============================================================

  Version change: 1.5.0 → 2.0.0
  Bump rationale: MAJOR — project rename mikebom → Waybill
  (milestone 214). The constitution's project-name identity
  and every Principle heading refer to the project by name.
  Per the constitution's own Amendment procedure at the bottom
  of this file — "MAJOR: Principle removed, redefined, or made
  incompatible with prior interpretation." — renaming the
  project the constitution governs qualifies as redefinition.
  Every prior reference to the "mikebom Constitution" is now
  an artifact of the pre-rename name.

  All Principles' NORMATIVE CONTENT is unchanged — this is
  purely an identity update. No principle added, removed, or
  reinterpreted.

  Modified sections:
    - Constitution title: `# mikebom Constitution` → `# Waybill
      Constitution` (case-preserving prose pass earlier converted
      the lowercase form; this bump also capitalizes the title
      for proper-noun consistency).
    - Preamble (added): one-line heritage note preserving the
      naming history.
    - Every Principle body paragraph: `mikebom` → `waybill` in
      identifiers (`mikebom-cli`, `mikebom-common`, `mikebom-ebpf`,
      `mikebom_common::`, `mikebom trace`, `mikebom scan`, etc.);
      `Mikebom` → `Waybill` in prose where the project is referred
      to by name.
    - Historical SYNC IMPACT REPORT text (kept below in the log):
      the case-preserving prose sweep rewrote `mikebom:*` → `waybill:*`
      in the historical bump-descriptions. Some may argue that
      historical descriptions should preserve pre-rename terminology
      for accuracy; the decision here was to prioritize consistency
      in the constitution's living-document identity. Historical
      accuracy is preserved via `git blame` + spec docs at
      specs/001-*..213-*.
    - Version field: 1.5.0 → 2.0.0.
    - Last Amended field: 2026-06-20 → 2026-07-21.

  Added sections: heritage preamble sentence under the title.
  Removed sections: none.

  Templates requiring updates:
    - .specify/templates/plan-template.md          ✅ no update needed
    - .specify/templates/spec-template.md          ✅ no update needed
    - .specify/templates/tasks-template.md         ✅ no update needed
    - .specify/templates/agent-file-template.md    ✅ no update needed
    - .specify/templates/checklist-template.md     ✅ no update needed
    - CLAUDE.md                                    ✅ project name updated
                                                    via prose pass
    - README.md                                    ✅ project name +
                                                    heritage sentence
                                                    updated via prose pass

  Follow-up TODOs: none. m214 rename is the sole bump content.

  Version change: 1.4.0 → 1.5.0
  Bump rationale: MINOR — new Strict Boundary §5 codifying
  "file-tier emission MUST NOT introduce duplicate components
  in default mode; the `--file-inventory=full` flag is an
  explicit override; full-mode SBOMs MUST carry a document-
  level `waybill:file-inventory-mode` annotation so consumers
  can detect the override at parse time". Principle VIII
  (Completeness) clarification: "unattributed content — files
  surviving all package-DB, binary-tier, and fingerprint
  readers — counts toward Completeness when surfaced as
  file-tier components per the orphan-fallback contract."
  Prompted by milestone 133 (File-tier component emission) —
  the Completeness 1★ vs 5★ gap surfaced during milestone
  132's audit-baseline measurement; milestone 133 is the
  structural response.

  Modified sections:
    - Principle VIII (Completeness): new clarification para
      on unattributed-content surfacing.
    - Strict Boundaries: new §5 covering the no-duplicate-
      in-default-mode rule + the full-mode override marker
      requirement.

  Added sections: Strict Boundary §5
  Removed sections: none

  Previous SYNC IMPACT history:
    - 1.3.1 → 1.4.0: MINOR — Principle V (Specification Compliance)
      gains a new normative bullet codifying "standards-native
      fields take precedence over `waybill:`-prefixed properties".
      Every spec proposing a new `waybill:*` property, annotation,
      or relationship type MUST first audit the target formats for
      an existing native construct carrying the same semantic, and
      reviewers MUST reject specs that don't. Prompted by milestone
      052 (lifecycle-dep-scope), where the alpha.9
      `waybill:dev-dependency` annotation was found to reinvent
      CDX `scope` + SPDX 2.3 `DEV/BUILD/TEST_DEPENDENCY_OF` + SPDX
      3 `LifecycleScopeType` — all three formats had the native
      field, waybill had silently used a custom property.
    - 1.3.0 → 1.3.1: PATCH — pre-PR Verification table updated to
      reflect the post-milestone-016 zero-warnings baseline. The
      clippy invocation now carries `-- -D warnings`; the passing
      condition becomes "Zero errors and zero warnings." A new
      paragraph immediately after the table clarifies the
      deliberate divergence with the Build & Test Commands
      quick-reference at line 346 (`--all-targets --all-features`
      for thorough local linting vs. `--workspace --all-targets`
      matching CI exactly) so future contributors don't mistake
      the two for redundant copies.
    - 1.2.1 → 1.3.0: MINOR — Principle V (Specification Compliance)
      materially expanded. The SPDX bullet now permits both SPDX 2.3
      and SPDX 3.x (instead of pinning SPDX 3.1, which is currently
      rc1). Adds a new normative requirement: experimental / opt-in
      SPDX 3 emitters MUST be visibly labeled in CLI help, output
      filename, and document creator metadata. Prompted by milestone
      010 (SPDX Output Support).
    - 1.2.0 → 1.2.1: PATCH — codified pre-PR verification.
    - 1.1.0 → 1.2.0: MINOR — new principle XII (External Data
      Source Enrichment); principle II + strict boundary #1
      amended to distinguish discovery from enrichment.

  Templates requiring updates:
    - .specify/templates/plan-template.md        ✅ no update needed
    - .specify/templates/spec-template.md         ✅ no update needed
    - .specify/templates/tasks-template.md        ✅ no update needed
    - .specify/templates/agent-file-template.md   ✅ no update needed
    - .specify/templates/checklist-template.md    ✅ no update needed
    - .specify/templates/commands/               ✅ directory empty

  Follow-up TODOs: none
  ============================================================
-->

# Waybill Constitution

> **Waybill was previously known as Mikebom.** Historical spec docs at `specs/001-*/`..`specs/213-*/` retain the original `mikebom` terminology as authorship artifacts; that pre-rename vocabulary in past artifacts is preserved by convention, but every functional identifier in current source + emitted output uses the new `waybill` name (m214 rename, v0.1.0-alpha.66+).

## Operating Modes

Waybill produces SBOMs in two modes, distinguished by their trust root.
Every principle applies to both unless it names a mode.

- **Trace mode** (`waybill trace`, and `waybill sbom generate` from its
  attestation) records what a build did. Its trust root is the eBPF
  trace. Manifests and lockfiles MAY only correlate or enrich what the
  trace observed (Principles II, III, XII; Strict Boundary 1).
- **Scan mode** (`waybill sbom scan`, over a source tree, filesystem or
  container image) describes what sources and artifacts declare: design,
  source and analyzed SBOMs. Its trust root is the evidence it reads —
  manifests, lockfiles, package databases and binaries.

Requirements:

1. Every document MUST state which mode produced it. The carrier is C21
   `waybill:generation-context`, emitted in all three formats:
   `build-time-trace` for trace mode; `filesystem-scan` or
   `container-image-scan` for scan mode.
2. No silent crossover. A trace that fails to attach, loses events or
   observes nothing fails closed (Principle III); it MUST NOT fall back
   to scanning, and scan output MUST NOT be labelled as a trace.

**Rationale**: The trace-first constraints exist so a lockfile cannot
inflate a build observation with packages the build never fetched. That
reasoning is about trace mode. In scan mode there is no trace: the
declared and detected evidence is what the SBOM describes, and
forbidding it would forbid the product. Labelling every document with
its mode keeps the two trust models from being confused downstream.

## Core Principles

### I. Pure Rust, Statically Linked

**First-party code.** All code waybill itself authors — kernel-space
eBPF programs and user-space application alike — MUST be written
exclusively in Rust. The `aya` framework provides the eBPF toolchain.
No C source files, no `libbpf` bindings, and no FFI shims of waybill's
own authorship are permitted, in the main codebase or in build scripts.
This half of the principle is absolute.

**Third-party dependencies.** Pure Rust is a strong preference, not an
absolute bar:

- A crate that vendors and compiles C during its build MAY be adopted
  ONLY when no viable pure-Rust equivalent exists. The adopting PR MUST
  record which alternatives were evaluated and why each was rejected.
- Every such dependency MUST link statically. Released binaries MUST
  NOT acquire a dynamic-link dependency beyond the target's **platform
  baseline**, defined as the set of libraries the operating system
  itself ships and guarantees:
  - **Linux**: `libc`, `libm`, `libpthread`, `libdl`, `librt`, and the
    dynamic loader.
  - **macOS**: `/usr/lib/libSystem.B.dylib`, the OS-supplied dylibs
    under `/usr/lib` (e.g. `libiconv`), and frameworks under
    `/System/Library/Frameworks` (e.g. CoreFoundation, CoreServices,
    Security).
  - **Windows**: the Universal CRT and DLLs shipped in `System32`.

  Anything outside that set MUST be statically linked or not depended
  on. The baseline is deliberately concrete rather than a judgment
  call, because a vague boundary is unenforceable — waybill's current
  macOS binary links four of the entries above, and a looser wording
  would leave reviewers guessing whether that was compliant.
- Linking against a library the host is expected to supply — OpenSSL,
  `libbpf`, `libgit2`, `libxml2`, `libz` and the like — is forbidden
  whether or not a pure-Rust alternative exists. A `*-sys` crate that
  can fall back to system discovery MUST be configured so it cannot:
  vendored/static feature on, `pkg-config` probing off.
- A C compiler in the *build* environment is permitted, because every
  platform waybill releases for already provides one. It is not a
  licence to author C.

**Rationale**: The original absolute ban conflated two distinct risks
and over-served one of them. Preferring Rust is still right: it
eliminates FFI bugs, keeps memory safety across the call graph, and
narrows the toolchain's supply-chain surface. But the property
operators actually depend on is that `waybill` is a single
self-contained binary that runs wherever it is copied — and that
property is destroyed by *dynamic* linkage, not by a vendored C source
tree compiled into a static archive at build time. A statically linked
vendored dependency ships inside the artifact, is enumerated by
waybill's own SBOM, and is version-pinned in `Cargo.lock`. A
dynamically linked one is resolved from the host at load time and is
none of those things — which is precisely the failure mode a
supply-chain tool must not have.

The 2026-09-10 evaluation of `sigstore/sigstore-rust` supplied the
measurement that retired the cost argument. Its `aws-lc-sys`
dependency compiles roughly 400 vendored C files and links them
statically; cold release builds came in *faster* than the incumbent
pure-Rust stack — 90s vs 104s on `ubuntu-latest`, 209s vs 234s on
`windows-latest` MSVC — and 212s on Windows with NASM removed from
`PATH`, so it carries no hidden assembler requirement either. The ban
was costing real capability (see Principle V's SBOM Author Signature
element) to avoid a penalty that measurement showed does not exist.

### II. eBPF-Only Observation

*Applies to trace mode (see Operating Modes).*

In trace mode, all dependency **discovery** MUST occur through eBPF tracing
of live build processes. Network interception uses `uprobes`
attached to TLS libraries (OpenSSL, GoTLS) to capture
plaintext before encryption. File operations and outbound
connections are traced via kernel-side probes — syscall
tracepoints, whose names and argument layouts are UAPI.
Kprobes on internal kernel functions are not used: their
presence as traceable symbols is not promised to anyone, and
#1252 is what that costs when one disappears. No MITM proxy,
no certificate injection, and no static manifest/lockfile
parsing are permitted **as a dependency source**.

External data sources (lockfiles, databases, APIs) MAY be
used to **enrich** already-discovered dependencies — for
example, adding dependency-tree relationships, license data,
or vulnerability context — per Principle XII. A component
that appears only in an external source but was NOT observed
in the eBPF trace MUST NOT be added to the SBOM.

In scan mode there is no trace. Manifests, lockfiles, package databases
and binaries are the dependency source, and each component's evidence
MUST record which of them it came from (Principle X).

**Rationale**: Observing the actual build eliminates the gap
between what a manifest declares and what a build actually
fetches. Enrichment from external sources adds value without
compromising the trace-first trust model, provided the
distinction between "observed" and "enriched" is maintained.

### III. Fail Closed

*Applies to trace mode (see Operating Modes).*

If the eBPF trace fails to attach, loses events, or observes
zero dependency activity, waybill MUST report the failure
transparently and exit with a non-zero status. The tool MUST
NOT fall back to static analysis, lockfile parsing, or any
heuristic gap-filling, and MUST NOT degrade into a scan.

In scan mode, Principle X governs: evidence that could not be read
is reported, never filled in by guesswork.

**Rationale**: An SBOM that silently omits dependencies is
worse than no SBOM. Failing closed forces operators to
investigate and fix tracing problems rather than ship
incomplete attestations.

### IV. Type-Driven Correctness

Domain values — cryptographic hashes, Package URLs (PURLs),
SPDX license expressions, CycloneDX component identifiers —
MUST be represented as dedicated newtype structs or enums.
Raw `String` types MUST NOT be passed across function
boundaries for these values. Production code MUST NOT call
`.unwrap()`; use `anyhow` for application errors and
`thiserror` for library error definitions.

**Rationale**: The Rust type system can enforce specification
formats at compile time. A `Purl(String)` wrapper prevents a
hash from being accidentally used where a PURL is expected,
eliminating an entire class of serialization bugs.

### V. Specification Compliance

Generated SBOMs MUST strictly conform to:

- **CISA 2026 Minimum Elements** — all required fields
  populated, including "Tool Name" as `waybill` and
  "Generation Context" reflecting active build-time trace.
  Waybill's `GenerationContext` variants map to CISA's
  `before-build` / `build` / `after-build` vocabulary via
  `waybill_common::attestation::metadata::GenerationContext::as_cisa_2026_lifecycle`.
  See `docs/cisa-2026-coverage.md` for the machine-verified
  per-emitter coverage matrix.
- **CycloneDX 1.6 (the default) or 1.7, on request** — valid
  JSON serialization, validated against the official schema of
  the version emitted. waybill writes the CycloneDX JSON itself;
  it does not serialize through `cyclonedx-bom` or the `sbom-rs`
  ecosystem.
- **SPDX 2.3 and SPDX 3.x** — when SPDX output is requested.
  Output MUST conform to the SPDX 2.3 JSON schema for the
  stable `spdx-2.3-json` format, and to the targeted SPDX
  3.x JSON schema (currently 3.0.1; subsequent 3.x minors
  may be adopted in follow-up milestones) for any SPDX 3
  emitter. Experimental or opt-in SPDX 3 emitters MUST be
  visibly labeled as such — in CLI `--help` text, in the
  output filename, and in the produced document's
  creator/tool metadata — so that consumers cannot mistake
  them for production-grade output.
- **PURL Specification** — every Package URL emitted MUST
  conform to the PURL spec. Invalid PURLs MUST NOT appear
  in output.
- **Standards-native fields take precedence over `waybill:`-
  prefixed properties.** Before introducing any new
  `waybill:*` property, annotation, or relationship type,
  every spec MUST audit each target format for an existing
  native construct that carries the same semantic. If one
  exists, waybill MUST use the native construct as the
  primary signal; a `waybill:*` property is permitted ONLY
  to carry finer-grained information the standard does not
  express, or to bridge a parity gap when one format has the
  native field but another doesn't (in which case the
  parity-bridging `waybill:*` annotation MUST be documented
  in `docs/reference/sbom-format-mapping.md` with a
  justification clause naming the missing native field).
  Spec authors MUST cite the audit result in the spec's
  Functional Requirements; reviewers MUST reject specs that
  introduce a `waybill:*` field without it.

Conformance applies to the SBOM envelope and to every
sub-element within it. Non-compliant output at any level is
a blocking bug.

**Rationale**: waybill exists to produce legally and
technically defensible SBOMs. A spec-conformant document
containing malformed PURLs is still non-compliant.
Sub-element validity is as critical as envelope validity.
SPDX 2.3 remains the dominant deployed SPDX version across
the SBOM consumer ecosystem — federal procurement pipelines,
sbomqs, syft/grype/trivy interop, and the LF SPDX tools
validator all expect 2.3 today. SPDX 3.x (currently 3.0.1
stable, 3.1-rc1 in flight) is the forward path. Permitting
both lets waybill serve current adopters without locking
out future ones; the experimental-labeling requirement
preserves consumer trust during the transition.

The standards-native-precedence requirement keeps waybill
output interoperable with every SBOM-aware tool, not just
waybill-aware ones — and prevents the catalog from
accumulating `waybill:*` annotations that reinvent
constructs the format already provides. Milestone 049's
`waybill:dev-dependency` annotation (later removed by
milestone 052 in favor of CDX `scope`, SPDX 2.3
`DEV/BUILD/TEST_DEPENDENCY_OF`, and SPDX 3
`LifecycleScopeType`) is the canonical motivating case.

### VI. Crates by Responsibility

The workspace MUST split by responsibility, never by size, and its
crates MUST fit on one screen. Top to bottom:

- `waybill-cli`: the command line only: argument parsing,
  dispatch and top-level diagnostics.
- Features usable on their own (enrichment, attestation,
  tracing, editing): one crate each.
- The document writers (CycloneDX, SPDX, OpenVEX), with the
  code they use that no lower layer needs, even when a feature
  above also uses it (the cross-tier binding, the format-parity
  extractors, the operator supplement, the deps.dev outcome
  annotation, and the image source they record).
- Scan orchestration and the reader registry.
- Ecosystem families: one crate per family of ecosystems that
  share code, with each ecosystem a module of it. A family may
  be a single ecosystem. Ecosystems MUST NOT get a crate each as
  a rule.
- The cataloger interface every reader implements, with the
  helpers shared across families.
- `waybill-common`: the vocabulary every layer shares, and the
  struct definitions shared with the kernel (`no_std`).

`waybill-ebpf` (`no_std` kernel programs) and `xtask` (build
tooling) sit outside these layers, and no crate may depend on
`xtask`.

Dependencies MUST point down this list, never up or sideways,
and `crate_layers::every_dependency_points_down` enforces it.
`docs/architecture/crates.md` MUST name each crate, its layer
and its job, and where to change what. A new crate needs a
responsibility no existing crate has. A crate that grows too
large splits along the responsibilities inside it, within its
layer; size alone never sets a boundary.

**Rationale**: the `aya` framework requires kernel `no_std` code
to be separate from `std` user code, and a shared crate prevents
struct definition drift. One user-space crate became one
379k-line compile that swapped the 7 GB macOS CI runner
(spec 2024), and 96% of its lines formed one dependency cycle
(spec 2025). A crate per ecosystem, about 60, would sprawl past
what a person or an agent can follow. Families of ecosystems,
in layers whose direction a test enforces, keep both in check.

### VII. Test Isolation

Unit tests MUST cover all PURL parsing, `deps.dev` API
response handling, and CycloneDX/SPDX serialization logic.
These tests MUST run without elevated privileges in standard
CI environments using mock eBPF event generators.

Integration tests that load eBPF programs MUST be gated
behind `root` or `CAP_BPF` privilege checks and MUST be
isolated from unit test suites so that `cargo test` succeeds
in unprivileged environments.

**Rationale**: eBPF requires kernel privileges that most CI
runners lack. Separating privilege-dependent tests from pure
logic tests ensures the fast feedback loop remains usable
while still exercising the full stack when privileges are
available.

### VIII. Completeness

waybill MUST minimize false negatives — dependencies that
were actually fetched during a build but are absent from the
generated SBOM. Every network request and file-read event
observed by the eBPF trace MUST be processed and represented
in the output unless explicitly filtered by a user-specified
exclusion rule.

**Unattributed content also counts toward Completeness**
(added in 1.5.0 per milestone 133). Files surviving every
package-DB reader, every binary-tier reader, and every
fingerprint matcher MUST be surfaced as file-tier components
in the emitted SBOM under the orphan-fallback contract
(`--file-inventory=orphan`, the post-milestone-133 default).
The content-shape allowlist documented in
`docs/reference/component-tiers.md` keeps the orphan output
signal-dense; the file-tier components themselves carry no
PURL and identify content by SHA-256 + observed paths. An
operator who explicitly opts out via `--file-inventory=off`
accepts the resulting false-negative surface.

When completeness cannot be guaranteed (e.g., ring buffer
overflow, partial trace window), the tool MUST signal the
gap per Principle X (Transparency).

**Rationale**: An SBOM that omits real dependencies creates a
false sense of security. Consumers making vulnerability or
license decisions based on an incomplete SBOM inherit
unquantified risk. Unattributed content (custom binaries,
vendored libraries with no manifest, embedded archives) is
the long-tail completeness gap that milestone 132's
audit-baseline measurement surfaced; milestone 133's
file-tier emission closes it without inventing a PURL where
none exists.

### IX. Accuracy

waybill MUST minimize false positives — components listed in
the SBOM that were not actually used by the traced build.
PURL resolution against `deps.dev` or `PurlDB` MUST be
validated before inclusion: ambiguous or low-confidence
matches MUST be flagged rather than silently included as
definitive.

**Rationale**: An SBOM bloated with phantom dependencies
erodes consumer trust, triggers spurious vulnerability
alerts, and increases audit burden. Accuracy preserves the
signal-to-noise ratio that makes SBOMs actionable.

### X. Transparency

When waybill cannot guarantee completeness (Principle VIII)
or accuracy (Principle IX), it MUST include structured
metadata in the SBOM output that informs the consumer of
the limitation. Examples:

- Ring buffer overflow detected → metadata indicating
  potential event loss during a time window.
- PURL resolved via heuristic rather than exact hash match
  → confidence annotation on the affected component.
- Build not directly traced (future inference mode) →
  generation context MUST state that data is inferred, not
  observed.

Transparency metadata MUST use spec-native mechanisms
(e.g., CycloneDX `confidence`, `evidence`, or `property`
fields) rather than ad-hoc extensions where possible.

**Rationale**: Consumers cannot act on data they cannot
assess. Transparent metadata allows downstream tooling and
human reviewers to make informed risk decisions rather than
treating all SBOM entries as equally authoritative.

### XI. Enrichment

waybill SHOULD enrich SBOM output with supplementary data
beyond the minimum dependency graph when the data is
available from upstream sources and can be attached without
violating accuracy (Principle IX). Enrichment targets
include:

- **License data** — resolved from `deps.dev`, registry
  metadata, or package-embedded license files.
- **VEX (Vulnerability Exploitability eXchange)** — when
  vulnerability context is available for a component.
- **Supplier and author metadata** — when provided by the
  package registry.
- **Hash digests** — multiple algorithms (SHA-256, SHA-512)
  for content verification.

Enrichment MUST NOT delay SBOM generation to the point of
failure. If an enrichment source is unavailable, the SBOM
MUST still be emitted with the enrichment fields omitted
and a transparency annotation (Principle X) noting the gap.

**Rationale**: A bare dependency list satisfies minimum
compliance but leaves consumers to independently research
licenses, vulnerabilities, and provenance. Enrichment
collapses that effort into the SBOM itself, increasing its
utility as a single source of truth.

### XII. External Data Source Enrichment

External data sources — including lockfiles, package
registries, hash-to-package databases, and vulnerability
databases — MAY be used to **enrich** discovered
dependencies with supplementary data: eBPF-traced dependencies in
trace mode, declared or detected ones in scan mode. Permitted enrichment
includes:

- **Dependency relationships** — lockfiles (Cargo.lock,
  package-lock.json, go.sum, etc.) MAY be read to add
  dependency-tree edges (e.g., `DEPENDS_ON` relationships)
  between components that were observed in the eBPF trace.
- **Package identity** — hash-to-PURL databases (deps.dev,
  PurlDB) MAY be queried to resolve content hashes to
  package identifiers.
- **Metadata** — license data, supplier info, vulnerability
  context, and provenance data MAY be fetched from any
  available source.

The following constraints apply:

1. In trace mode, external sources MUST NOT introduce new
   components. A package that appears in a lockfile but was
   NOT observed in the eBPF trace MUST NOT be added to the
   SBOM. In scan mode, an external source MAY resolve what the
   scanned evidence declares (for example, a registry's
   dependency graph for a declared dependency, or a pinned
   package set's closure), and constraint 2 applies to every
   component it adds.
2. Data from external sources MUST be annotated with its
   provenance (e.g., "relationship from Cargo.lock",
   "license from deps.dev") per Principle X (Transparency).
3. External source unavailability MUST NOT prevent SBOM
   generation. The tool MUST degrade gracefully with
   transparency annotations noting missing enrichment.
4. In trace mode, the eBPF trace remains the authoritative
   source for dependency discovery; in scan mode, the scanned
   evidence is. External sources provide context or resolve
   what that evidence declares; they are not authority.

**Rationale**: The eBPF trace tells us *what was fetched*.
Lockfiles and databases tell us *how those fetches relate to
each other* and *what we know about them*. Combining both
produces SBOMs with the dependency trees that downstream
tools expect, without compromising the trace-first trust
model. This closes the dependency-tree gap with tools like
syft and trivy while maintaining waybill's core advantage
of build-time observation.

## Strict Boundaries

These constraints are non-negotiable and MUST NOT be
circumvented by feature flags, configuration options, or
optional modes. A boundary that names the mode it governs
(Operating Modes) states its own scope; that scope is part of
the boundary, not an exemption from it:

1. **No lockfile-based dependency discovery in trace mode.**
   A trace-mode SBOM MUST NOT use lockfiles or manifests as a
   source of dependency discovery. If the eBPF trace produces
   no data, the tool fails closed (Principle III) and MUST NOT
   degrade into a scan. Lockfiles MAY be read for correlation
   or enrichment only (dependency relationships, metadata) per
   Principle XII — but MUST NOT introduce components not
   observed in the trace. Scan mode reads manifests and
   lockfiles as its evidence; its documents MUST be labelled as
   scans (Operating Modes) and never presented as build
   observations. Scoped to trace mode in 4.0.0.

2. **No MITM proxy.** All network observation MUST remain in
   eBPF `uprobes`. Certificate injection, proxy servers, and
   traffic interception outside eBPF are forbidden.

3. **No first-party C, no dynamic linkage against host C
   libraries.** waybill MUST NOT author C — not in the main
   codebase, not in build scripts, not in the eBPF programs; the
   `aya` crate provides all kernel compatibility. Third-party
   crates MAY vendor and compile C under the conditions set out in
   Principle I, but released binaries MUST NOT gain a dynamic-link
   dependency on any C library beyond the platform baseline.
   Narrowed from "No C code" in 3.0.0.

4. **No `.unwrap()` in production.** Test code may use
   `.unwrap()` for brevity; production code MUST use proper
   error propagation (Principle IV).

5. **No file-tier duplicates in default mode.** File-tier
   emission (milestone 133) MUST NOT introduce duplicate
   components in the default `--file-inventory=orphan` mode.
   The FR-011 hybrid dedupe (path coverage from package-tier
   components' `evidence.occurrences[].location` field OR hash
   coverage from binary-tier components' `hashes[]` SHA-256
   entries) MUST suppress every file already claimed by a
   package or binary reader. The `--file-inventory=full` flag
   is an explicit override that bypasses the dedupe; full-mode
   SBOMs MUST carry a document-level
   `waybill:file-inventory-mode = "full"` annotation
   (CycloneDX `metadata.properties[]`, SPDX 2.3 / SPDX 3
   document-scope `Annotation`) so consumers can detect the
   override at parse time and filter the file-tier set when
   the duplication is unwanted. Added 1.5.0 per milestone
   133.

## Development Workflow

### Build & Test Commands

| Action | Command |
|--------|---------|
| Build eBPF kernel program | `cargo xtask ebpf` |
| Build user-space application | `cargo build --release` |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` |
| Format check | `cargo fmt -- --check` |
| Unit tests | `cargo nextest run --workspace` (doctests: `cargo test --workspace --doc`) |
| Run (requires root) | `sudo RUST_LOG=info target/release/waybill scan --target-pid <PID>` |

### Pre-PR Verification (MANDATORY)

Before opening or updating ANY pull request, the author MUST run all
four of the following commands locally and confirm each passes clean —
not one, not a subset, ALL FOUR:

| Step | Command | Passing condition |
|------|---------|-------------------|
| 1 | `cargo clippy --workspace --all-targets -- -D warnings` | Zero errors and zero warnings |
| 2 | `cargo clippy -p waybill --no-default-features -- -D warnings` | Zero errors and zero warnings: the build without default features (no registry pull) compiles (#2265) |
| 3 | `cargo nextest run --workspace --no-fail-fast --color never` | The run ends with `Summary [ … ] N tests run: N passed[ (S slow)][, K skipped]`, N ≥ 1, naming no failed, timed-out or leaky test |
| 4 | `cargo test --workspace --doc` | Every doctest suite reports `ok. N passed; 0 failed` |

These are the exact commands CI's Linux lane executes
(`.github/workflows/ci.yml`), on the exact compiler. The macOS test
parts run step 3 as `--lib --test '*'`, all but the waybill binary's
unit tests (spec 2024), and the Windows lane runs clippy and
`scan_windows_smoke`. **No row names a toolchain**, so all
resolve through `rust-toolchain.toml`. They carried `+stable` until
issue #1189: `cargo +stable` is a rustup dispatch that overrides the
pin, so the gate ran on whatever the stable channel resolved to that
day — 1.99.0 locally and in CI while the pin said 1.98.1. Three
doctest targets failed with `error[E0514]: found crate ... compiled by
an incompatible version of rustc`, and the tree had to be cleaned and
rebuilt. A `+toolchain` argument in any row MUST NOT be
reintroduced; it is the one edit that can make the first sentence of
this paragraph false again. Step 3 carries `--no-fail-fast` because
without it nextest stops at the first failing test, and the
row's passing condition cannot be observed for suites that never ran.
Note that the Build & Test Commands quick-reference immediately above
documents a related-but-not-identical clippy invocation
(`cargo clippy --all-targets --all-features -- -D warnings`) intended
for thorough local linting that exercises feature-gated code. Both
must pass for a PR to merge cleanly; the flag-set difference
(`--all-features` vs `--workspace`) is intentional. Do not
"harmonize" the two commands without updating both this table and the
quick-reference together.
`cargo test -p <crate>` alone is INSUFFICIENT because it skips clippy
and skips cross-crate targets. Specifically, the `clippy::unwrap_used`
deny at the `waybill-cli` crate root (Principle IV) is enforced by
clippy's `--all-targets` inside `#[cfg(test)]` modules too; any test
module using `.unwrap()` MUST be guarded with
`#[cfg_attr(test, allow(clippy::unwrap_used))]` on the `mod tests`
item, matching the convention used throughout `waybill-cli/src/trace/`.

A PR that has not passed all four commands locally MUST NOT be opened or
pushed for review. A passing per-crate `cargo test` is not evidence of
CI-readiness and MUST NOT be cited as such in the PR description.

### Async Runtime

The `tokio` async runtime MUST be used for:

- Reading from the eBPF ring buffer (`BPF_MAP_TYPE_RINGBUF`).
- Querying `deps.dev` and `PurlDB` APIs for PURL resolution.
- Concurrent event processing.

### eBPF Specifics

- Attach programs to `cgroup` v2 for process isolation.
- Use `BPF_MAP_TYPE_BLOOM_FILTER` for in-kernel event
  deduplication.
- Use `BPF_MAP_TYPE_RINGBUF` (not perf buffer) for
  kernel-to-user data delivery.

## Governance

This constitution is the authoritative source of
non-negotiable project constraints. It supersedes informal
conventions, PR comments, and ad-hoc decisions.

**Amendment procedure**:

1. Propose the change in a dedicated PR with a clear
   rationale.
2. Update this document and increment the version per
   semantic versioning:
   - MAJOR: Principle removed, redefined, or made
     incompatible with prior interpretation.
   - MINOR: New principle or section added, or existing
     guidance materially expanded.
   - PATCH: Wording clarification, typo fix, or
     non-semantic refinement.
3. All active plans and specs MUST be reviewed for
   consistency with the amended constitution before merge.

**Compliance**: Every PR and code review MUST verify that
changes do not violate any principle. Violations require
either a code fix or a constitution amendment — never silent
deviation.

**Version**: 5.3.0 | **Ratified**: 2026-04-15 | **Last Amended**: 2027-01-02
