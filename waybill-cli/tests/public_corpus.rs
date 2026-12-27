//! Milestone 195 — Public SBOM Regression Corpus.
//!
//! Opt-in cargo integration test suite that scans a set of public
//! upstream repositories and container images with the released
//! `waybill` binary and asserts a hybrid two-layer invariant model
//! per target: (1) coarse Rust-defined assertions with class-of-bug-
//! oriented diagnostics; (2) full-SBOM byte-identity golden diff.
//!
//! Gated behind `WAYBILL_RUN_PUBLIC_CORPUS=1` — the default
//! `cargo test` / `./scripts/pre-pr.sh` invocation MUST NOT clone
//! corpus repos or pull corpus images. Nightly CI and manual
//! `workflow_dispatch` are the primary invocation paths per Q2 spec
//! clarification.
//!
//! See `specs/195-public-corpus-fixtures/` for the full spec /
//! plan / research / data-model / contracts / quickstart.

#![cfg_attr(test, allow(clippy::unwrap_used))]

#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use corpus_harness_195::harness::{
    env_gate, scan_target, skip_oci_gate, update_goldens_gate, FailureFormat,
};
use corpus_harness_195::layer2_golden::{compare_golden, golden_path};
use corpus_harness_195::manifest::{Ecosystem, SourceKind, TARGETS};

/// Skeleton test — proves the `public_corpus` test binary compiles
/// end-to-end from the very first commit and that the env-gate
/// helper is wired.
#[test]
fn env_gate_skips_when_unset() {
    // Paranoia test — if `WAYBILL_RUN_PUBLIC_CORPUS` is not exactly
    // "1", the harness MUST NOT invoke `scan_target`. This test runs
    // even in the default cargo lane; it MUST NOT do any network I/O.
    let expected_gated = std::env::var("WAYBILL_RUN_PUBLIC_CORPUS").as_deref() == Ok("1");
    assert_eq!(env_gate(), expected_gated);
}

// -----------------------------------------------------------------------
// Per-target tests
// -----------------------------------------------------------------------

fn find_target(name: &str) -> &'static corpus_harness_195::manifest::CorpusTarget {
    TARGETS
        .iter()
        .find(|t| t.name == name)
        .unwrap_or_else(|| panic!("m195: no target named {name} in TARGETS manifest"))
}

/// One post-scan layer: a check over the emitted documents that
/// either passes or produces a diagnostic. Boxed so the sequence can
/// be driven as data — see `run_layers`.
type Layer<'a> = Box<dyn FnMut() -> Result<(), String> + 'a>;

