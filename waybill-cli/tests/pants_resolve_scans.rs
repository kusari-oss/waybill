//! Spec 2023: the scans of the Pants resolve fixtures that the Pants test
//! files share, each run once.
//!
//! `pants_namespace_emission`, `pants_namespace_split`,
//! `pants_resolve_membership`, `pants_resolve_ownership`,
//! `pants_resolve_scoped_edges`, `pants_split_identity`,
//! `pants_split_identity_absence` and `pants_split_resolve` each scanned
//! these fixtures with the same arguments, unsplit or `--split=resolve`,
//! once per test. Their tests are now checks, in their own files, run by the
//! two tests here against one scan of each fixture; a failure names every
//! check that failed.

use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// `name` scanned unsplit, as CycloneDX.
fn scan(name: &str) -> serde_json::Value {
    let out = tempfile::tempdir().expect("tempdir");
    let path = out.path().join("actual.cdx.json");
    let status = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .args([
            "sbom",
            "scan",
            "--path",
            fixture(name).to_str().expect("fixture"),
            "--offline",
            "--format",
            "cyclonedx-json",
            "--output",
            path.to_str().expect("out"),
        ])
        .status()
        .expect("run waybill");
    assert!(status.success(), "scan failed for {name}: {status}");
    serde_json::from_slice(&std::fs::read(&path).expect("read")).expect("parse")
}

/// The unsplit CycloneDX document of each fixture the checks read.
pub(crate) struct Unsplit(Vec<(&'static str, serde_json::Value)>);

impl Unsplit {
    pub(crate) fn get(&self, name: &str) -> &serde_json::Value {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, d)| d)
            .unwrap_or_else(|| panic!("{name} is not one of the shared unsplit scans"))
    }
}

/// A `--split=resolve` run: its output directory and the documents in it.
pub(crate) struct Split {
    _dir: tempfile::TempDir,
    pub(crate) dir: PathBuf,
    /// Every `*.cdx.json` document, by file name, sorted.
    pub(crate) docs: Vec<(String, serde_json::Value)>,
    pub(crate) manifest: Option<serde_json::Value>,
}

/// `name` split by resolve, as CycloneDX.
fn split(name: &str) -> Split {
    let dir = tempfile::tempdir().expect("tempdir");
    let status = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .args([
            "sbom",
            "scan",
            "--path",
            fixture(name).to_str().expect("fixture"),
            "--offline",
            "--format",
            "cyclonedx-json",
            "--split=resolve",
            "--output-dir",
            dir.path().to_str().expect("outdir"),
        ])
        .status()
        .expect("run waybill");
    assert!(status.success(), "split failed for {name}: {status}");

    let mut docs = Vec::new();
    let mut manifest = None;
    for e in std::fs::read_dir(dir.path()).expect("read outdir") {
        let p = e.expect("entry").path();
        let f = p.file_name().expect("name").to_string_lossy().to_string();
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&p).expect("read")).expect("parse");
        if f == "split-manifest.json" {
            manifest = Some(v);
        } else if f.ends_with(".cdx.json") {
            docs.push((f, v));
        }
    }
    docs.sort_by(|a, b| a.0.cmp(&b.0));
    let path = dir.path().to_path_buf();
    Split { _dir: dir, dir: path, docs, manifest }
}

/// The resolve split of each fixture the checks read.
pub(crate) struct Splits(Vec<(&'static str, Split)>);

impl Splits {
    pub(crate) fn get(&self, name: &str) -> &Split {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, s)| s)
            .unwrap_or_else(|| panic!("{name} is not one of the shared splits"))
    }
}

const EDGES: &str = "pants_resolve_edges";
const DISCOVERED: &str = "pants_discovered_resolves";
const COLLISION: &str = "pants_namespace_collision";
const JVM: &str = "pants_coursier_jvm/multi_resolve";
const PEX: &str = "pants_pex/multi_resolve_map";

