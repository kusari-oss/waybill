//! The Nix closure tier's contents pass (`nix::closure::contents`) over real
//! binaries, which only the binary tier here reads (spec 2025: moved from
//! `contents.rs`'s tests, which `waybill-nix` cannot run).

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod contents_tests {
    use std::path::{Path, PathBuf};

    use waybill_common::resolution::{RelationshipType, ResolvedComponent};

    use crate::scan_fs::binary::embedded::{self, fixtures};
    use crate::scan_fs::package_db::nix::closure::classify::classify;
    use crate::scan_fs::package_db::nix::closure::contents::*;
    use crate::scan_fs::package_db::nix::closure::derivation::RawClosure;
    use crate::scan_fs::package_db::nix::closure::{emit, ClassifiedClosure};

    fn read(closure: &ClassifiedClosure, components: &mut [ResolvedComponent], store: &Path) -> ContentsOutcome {
        crate::scan_fs::package_db::nix::closure::contents::read(
            closure,
            components,
            store,
            &embedded::embedded_contents,
            &embedded::component_from_entry,
        )
    }

    /// The closure's components, curated against the embedded identity catalog.
    fn components_of(cc: &ClassifiedClosure) -> Vec<ResolvedComponent> {
        emit::components(cc, &|c| crate::generate::cpe::synthesize_cpes(c, crate::scan_fs::binary::identity::embedded()))
    }

    /// A root program, a shipped library and a build tool. Bare-basename
    /// output paths, as nix writes them.
    const APP: &str = r#"{
      "derivations": {
        "d-app.drv": {
          "env": {"pname":"waybill-fixture-app","version":"1.2.3",
                  "buildInputs":"/nix/store/h-lib","nativeBuildInputs":"/nix/store/h-tool"},
          "outputs": {"out":{"path":"h-app"}},
          "inputs": {"drvs": {"d-lib.drv": {"outputs":["out"]}, "d-tool.drv": {"outputs":["out"]}}}
        },
        "d-lib.drv":  { "env": {"pname":"waybill-fixture-lib","version":"2.0.0"},
                        "outputs": {"out":{"path":"h-lib"}, "doc":{"path":"h-lib-doc"}} },
        "d-tool.drv": { "env": {"pname":"waybill-fixture-tool","version":"3.0.0"},
                        "outputs": {"out":{"path":"h-tool"}} }
      }
    }"#;

    fn classified(json: &str) -> ClassifiedClosure {
        let raw = RawClosure::parse(json).unwrap();
        let roles = classify(&raw);
        let graph = crate::scan_fs::package_db::nix::closure::graph::project(&raw, &emit::emitted_drv_keys(&raw, &roles));
        ClassifiedClosure {
            runtime: None,
            attribute: "default".into(),
            raw,
            roles,
            graph_admitted: Default::default(),
            graph_admission: Default::default(),
            read_outcome: Default::default(),
            graph,
            identifiers: Default::default(),
            licenses: Default::default(),
            degraded_licenses: None,
            license_coverage: Default::default(),
        }
    }

    fn go(main: &str, deps: &[(&str, &str)]) -> Vec<u8> {
        fixtures::go_binary(main, "(devel)", deps)
    }

    fn put(store: &Path, output: &str, file: &str, bytes: &[u8]) {
        let dir = store.join(output).join("bin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(file), bytes).unwrap();
    }

    fn state_of<'a>(c: &'a [ResolvedComponent], name: &str) -> Option<&'a str> {
        c.iter()
            .find(|x| x.name == name)?
            .extra_annotations
            .get(ANN_CLOSURE_CONTENTS)?
            .as_str()
    }

    fn role_of<'a>(c: &'a [ResolvedComponent], name: &str) -> Option<&'a str> {
        c.iter()
            .find(|x| x.name == name)?
            .extra_annotations
            .get(emit::ANN_CLOSURE_ROLE)?
            .as_str()
    }

    /// The precondition this pass stands on, delivered by milestone 1377
    /// (#1398): the evaluated package is a component, so the modules compiled
    /// into it have something to attach to. Pinned here as well as there
    /// because if it stopped holding, every test below about the root would
    /// pass over a member that is not in the slice.
    #[test]
    fn the_closure_root_is_a_component_and_its_edges_are_anchored() {
        let cc = classified(APP);
        let c = components_of(&cc);
        assert_eq!(
            role_of(&c, "waybill-fixture-app"),
            Some("unreferenced"),
            "emitted because it is the evaluated package, not because of its role"
        );
        assert_eq!(role_of(&c, "waybill-fixture-lib"), Some("artifact-input"));
        assert_eq!(role_of(&c, "waybill-fixture-tool"), Some("build-tooling"));
        let (edges, unanchored) = crate::scan_fs::package_db::nix::closure::graph::relationships(&cc.graph, &cc.raw, &c);
        assert_eq!(unanchored, 0, "the root resolves, so nothing is dropped");
        assert_eq!(
            edges
                .iter()
                .filter(|e| e.from == "pkg:generic/waybill-fixture-app@1.2.3")
                .count(),
            2,
            "root → lib and root → tool"
        );
    }

    #[test]
    fn an_empty_store_reads_nothing_and_says_so() {
        let store = tempfile::tempdir().unwrap();
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());

        assert!(out.components.is_empty());
        assert!(out.relationships(&c).is_empty());
        assert_eq!(out.record.members, 3);
        assert_eq!(out.record.absent, 3);
        assert_eq!(out.record.read, 0);
        assert_eq!(out.record.root, RootState::Member(ReadState::Absent));
        assert!(out.record.has_unread());
        assert_eq!(out.root_label.as_deref(), Some("waybill-fixture-app 1.2.3"));
        for name in ["waybill-fixture-app", "waybill-fixture-lib", "waybill-fixture-tool"] {
            assert_eq!(state_of(&c, name), Some("absent"), "{name}");
        }
        assert_eq!(
            out.record.wire(),
            r#"{"absent":3,"failed":0,"members":3,"modules":{"cargo":0,"golang":0},"no-outputs":0,"partial":0,"read":0,"root":"absent","schema":"waybill-nix-closure-contents/v1","yielded":0}"#
        );
    }

    #[test]
    fn a_present_root_yields_its_modules_as_its_dependencies() {
        let store = tempfile::tempdir().unwrap();
        put(
            store.path(),
            "h-app",
            "app",
            &go(
                "example.test/waybill-fixture-app",
                &[("example.test/waybill-fixture-liba", "v1.2.3")],
            ),
        );
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());

        let mut purls: Vec<&str> = out.components.iter().map(|x| x.purl.as_str()).collect();
        purls.sort_unstable();
        assert_eq!(
            purls,
            vec![
                "pkg:golang/example.test/waybill-fixture-liba@v1.2.3",
                "pkg:golang/stdlib@v1.22.1",
            ]
        );
        let rels = out.relationships(&c);
        assert_eq!(rels.len(), 2);
        assert!(rels
            .iter()
            .all(|r| r.from == "pkg:generic/waybill-fixture-app@1.2.3"
                && r.relationship_type == RelationshipType::DependsOn));
        assert_eq!(state_of(&c, "waybill-fixture-app"), Some("read"));
        assert_eq!(out.record.read, 1);
        assert_eq!(out.record.yielded, 1);
        assert_eq!(out.record.modules["golang"], 2);
        assert_eq!(out.record.modules["cargo"], 0);
        assert_eq!(out.record.root, RootState::Member(ReadState::Read));
        assert!(
            out.components.iter().all(|x| x.artifact_presence.is_none()
                && x.parent_purl.is_none()),
            "the root ships, so its modules are not marked absent; and nothing nests"
        );
    }

    /// FR-014 — read-and-empty is `read`, not `absent`.
    #[test]
    fn a_present_output_with_no_binary_is_read_and_yields_nothing() {
        let store = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(store.path().join("h-app/share")).unwrap();
        std::fs::write(store.path().join("h-app/share/README"), "text").unwrap();
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        assert_eq!(state_of(&c, "waybill-fixture-app"), Some("read"));
        assert_eq!(out.record.read, 1);
        assert_eq!(out.record.yielded, 0);
        assert!(out.components.is_empty());
    }

    #[test]
    fn some_outputs_present_is_partial() {
        let store = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(store.path().join("h-lib")).unwrap();
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        assert_eq!(
            state_of(&c, "waybill-fixture-lib"),
            Some("partial"),
            "`out` present, `doc` absent"
        );
        assert_eq!(out.record.partial, 1);
        assert!(ReadState::Partial.satisfies_strict());
        assert!(!ReadState::Absent.satisfies_strict());
        assert!(!ReadState::Failed.satisfies_strict());
        assert!(!ReadState::NoOutputs.satisfies_strict());
    }

    /// An output may be a single file (measured: `signing-utils`).
    #[test]
    fn a_single_file_output_is_read() {
        let store = tempfile::tempdir().unwrap();
        std::fs::write(
            store.path().join("h-app"),
            go(
                "example.test/waybill-fixture-app",
                &[("example.test/waybill-fixture-liba", "v1.2.3")],
            ),
        )
        .unwrap();
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        assert_eq!(state_of(&c, "waybill-fixture-app"), Some("read"));
        assert_eq!(out.components.len(), 2);
    }

    #[test]
    fn a_member_with_no_declared_output_path_is_no_outputs() {
        const C: &str = r#"{
          "derivations": {
            "d-app.drv": {
              "env": {"pname":"waybill-fixture-app","version":"1.2.3"},
              "outputs": {"out":{}}
            }
          }
        }"#;
        let store = tempfile::tempdir().unwrap();
        let cc = classified(C);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        assert_eq!(state_of(&c, "waybill-fixture-app"), Some("no-outputs"));
        assert_eq!(out.record.no_outputs, 1);
        assert_eq!(out.record.root, RootState::Member(ReadState::NoOutputs));
    }

    /// FR-008 and FR-010 together.
    #[test]
    fn a_module_shared_by_a_shipped_and_a_build_only_member_is_one_shipped_component() {
        let store = tempfile::tempdir().unwrap();
        let shared = ("example.test/waybill-fixture-shared", "v1.0.0");
        put(store.path(), "h-app", "app", &go("example.test/waybill-fixture-app", &[shared]));
        put(
            store.path(),
            "h-tool",
            "tool",
            &go(
                "example.test/waybill-fixture-tool",
                &[shared, ("example.test/waybill-fixture-toolonly", "v0.1.0")],
            ),
        );
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());

        let presence = |purl: &str| {
            out.components
                .iter()
                .find(|x| x.purl.as_str() == purl)
                .map(|x| x.artifact_presence)
        };
        assert_eq!(
            out.components
                .iter()
                .filter(|x| x.name == "example.test/waybill-fixture-shared")
                .count(),
            1,
            "one component however many members reach it"
        );
        // Milestone 1423 (T019) — this pass no longer decides presence; the
        // scope pass does, from the host → module edges asserted below. Both
        // modules leave here undecided, and
        // `closure_role_scope::tests::m1423_module_*` pins the decision.
        assert_eq!(
            presence("pkg:golang/example.test/waybill-fixture-shared@v1.0.0"),
            Some(None),
            "undecided here"
        );
        assert_eq!(
            presence("pkg:golang/example.test/waybill-fixture-toolonly@v0.1.0"),
            Some(None),
            "undecided here, even though only the build tool reaches it"
        );
        let to_shared = out
            .relationships(&c)
            .into_iter()
            .filter(|r| r.to.ends_with("waybill-fixture-shared@v1.0.0"))
            .count();
        assert_eq!(to_shared, 2, "an edge from each member");
        assert_eq!(out.record.yielded, 2);
    }

    #[test]
    fn one_module_at_two_versions_under_two_members_is_two_components() {
        let store = tempfile::tempdir().unwrap();
        put(
            store.path(),
            "h-app",
            "app",
            &go(
                "example.test/waybill-fixture-app",
                &[("example.test/waybill-fixture-dep", "v1.0.0")],
            ),
        );
        put(
            store.path(),
            "h-tool",
            "tool",
            &go(
                "example.test/waybill-fixture-tool",
                &[("example.test/waybill-fixture-dep", "v2.0.0")],
            ),
        );
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        assert_eq!(
            out.components
                .iter()
                .filter(|x| x.name == "example.test/waybill-fixture-dep")
                .count(),
            2
        );
    }

    /// FR-005 — the mirror in `scan_fs::binary::embedded::component_from_entry` against the entry the
    /// standalone reader builds, field by field.
    #[test]
    fn a_recovered_module_carries_what_the_reader_entry_carries() {
        let store = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(store.path().join("h-app/bin")).unwrap();
        std::fs::write(
            store.path().join("h-app/bin/app"),
            fixtures::cargo_binary(&[
                ("waybill-fixture-app", "1.2.3", "local", "runtime"),
                ("waybill-fixture-dep", "0.5.0", "crates.io", "runtime"),
                ("waybill-fixture-build", "2.0.0", "crates.io", "build"),
            ]),
        )
        .unwrap();
        let entries = embedded::embedded_contents(&store.path().join("h-app")).modules;
        assert_eq!(entries.len(), 2, "CONTROL: the reader produced entries to compare");

        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        assert_eq!(out.components.len(), entries.len());
        for e in &entries {
            let got = out
                .components
                .iter()
                .find(|x| x.purl == e.purl)
                .unwrap_or_else(|| panic!("{} missing", e.purl.as_str()));
            assert_eq!(got.name, e.name);
            assert_eq!(got.version, e.version);
            assert_eq!(got.sbom_tier, e.sbom_tier);
            assert_eq!(got.evidence_kind, e.evidence_kind);
            assert_eq!(got.confidence, e.confidence);
            // Spec 1964: the scan's technique and confidence rule.
            assert_eq!(
                (got.evidence.technique.clone(), got.evidence.confidence),
                crate::scan_fs::entry_evidence(e)
            );
            assert_eq!(got.extra_annotations, e.extra_annotations);
            assert_eq!(got.evidence.source_file_paths, vec![e.source_path.clone()]);
            assert_eq!(got.parent_purl, None);
        }
        assert_eq!(out.record.modules["cargo"], 2);
    }

    // ---- identity -------------------------------------------------------

    fn finding_for(binary: &[u8]) -> (Vec<ResolvedComponent>, ContentsOutcome) {
        let store = tempfile::tempdir().unwrap();
        put(store.path(), "h-app", "app", binary);
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        (c, out)
    }

    #[test]
    fn a_go_candidate_joins_the_binarys_path_to_the_closures_version_with_a_v() {
        let (c, out) = finding_for(&go("example.test/waybill-fixture-app", &[]));
        assert_eq!(out.identities.len(), 1);
        let f = &out.identities[0];
        assert_eq!(c[f.member].name, "waybill-fixture-app");
        assert_eq!(
            f.candidate.as_ref().map(|p| p.as_str()),
            Some("pkg:golang/example.test/waybill-fixture-app@v1.2.3")
        );
        assert_eq!(f.version.as_deref(), Some("v1.2.3"));
        assert_eq!(f.registry_system(), Some("golang"));
        assert_eq!(f.binary_version, None, "`(devel)` is not a disagreement");
        assert_eq!(f.settled, None, "to be asked");
    }

    #[test]
    fn a_cargo_candidate_keeps_the_bare_version_and_records_a_disagreement() {
        let (_, out) = finding_for(&fixtures::cargo_binary(&[(
            "waybill-fixture-app",
            "1.2.2",
            "local",
            "runtime",
        )]));
        let f = &out.identities[0];
        assert_eq!(
            f.candidate.as_ref().map(|p| p.as_str()),
            Some("pkg:cargo/waybill-fixture-app@1.2.3"),
            "the closure's version, not the binary's"
        );
        assert_eq!(f.binary_version.as_deref(), Some("1.2.2"));
        assert!(
            out.components.is_empty(),
            "the root crate is the program: it is never a second component"
        );
    }

    #[test]
    fn two_programs_in_one_member_are_ambiguous() {
        let store = tempfile::tempdir().unwrap();
        put(store.path(), "h-app", "one", &go("example.test/waybill-fixture-one", &[]));
        put(store.path(), "h-app", "two", &go("example.test/waybill-fixture-two", &[]));
        let cc = classified(APP);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        assert_eq!(out.identities[0].settled, Some(IdentityStatus::Ambiguous));
        assert_eq!(out.identities[0].candidate, None);
    }

    #[test]
    fn a_member_without_a_version_has_nothing_to_join() {
        const C: &str = r#"{
          "derivations": {
            "d-app.drv": {
              "env": {"pname":"waybill-fixture-app"},
              "outputs": {"out":{"path":"h-app"}}
            }
          }
        }"#;
        let store = tempfile::tempdir().unwrap();
        put(store.path(), "h-app", "app", &go("example.test/waybill-fixture-app", &[]));
        let cc = classified(C);
        let mut c = components_of(&cc);
        let out = read(&cc, &mut c, store.path());
        assert_eq!(out.identities[0].settled, Some(IdentityStatus::NoVersion));
    }

    #[test]
    fn only_a_confirmed_identity_becomes_the_identifier() {
        let (mut c, out) = finding_for(&go(
            "example.test/waybill-fixture-app",
            &[("example.test/waybill-fixture-liba", "v1.2.3")],
        ));
        let f = &out.identities[0];
        let ann = |c: &[ResolvedComponent]| {
            c[f.member]
                .extra_annotations
                .get(ANN_BINARY_IDENTITY)
                .and_then(|v| v.as_str())
                .map(str::to_string)
        };

        apply_identity(&mut c, f, IdentityStatus::Declined);
        assert_eq!(c[f.member].purl.as_str(), "pkg:generic/waybill-fixture-app@1.2.3");
        assert_eq!(
            ann(&c).as_deref(),
            Some(r#"{"candidate":"pkg:golang/example.test/waybill-fixture-app@v1.2.3","status":"declined"}"#)
        );

        apply_identity(&mut c, f, IdentityStatus::Unchecked(UncheckedReason::Disabled));
        assert_eq!(c[f.member].purl.as_str(), "pkg:generic/waybill-fixture-app@1.2.3");
        assert_eq!(
            ann(&c).as_deref(),
            Some(r#"{"candidate":"pkg:golang/example.test/waybill-fixture-app@v1.2.3","reason":"disabled","status":"unchecked"}"#)
        );

        apply_identity(&mut c, f, IdentityStatus::Confirmed);
        assert_eq!(
            c[f.member].purl.as_str(),
            "pkg:golang/example.test/waybill-fixture-app@v1.2.3"
        );
        // The edges follow the promoted identifier, because they are held by
        // index until now.
        let rels = out.relationships(&c);
        assert!(!rels.is_empty());
        assert!(rels
            .iter()
            .all(|r| r.from == "pkg:golang/example.test/waybill-fixture-app@v1.2.3"));
        assert_eq!(
            c.iter().filter(|x| x.name == "waybill-fixture-app").count(),
            1,
            "one component describes the program"
        );
    }

    #[test]
    fn store_dir_defaults_to_the_conventional_location() {
        // Not asserting the env-set branch here: mutating the environment in
        // a unit test races every other test in the process. The integration
        // tests set it on the child process instead.
        if std::env::var_os("NIX_STORE_DIR").is_none() {
            assert_eq!(store_dir(), PathBuf::from("/nix/store"));
        }
    }
}