/// The post-scan sequence: the layers that precede the golden write,
/// then the write itself.
///
/// #1286 — in regen mode the write MUST be reachable from a failing
/// earlier layer. It was not. Every pre-write layer panicked, so a
/// target that failed its invariant gate never reached the write, and
/// the `corpus-goldens-regen` artifact then held the *committed* bytes
/// for exactly the target whose goldens needed regenerating: 51 files
/// present, `Upload regenerated goldens = success`, 0 of 51 differing
/// — a result indistinguishable from a change that moves no goldens.
/// Run 40401082720 against 40402280880, same branch, one commit apart.
///
/// It also made the refresh circular. A stale declaration blocked the
/// regeneration that would have made the declaration unnecessary, so
/// #1272 needed two dispatches and two commits to get through it.
///
/// Outside regen mode nothing changes: the first failing layer stops
/// the sequence, the write never runs, and the reported message is
/// that layer's own, verbatim.
///
/// This is a driver over closures rather than a straight-line sequence
/// inside `run_target` because the property at stake is an ordering
/// one, and an ordering inside `run_target` can only be observed by
/// dispatching the corpus lane. An ordering asserted only by a
/// dispatch is asserted nowhere a reviewer can run.
fn run_layers(regen: bool, pre: &mut [Layer<'_>], write: &mut Layer<'_>) -> Result<(), String> {
    let mut deferred: Option<String> = None;
    for layer in pre.iter_mut() {
        if let Err(diagnostic) = layer() {
            if !regen {
                return Err(diagnostic);
            }
            // Stop at the first failure even in regen mode. The later
            // layers read the same documents, and running them after one
            // has already reported those documents malformed widens the
            // exposure to an expectation that panics instead of
            // returning — which would skip the write again, the very
            // thing this exists to prevent.
            deferred = Some(diagnostic);
            break;
        }
    }
    write()?;
    match deferred {
        None => Ok(()),
        Some(diagnostic) => Err(format!(
            "{diagnostic}\n\nThis target's goldens WERE regenerated before this was reported, \
             so they are present in the `corpus-goldens-regen` artifact rather than missing \
             from it (#1286). Whether the artifact is complete overall is the \
             `Assert every target regenerated its goldens` step's answer, not this one's."
        )),
    }
}

/// The universal semantic-invariant layer (milestone 1155).
///
/// Every catalogued invariant is evaluated against this target's
/// freshly emitted documents, and all failing cells are reported
/// together rather than stopping at the first — a `Result` cannot
/// express a matrix, which is why this layer has its own outcome
/// type. An undeclared failure fails the lane; a declared one with
/// the declared kind passes, whatever its count.
///
/// The same matrix also runs hermetically over the committed goldens
/// in the default `cargo test` lane
/// (`invariants::tests::golden_matrix_is_evaluable_and_gated`). The
/// two are complementary: the goldens catch a refresh that imports a
/// defect, this path catches a defect before a refresh can hide it.
fn invariant_layer(target_name: &str, sboms: &corpus_harness_195::harness::EmittedSboms) -> Result<(), String> {
    use corpus_harness_195::invariants;
    let cells = invariants::evaluate_target(target_name, sboms);
    let declarations = invariants::declarations::load();
    let errors = invariants::declarations::validate(&declarations);
    if !errors.is_empty() {
        return Err(format!(
            "invariant-declarations.toml is invalid, so no cell can be trusted:\n  {}",
            errors.join("\n  ")
        ));
    }
    // `build_for_target`, not `build`: FR-006a's applicability floor
    // is a corpus-wide rule, and an invariant can legitimately be
    // not-applicable here while applying elsewhere. Reporting it
    // per-target printed "N lane failure(s)" for targets that had
    // none, on every target.
    let report = invariants::report::build_for_target(cells, &declarations);
    println!("{}", report.console());
    let failures = report.lane_failures();
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} invariant cell(s) failed for {}:\n  {}\n\nEach is either a defect to fix \
         or a cell to declare in \
         waybill-cli/tests/corpus_harness_195/invariant-declarations.toml with a \
         written reason. See docs/reference/sbom-invariants.md for the diagnostic.",
        failures.len(),
        target_name,
        failures.join("\n  ")
    ))
}