#[test]
fn the_unsplit_scans_pass_every_check() {
    let scans = Unsplit([EDGES, DISCOVERED, COLLISION, JVM, PEX].into_iter().map(|n| (n, scan(n))).collect());
    use crate::{pants_namespace_emission as emission, pants_resolve_membership as membership};
    use crate::{pants_resolve_ownership as ownership, pants_resolve_scoped_edges as scoped_edges};
    crate::common::checks::run(
        &scans,
        &[
            ("pants_namespace_emission::an_unsplit_document_partitions_into_two_namespaces", |s: &Unsplit| emission::an_unsplit_document_partitions_into_two_namespaces(s.get(COLLISION))),
            ("pants_namespace_emission::generic_purl_members_of_a_python_resolve_read_python", |s: &Unsplit| emission::generic_purl_members_of_a_python_resolve_read_python(s.get(EDGES))),
            ("pants_resolve_membership::a_component_in_two_resolves_reaches_both_pinnings_of_its_dependency", |s: &Unsplit| membership::a_component_in_two_resolves_reaches_both_pinnings_of_its_dependency(s.get(EDGES))),
            ("pants_resolve_membership::membership_names_every_resolve_that_pins_the_package", |s: &Unsplit| membership::membership_names_every_resolve_that_pins_the_package(s.get(EDGES))),
            ("pants_resolve_membership::a_single_resolve_component_uses_the_array_form_too", |s: &Unsplit| membership::a_single_resolve_component_uses_the_array_form_too(s.get(EDGES))),
            ("pants_resolve_membership::no_component_emits_the_pre_911_bare_string_form", |s: &Unsplit| membership::no_component_emits_the_pre_911_bare_string_form(s.get(EDGES))),
            ("pants_resolve_membership::membership_is_identical_across_repeated_scans", |s: &Unsplit| membership::membership_is_identical_across_repeated_scans(s.get(EDGES))),
            ("pants_resolve_membership::every_component_with_membership_has_exactly_one_namespace", membership::every_component_with_membership_has_exactly_one_namespace),
            ("pants_resolve_membership::membership_keeps_its_v090_key_and_bare_name_shape", |s: &Unsplit| membership::membership_keeps_its_v090_key_and_bare_name_shape(s.get(EDGES))),
            ("pants_resolve_ownership::a_declaring_repository_names_its_declared_resolves", |s: &Unsplit| ownership::a_declaring_repository_names_its_declared_resolves(s.get(EDGES))),
            ("pants_resolve_ownership::a_convention_only_repository_names_its_discovered_resolves", |s: &Unsplit| ownership::a_convention_only_repository_names_its_discovered_resolves(s.get(DISCOVERED))),
            ("pants_resolve_ownership::the_two_lists_account_for_every_resolve_on_any_component", ownership::the_two_lists_account_for_every_resolve_on_any_component),
            ("pants_resolve_ownership::a_resolve_appears_in_exactly_one_category", ownership::a_resolve_appears_in_exactly_one_category),
            ("pants_resolve_ownership::a_discovered_resolve_is_named_but_still_unanchored", |s: &Unsplit| ownership::a_discovered_resolve_is_named_but_still_unanchored(s.get(DISCOVERED))),
            ("pants_resolve_ownership::the_value_is_json_not_the_pre_911_key_value_string", |s: &Unsplit| ownership::the_value_is_json_not_the_pre_911_key_value_string(s.get(EDGES))),
            ("pants_resolve_scoped_edges::fixture_emits_both_shared_versions_in_distinct_resolves", |s: &Unsplit| scoped_edges::fixture_emits_both_shared_versions_in_distinct_resolves(s.get(EDGES))),
            ("pants_resolve_scoped_edges::requires_dists_edges_stay_inside_their_resolve", |s: &Unsplit| scoped_edges::requires_dists_edges_stay_inside_their_resolve(s.get(EDGES))),
            ("pants_resolve_scoped_edges::root_does_not_adopt_a_package_its_consumer_should_reach", |s: &Unsplit| scoped_edges::root_does_not_adopt_a_package_its_consumer_should_reach(s.get(EDGES))),
            ("pants_split_identity_absence::an_unsplit_document_carries_no_resolve_identity", |s: &Unsplit| crate::pants_split_identity_absence::an_unsplit_document_carries_no_resolve_identity(s.get(DISCOVERED))),
        ],
    );
}