/// Layer 2 — full-SBOM byte-identity golden diff, or the golden write
/// when regen mode is on.
///
/// Every format is compared before reporting, and all failures are
/// reported together. Panicking on the first one aborts the test
/// before the later formats are ever compared, which has two costs:
/// a reviewer fixing CDX drift only discovers SPDX drift on the next
/// run, and — the reason this changed — the lane cannot demonstrate
/// that the SPDX comparisons execute at all, because a CDX failure
/// always preempts them. Milestone 840 T024 requires exactly that
/// demonstration: a format whose comparison silently no-ops must not
/// be able to hide behind the other two.
/// Spec 1542: how many times each target is scanned (`WAYBILL_CORPUS_REPEAT`,
/// default 1, meaning no repeat check).
fn corpus_repeat() -> usize {
    std::env::var("WAYBILL_CORPUS_REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(1)
}

fn determinism_layer(
    target: &corpus_harness_195::manifest::CorpusTarget,
    first: &corpus_harness_195::harness::EmittedSboms,
    repeat: usize,
) -> Result<(), String> {
    use corpus_harness_195::layer2_golden::masked_difference;
    for scan in 1..repeat {
        let again = scan_target(target).map_err(|e| format!("{e}"))?;
        for (name, a, b) in [
            ("CycloneDX", &first.cdx, &again.cdx),
            ("SPDX 2.3", &first.spdx_2_3, &again.spdx_2_3),
            ("SPDX 3", &first.spdx_3, &again.spdx_3),
        ] {
            if let Some(d) = masked_difference(a, b) {
                let class = if d.starts_with("order-only") { "nondeterministic-order" } else { "nondeterministic-output" };
                return Err(format!(
                    "class: {class}\n{name} differs between scan 1 and scan {} of {}: {d}",
                    scan + 1,
                    target.name
                ));
            }
        }
    }
    // Positive evidence that the comparison ran: a silent pass cannot be
    // told from a layer that never executed.
    if repeat >= 2 {
        println!("determinism: {}: {repeat} scans, identical after masking in all 3 formats", target.name);
    }
    Ok(())
}

fn layer2_golden(
    target_name: &str,
    sboms: &corpus_harness_195::harness::EmittedSboms,
    regen: bool,
) -> Result<(), String> {
    let mut failures = Vec::new();
    for fmt in [FailureFormat::Cdx, FailureFormat::Spdx23, FailureFormat::Spdx3, FailureFormat::OpenVex] {
        if let Err(fail) = compare_golden(target_name, fmt, sboms) {
            failures.push(format!("{fail}"));
        }
    }
    if !failures.is_empty() {
        // Spec 2018: a target with an OpenVEX sidecar (written now, or a
        // committed golden) compares it as a fourth format.
        let compared = 3 + usize::from(
            sboms.openvex.is_some() || golden_path(target_name, FailureFormat::OpenVex).exists(),
        );
        return Err(format!(
            "{} of {compared} formats drifted for {}:\n\n{}",
            failures.len(),
            target_name,
            failures.join("\n\n"),
        ));
    }
    if regen {
        // #1286 — the positive signal, per target. A target that never
        // reached this point cannot print it, which is what lets the lane
        // name a target whose goldens are missing from the artifact
        // instead of shipping an artifact that only looks complete.
        println!("{}", regen_written_line(target_name));
    }
    Ok(())
}

/// The one line `.github/workflows/public-corpus.yml` greps to learn
/// which targets regenerated their goldens.
///
/// A function rather than an inline `format!` so the wording lives in
/// exactly one place, and so
/// `issue_1286_write_ordering::the_workflow_greps_the_line_this_harness_prints`
/// can assert that the workflow's pattern still matches what this
/// produces. Reword it freely; that test says whether the workflow
/// followed.
fn regen_written_line(target_name: &str) -> String {
    format!("corpus-regen: {target_name}: goldens written for all 3 formats")
}

fn run_target(name: &str) {
    if !env_gate() {
        println!("skipping {name}: WAYBILL_RUN_PUBLIC_CORPUS not set");
        return;
    }
    let target = find_target(name);
    // WAYBILL_CORPUS_SKIP_OCI gate for image targets.
    if matches!(&target.source, SourceKind::OciImage { .. }) && skip_oci_gate() {
        println!("skipping {name}: WAYBILL_CORPUS_SKIP_OCI set");
        return;
    }
    let sboms = match scan_target(target) {
        Ok(s) => s,
        Err(infra_err) => panic!("{infra_err}"),
    };
    let regen = update_goldens_gate();
    let repeat = corpus_repeat();
    let mut pre: Vec<Layer> = vec![
        // Spec 1542 (#1600) — the same target, scanned again, gives the same
        // documents after masking, array order included. Off unless
        // `WAYBILL_CORPUS_REPEAT` is 2 or more: it multiplies the scan cost.
        Box::new(|| determinism_layer(target, &sboms, repeat)),
        // Layer 0 — document integrity, identical for every target (#980).
        //
        // Runs before the per-target tripwires because what it catches is not
        // ecosystem-specific: any pass that rewrites a component identity after
        // the dependency edges are built disconnects that component, in every
        // format, without either format raising an error. Schema validation
        // cannot see this class — CycloneDX has no referential-integrity rule
        // for `bom-ref`, and SPDX drops the relationship rather than dangling it.
        Box::new(|| {
            corpus_harness_195::expectations::layer0_document_integrity(target.name, &sboms)
                .map_err(|fail| format!("{fail}"))
        }),
        // Per-target expectations — fast-fail with class-of-bug diagnostic.
        Box::new(|| (target.expectations)(&sboms).map_err(|fail| format!("{fail}"))),
        Box::new(|| invariant_layer(target.name, &sboms)),
    ];
    let mut write: Layer = Box::new(|| layer2_golden(target.name, &sboms, regen));
    if let Err(diagnostic) = run_layers(regen, &mut pre, &mut write) {
        panic!("{diagnostic}");
    }
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_go_cobra() {
    run_target("go-cobra");
}

// #879 — the first multi-module Go target (29 modules). See
// `expectations::go_opentelemetry_expectations`.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_go_opentelemetry() {
    run_target("go-opentelemetry");
}

// The `--nix-closure` target. Runs without `--offline` — the one exception,
// see `manifest::ScanMode::NixClosure`. Needs `nix` on PATH.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_nix_closure_moat() {
    run_target("nix-closure-moat");
}

// Milestone 1423 — the runtime-closure path against cache.nixos.org.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_nix_closure_shellcheck() {
    run_target("nix-closure-shellcheck");
}

// Feature 1283 — import-from-derivation allowed (`--nix-allow-ifd`), scored
// against the committed `recall-truth.json`. Linux-only like moat: the truth
// and the goldens are x86_64-linux, and slacklinker does not build on darwin.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_nix_closure_slack_web() {
    run_target("nix-closure-slack-web");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_nix_closure_openai() {
    run_target("nix-closure-openai");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_nix_closure_slacklinker() {
    run_target("nix-closure-slacklinker");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_rust_ripgrep() {
    run_target("rust-ripgrep");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_npm_express() {
    run_target("npm-express");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_python_flask() {
    run_target("python-flask");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_maven_guice() {
    run_target("maven-guice");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_image_postgres16() {
    run_target("image-postgres16");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_pants_example_python() {
    run_target("pants-example-python");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_pants_example_django() {
    run_target("pants-example-django");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_pants_example_jvm() {
    run_target("pants-example-jvm");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_pants_clojure_polyglot() {
    run_target("pants-clojure-polyglot");
}

// pants-example-jvm intentionally omitted — see manifest.rs comment.

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_pants_example_golang() {
    run_target("pants-example-golang");
}

#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_pants_example_javascript() {
    run_target("pants-example-javascript");
}

// #898 — the first Haskell target in either corpus. Its absence is what let
// the #891 defects live, and the gap recurred as #937, #936, #938 and #943
// inside one week, each found by scanning a repository by hand rather than by
// a gate. See `expectations::haskell_aeson_expectations` for the four tripwires.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_haskell_aeson() {
    run_target("haskell-aeson");
}

// #969 — the first corpus target that exercises nixpkgs-backed Haskell
// version resolution. `haskell-aeson` has no `flake.lock`, so the whole #947
// path was uncovered: all four of its defects were found by hand or by CI,
// none by a test. This target's `flake.lock` has `original.ref` set with no
// `original.rev`, and `locked.rev` present — the ordinary shape, and exactly
// what the #947 gate rejected. It would have failed on its first CI run.
// See `expectations::haskell_language_server_expectations` for the five
// tripwires.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_haskell_language_server() {
    run_target("haskell-language-server");
}

// The SECOND nixpkgs-resolving Haskell target. Until it existed,
// `haskell-language-server` was the only one, so every claim about nixpkgs
// Haskell resolution — including "agrees with `nix eval` on every component"
// after #1032 and #1033 — described one project rather than waybill.
//
// Chosen for a different pinned nixpkgs revision, a different `cabal.project`
// shape (`packages: code/*/*.cabal`, the glob arm of #1032 that no other
// target exercises), and a large transitive population, which is where
// #1033's defect lived and where waybill's disagreement detector still does
// not reach. See `expectations::haskell_security_advisories_expectations`.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_haskell_security_advisories() {
    run_target("haskell-security-advisories");
}

// #1677 — hpack monorepos for #1673–#1676. See the comment above
// `hpack-hs-opentelemetry` in `corpus_harness_195/manifest.rs`.

// #1673: anchors from an `!include`d file, as committed.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_hpack_hs_opentelemetry() {
    run_target("hpack-hs-opentelemetry");
}

// #1673 with the hpack-generated `.cabal` removed (`Prepare::RemoveHpackGeneratedCabal`).
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_hpack_hs_opentelemetry_no_generated_cabal() {
    run_target("hpack-hs-opentelemetry-no-generated-cabal");
}

// #1674: YAML merge keys, including a duplicate `<<`, as committed.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_hpack_lootbox() {
    run_target("hpack-lootbox");
}

// #1674 with the hpack-generated `.cabal` removed.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_hpack_lootbox_no_generated_cabal() {
    run_target("hpack-lootbox-no-generated-cabal");
}

// #1673's partial arm: `!include` that reads partially.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_hpack_hs_temporal_sdk() {
    run_target("hpack-hs-temporal-sdk");
}

// #1675: every `package.yaml` unread, as committed.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_hpack_ogmios() {
    run_target("hpack-ogmios");
}

// #1675 with the hpack-generated `.cabal` removed: no Haskell component survives.
#[test]
#[ignore = "public-corpus target: needs WAYBILL_RUN_PUBLIC_CORPUS=1 and a populated corpus cache. Ignored rather than silently early-returning: a gated test that prints `skipping` and reports `ok` is indistinguishable from one that compared goldens, and a green local run then implies corpus coverage it does not have. CI passes --include-ignored. See #918."]
fn corpus_hpack_ogmios_no_generated_cabal() {
    run_target("hpack-ogmios-no-generated-cabal");
}

// -----------------------------------------------------------------------
// US4 — byte-identity across two consecutive runs (opt-in-within-opt-in)
// -----------------------------------------------------------------------

#[test]
fn byte_identity_across_two_runs() {
    if !env_gate() {
        println!("skipping: WAYBILL_RUN_PUBLIC_CORPUS not set");
        return;
    }
    if std::env::var("WAYBILL_RUN_BYTE_IDENTITY_SUITE").as_deref() != Ok("1") {
        println!("skipping: WAYBILL_RUN_BYTE_IDENTITY_SUITE not set (this test doubles corpus wall-clock)");
        return;
    }
    // Pick one lightweight target (go-cobra) — running all 6 twice
    // exceeds SC-005's 30-min budget.
    let target = find_target("go-cobra");
    let first = scan_target(target).expect("first scan");
    let second = scan_target(target).expect("second scan");
    let a = std::fs::read(&first.paths.cdx).expect("read first cdx");
    let b = std::fs::read(&second.paths.cdx).expect("read second cdx");
    assert_eq!(
        a, b,
        "m195 SC-006 violation — two consecutive scans of {} produced non-byte-identical CDX output",
        target.name
    );
}

// Silence unused-import warnings when the manifest is not fully populated.
#[allow(dead_code)]
fn _unused_hint_for_ecosystem() -> Ecosystem {
    Ecosystem::Go
}

// -----------------------------------------------------------------------
// #1286 — the ordering property, asserted where a reviewer can run it
// -----------------------------------------------------------------------
//
// These run in the default `cargo test` lane. They do no I/O and need no
// corpus cache: the layers are fakes that record whether they were called.
// What they pin is the order `run_layers` calls them in, which is the
// whole of the defect — the golden write was unreachable from a failing
// earlier layer, and that was observable only by dispatching the corpus
// lane and then diffing the uploaded artifact against the committed tree.
mod issue_1286_write_ordering {
    use super::{run_layers, Layer};
    use std::cell::Cell;

    /// A layer that records whether it ran and returns a fixed outcome.
    struct Fake {
        ran: Cell<bool>,
        outcome: Option<&'static str>,
    }

    impl Fake {
        fn pass() -> Self {
            Self { ran: Cell::new(false), outcome: None }
        }
        fn fail(msg: &'static str) -> Self {
            Self { ran: Cell::new(false), outcome: Some(msg) }
        }
        fn layer(&self) -> Layer<'_> {
            Box::new(move || {
                self.ran.set(true);
                match self.outcome {
                    None => Ok(()),
                    Some(m) => Err(m.to_string()),
                }
            })
        }
    }

    /// Outside regen mode, a failing layer stops the sequence: the write
    /// never runs and the message is that layer's own, unchanged. This is
    /// the pre-#1286 behaviour, and it must stay exactly that — the fix is
    /// scoped to regen mode.
    #[test]
    fn verify_mode_stops_at_the_failing_layer_and_does_not_write() {
        let (a, b) = (Fake::pass(), Fake::fail("layer b says no"));
        let write = Fake::pass();
        let mut pre: Vec<Layer> = vec![a.layer(), b.layer()];
        let mut w = write.layer();

        let verdict = run_layers(false, &mut pre, &mut w);

        assert_eq!(
            verdict.expect_err("a failing layer must fail the lane"),
            "layer b says no",
            "the diagnostic must be the layer's own, with nothing appended"
        );
        assert!(a.ran.get() && b.ran.get(), "both layers up to the failure must run");
        assert!(!write.ran.get(), "the write must not run when a layer failed in verify mode");
    }

    /// The defect. In regen mode a failing layer must still reach the
    /// write, and the reported diagnostic must say so — otherwise the
    /// artifact is complete but the maintainer has no way to know it.
    #[test]
    fn regen_mode_writes_goldens_before_reporting_the_failure() {
        let failing = Fake::fail("I3 / rust-ripgrep: StaleDeclaration");
        let write = Fake::pass();
        let mut pre: Vec<Layer> = vec![failing.layer()];
        let mut w = write.layer();

        let verdict = run_layers(true, &mut pre, &mut w);

        assert!(write.ran.get(), "#1286: regen mode must reach the golden write");
        let diagnostic = verdict.expect_err("the failure must still fail the lane");
        assert!(
            diagnostic.contains("I3 / rust-ripgrep: StaleDeclaration"),
            "the original diagnostic must survive: {diagnostic}"
        );
        assert!(
            diagnostic.contains("WERE regenerated"),
            "the diagnostic must state that the goldens were written, since the artifact \
             looks identical either way: {diagnostic}"
        );
    }

    /// The positive control. Without it, a `run_layers` that always
    /// returned `Err` after writing would satisfy the test above, and a
    /// regen dispatch would fail on every target while reporting that the
    /// goldens were written.
    #[test]
    fn regen_mode_with_no_failures_writes_and_passes() {
        let (a, b) = (Fake::pass(), Fake::pass());
        let write = Fake::pass();
        let mut pre: Vec<Layer> = vec![a.layer(), b.layer()];
        let mut w = write.layer();

        let verdict = run_layers(true, &mut pre, &mut w);

        assert!(verdict.is_ok(), "a clean regen run must pass: {verdict:?}");
        assert!(a.ran.get() && b.ran.get() && write.ran.get(), "every layer must run");
    }

    /// Regen mode stops at the FIRST failing layer, same as verify mode.
    /// The exposure to a later layer that panics instead of returning is
    /// therefore unchanged by this fix — a panic there would skip the
    /// write again.
    #[test]
    fn regen_mode_does_not_run_layers_after_the_first_failure() {
        let (first, second) = (Fake::fail("first"), Fake::pass());
        let write = Fake::pass();
        let mut pre: Vec<Layer> = vec![first.layer(), second.layer()];
        let mut w = write.layer();

        let verdict = run_layers(true, &mut pre, &mut w);

        assert!(verdict.is_err());
        assert!(first.ran.get(), "the first layer must run");
        assert!(!second.ran.get(), "no layer after the first failure may run");
        assert!(write.ran.get(), "the write must still run");
    }

    /// A write that itself fails is reported as the write's own failure,
    /// not wrapped in the deferred-failure note — a golden drift and a
    /// stale declaration are different problems and the message must not
    /// claim goldens were written when they were not.
    #[test]
    fn a_failing_write_reports_its_own_diagnostic() {
        let failing = Fake::fail("stale declaration");
        let write = Fake::fail("3 of 3 formats drifted");
        let mut pre: Vec<Layer> = vec![failing.layer()];
        let mut w = write.layer();

        let verdict = run_layers(true, &mut pre, &mut w);

        let diagnostic = verdict.expect_err("a failing write must fail the lane");
        assert_eq!(
            diagnostic, "3 of 3 formats drifted",
            "the write's own diagnostic, with no claim that goldens were written"
        );
    }
}