#[test]
fn the_split_scans_pass_every_check() {
    let splits = Splits([EDGES, DISCOVERED, COLLISION, JVM].into_iter().map(|n| (n, split(n))).collect());
    use crate::{pants_namespace_split as namespace_split, pants_split_identity as identity, pants_split_resolve as split_resolve};
    crate::common::checks::run(
        &splits,
        &[
            ("pants_namespace_split::same_name_in_two_namespaces_yields_two_documents", |s: &Splits| namespace_split::same_name_in_two_namespaces_yields_two_documents(s.get(COLLISION))),
            ("pants_namespace_split::colliding_documents_have_distinct_filenames_and_manifest_entries", |s: &Splits| namespace_split::colliding_documents_have_distinct_filenames_and_manifest_entries(s.get(COLLISION))),
            ("pants_namespace_split::split_documents_are_rooted_in_their_own_namespace", |s: &Splits| namespace_split::split_documents_are_rooted_in_their_own_namespace(s.get(COLLISION))),
            ("pants_split_identity::each_discovered_resolve_document_states_its_own_resolve", |s: &Splits| identity::each_discovered_resolve_document_states_its_own_resolve(s.get(DISCOVERED))),
            ("pants_split_identity::a_discovered_resolve_document_still_has_no_invented_root", |s: &Splits| identity::a_discovered_resolve_document_still_has_no_invented_root(s.get(DISCOVERED))),
            ("pants_split_identity::renaming_a_document_does_not_change_the_answer", |s: &Splits| identity::renaming_a_document_does_not_change_the_answer(s.get(DISCOVERED))),
            ("pants_split_identity::a_jvm_repository_identifies_its_resolves_too", |s: &Splits| identity::a_jvm_repository_identifies_its_resolves_too(s.get(JVM))),
            ("pants_split_identity::same_name_in_two_namespaces_is_distinguishable", |s: &Splits| identity::same_name_in_two_namespaces_is_distinguishable(s.get(COLLISION))),
            ("pants_split_identity::the_collision_fixture_needs_its_third_resolve_to_split_at_all", |s: &Splits| identity::the_collision_fixture_needs_its_third_resolve_to_split_at_all(s.get(COLLISION))),
            ("pants_split_identity::the_repository_wide_ownership_statement_stays_repository_wide", |s: &Splits| identity::the_repository_wide_ownership_statement_stays_repository_wide(s.get(DISCOVERED))),
            ("pants_split_identity::no_document_gains_a_component", |s: &Splits| identity::no_document_gains_a_component(s.get(DISCOVERED))),
            ("pants_split_identity::where_a_root_also_names_the_resolve_the_two_agree", |s: &Splits| identity::where_a_root_also_names_the_resolve_the_two_agree(s.get(EDGES))),
            ("pants_split_identity::one_reading_procedure_answers_for_every_provenance", identity::one_reading_procedure_answers_for_every_provenance),
            ("pants_split_resolve::one_document_per_resolve", |s: &Splits| split_resolve::one_document_per_resolve(s.get(EDGES))),
            ("pants_split_resolve::a_shared_package_appears_in_every_document_that_pins_it", |s: &Splits| split_resolve::a_shared_package_appears_in_every_document_that_pins_it(s.get(EDGES))),
            ("pants_split_resolve::a_shared_package_keeps_its_full_membership_in_every_document", |s: &Splits| split_resolve::a_shared_package_keeps_its_full_membership_in_every_document(s.get(EDGES))),
            ("pants_split_resolve::each_document_carries_only_its_own_resolves_edge", |s: &Splits| split_resolve::each_document_carries_only_its_own_resolves_edge(s.get(EDGES))),
            ("pants_split_resolve::each_document_names_its_own_resolve_when_the_resolve_is_declared", |s: &Splits| split_resolve::each_document_names_its_own_resolve_when_the_resolve_is_declared(s.get(EDGES))),
            ("pants_split_resolve::a_repository_with_no_anchors_still_partitions", |s: &Splits| split_resolve::a_repository_with_no_anchors_still_partitions(s.get(DISCOVERED))),
            ("pants_split_resolve::the_manifest_identifies_each_document_by_resolve", |s: &Splits| split_resolve::the_manifest_identifies_each_document_by_resolve(s.get(DISCOVERED))),
        ],
    );
}