// -----------------------------------------------------------------------
// #1286 — the harness and the workflow must agree on one literal
// -----------------------------------------------------------------------
mod issue_1286_log_contract {
    use super::regen_written_line;

    /// The workflow learns which targets regenerated by grepping the log
    /// for a line this harness prints. Nothing connected the two: a
    /// reword here left the workflow matching nothing, which it reports as
    /// "every target is missing" — loud, but pointing at the wrong thing.
    ///
    /// So read the pattern out of the workflow and run it against a line
    /// this harness actually produces. Extracting the pattern rather than
    /// restating it is the point; a copy of the regex in this file would
    /// drift from the workflow exactly as the `println!` did.
    #[test]
    fn the_workflow_greps_the_line_this_harness_prints() {
        let workflow = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("waybill-cli has a parent")
            .join(".github/workflows/public-corpus.yml");
        let yaml = std::fs::read_to_string(&workflow)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", workflow.display()));

        // The `grep -oE '<pattern>'` line that mentions corpus-regen.
        let pattern = yaml
            .lines()
            .find(|l| l.contains("grep -oE") && l.contains("corpus-regen"))
            .and_then(|l| {
                let after = l.split_once("grep -oE '")?.1;
                after.split_once('\'').map(|(p, _)| p.to_string())
            })
            .unwrap_or_else(|| {
                panic!(
                    "no `grep -oE '<pattern>'` line mentioning corpus-regen in {}. \
                     Either the workflow stopped reading this line — in which case the lane \
                     can no longer tell an incomplete goldens artifact from a complete one \
                     (#1286) — or the step was reworded and this test needs to follow.",
                    workflow.display()
                )
            });

        let re = regex::Regex::new(&pattern)
            .unwrap_or_else(|e| panic!("the workflow's pattern {pattern:?} is not a regex: {e}"));

        // A real target name, hyphenated, as `TARGETS` spells them.
        let line = regen_written_line("rust-ripgrep");
        assert!(
            re.is_match(&line),
            "the workflow greps {pattern:?}, which does not match the line this harness \
             prints: {line:?}. The lane would then report every target as missing its \
             goldens. Keep them in step."
        );

        // And the captured name must be the target's, not a prefix of it:
        // `[a-z0-9-]+` is greedy but a pattern anchored too loosely could
        // match `corpus-regen: rust` out of `rust-ripgrep`.
        let matched = re.find(&line).expect("just asserted it matches").as_str();
        assert!(
            matched.contains("rust-ripgrep"),
            "the pattern matched {matched:?}, which does not carry the whole target name — \
             the workflow's sed would then extract a truncated name and report a target \
             that does not exist as missing"
        );
    }
}

/// Spec 1541 FR-001 probe: the I7 population of a document a CI run
/// produced, measured with the corpus harness's own I7 functions (nested
/// components included, containment as reachability, since T007),
/// so nothing here re-derives reachability. Ignored; run with
/// `WAYBILL_I7_PROBE_DOC=<cdx.json> cargo test --test public_corpus
/// probe_i7_on_document -- --ignored --nocapture`.
#[test]
#[ignore]
fn probe_i7_on_document() {
    use corpus_harness_195::invariants::checks::orphan_explained::{
        cdx_components_with_containers, is_explained, reachable_with_containment,
    };
    use corpus_harness_195::invariants::checks::{
        cdx_component_ref, cdx_components, cdx_doc_prop, cdx_prop, cdx_subject_ref,
    };
    use std::collections::BTreeMap;
    let Ok(path) = std::env::var("WAYBILL_I7_PROBE_DOC") else { return };
    let cdx: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let top = cdx_components(&cdx);
    let mut nested = 0usize;
    let mut stack: Vec<&serde_json::Value> = top.iter().flat_map(|c| c["components"].as_array().into_iter().flatten()).collect();
    while let Some(c) = stack.pop() {
        nested += 1;
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    let root = cdx_subject_ref(&cdx).unwrap_or_default().to_string();
    let reachable = reachable_with_containment(&cdx);
    let mut unreachable = 0usize;
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    let mut explained_by: BTreeMap<String, usize> = BTreeMap::new();
    for (c, _) in cdx_components_with_containers(&cdx) {
        let Some(r) = cdx_component_ref(c) else { continue };
        if r == root || reachable.contains(r) {
            continue;
        }
        unreachable += 1;
        if is_explained(c) {
            let how = if cdx_prop(c, "waybill:component-tier") == Some("file") {
                "file-tier".to_string()
            } else if let Some(r) = cdx_prop(c, "waybill:orphan-reason") {
                format!("orphan-reason={r}")
            } else if cdx_prop(c, "waybill:unresolved-reason").is_some() {
                "unresolved-reason".to_string()
            } else {
                "other-marker".to_string()
            };
            *explained_by.entry(how).or_default() += 1;
            continue;
        }
        let purl_type = c["purl"].as_str().and_then(|p| p.strip_prefix("pkg:")).and_then(|p| p.split('/').next()).unwrap_or("none");
        let files = cdx_prop(c, "waybill:source-files").unwrap_or("");
        let test_path = ["/test/", "/tests/", "/testdata/", "/unittests/", "/test-data/", "/inputs/"].iter().any(|t| files.contains(t));
        let key = format!(
            "{purl_type} type={} tier={} mech={} test_path={test_path}",
            c["type"].as_str().unwrap_or("?"),
            cdx_prop(c, "waybill:sbom-tier").unwrap_or("-"),
            cdx_prop(c, "waybill:source-mechanism").unwrap_or("-"),
        );
        println!("UNEXPLAINED {} files={}", c["purl"].as_str().unwrap_or("-"), files);
        *by_kind.entry(key).or_default() += 1;
    }
    println!("document: {path}");
    println!("graph-completeness: {:?}", cdx_doc_prop(&cdx, "waybill:graph-completeness"));
    println!("graph-completeness-reason: {:?}", cdx_doc_prop(&cdx, "waybill:graph-completeness-reason"));
    println!("top-level components: {}, nested: {nested}", top.len());
    println!("I7 unreachable (all components, dependency edges and containment): {unreachable}");
    println!("I7 explained: {}", explained_by.values().sum::<usize>());
    for (k, n) in &explained_by {
        println!("  {n:5}  {k}");
    }
    println!("I7 unexplained: {}", by_kind.values().sum::<usize>());
    for (k, n) in &by_kind {
        println!("  {n:5}  {k}");
    }
    // FR-009: the same rows in the sibling SPDX documents, through the
    // parity extractors the format-parity gate uses.
    let sibling = |ext: &str| path.strip_suffix(".cdx.json").map(|stem| format!("{stem}{ext}"));
    let read = |p: Option<String>| -> Option<serde_json::Value> {
        serde_json::from_slice(&std::fs::read(p?).ok()?).ok()
    };
    if let (Some(s2), Some(s3)) = (read(sibling(".spdx23.json")), read(sibling(".spdx3.json"))) {
        for row in ["C45", "C104", "C105"] {
            let e = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == row).unwrap();
            let (a, b, c) = ((e.cdx)(&cdx), (e.spdx23)(&s2), (e.spdx3)(&s3));
            println!("FORMATS {row}: values={} spdx23_agrees={} spdx3_agrees={}", a.len(), a == b, a == c);
            if a != b || a != c {
                println!("  cdx={a:?}\n  spdx23={b:?}\n  spdx3={c:?}");
            }
        }
    }
}

/// Spec 1542 probe: compare documents a CI run produced, each against the
/// first, after the corpus masking (array order included). Ignored; run
/// with `WAYBILL_COMPARE_DOCS=<a.json>:<b.json>:… cargo test --test
/// public_corpus probe_compare_documents -- --ignored --nocapture`.
#[test]
#[ignore]
fn probe_compare_documents() {
    use corpus_harness_195::layer2_golden::masked_difference;
    let Ok(list) = std::env::var("WAYBILL_COMPARE_DOCS") else { return };
    let paths: Vec<&str> = list.split(':').filter(|p| !p.is_empty()).collect();
    let read = |p: &str| -> serde_json::Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    let first = read(paths[0]);
    println!("COMPARE base {}", paths[0]);
    for p in &paths[1..] {
        match masked_difference(&first, &read(p)) {
            None => println!("COMPARE same {p}"),
            Some(d) => println!("COMPARE DIFF {p}: {}", d.chars().take(400).collect::<String>()),
        }
    }
}
