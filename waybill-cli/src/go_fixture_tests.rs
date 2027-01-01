//! The Go resolver's tests that read the fixtures cache (spec 2025: kept in
//! `waybill-cli` when the reader moved to `waybill-go`, because this crate's
//! build script provides `WAYBILL_FIXTURES_DIR`, as `rpm_fixture_tests`
//! does for rpm). Moved verbatim from `golang/graph_resolver.rs`'s
//! `wiremock_integration` module, which keeps the rest of its tests.
#![allow(clippy::unwrap_used)]

mod wiremock_integration {
    use crate::scan_fs::package_db::golang::graph_resolver::*;
    use crate::scan_fs::package_db::golang::legacy::{parse_go_sum, GoSumKind};
    use crate::scan_fs::package_db::golang::module_id::ModuleId;
    use std::collections::HashMap as StdHashMap;
    use std::collections::HashSet;
    use std::path::PathBuf;
    use wiremock::matchers::{any, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    // Milestone 090: fixture moved to `waybill-test-fixtures` repo;
    // resolved via build.rs's WAYBILL_FIXTURES_DIR env var.
    const ARGO_FIXTURE_SUBPATH: &str = "go/argo-style-no-cache/argo-workflows";

    /// Synthesized minimal `go.mod` bodies for every module in the
    /// argo-style-no-cache fixture's `go.sum`. Transitive requires
    /// link back to other go.sum modules so the FR-003 intersection
    /// step actually has work to do.
    fn synth_mod_bodies() -> StdHashMap<&'static str, &'static str> {
        let mut m = StdHashMap::new();
        m.insert(
            "github.com/spf13/cobra/@v/v1.3.0.mod",
            "module github.com/spf13/cobra\n\
             go 1.18\n\
             require (\n\
               \tgithub.com/spf13/viper v1.10.1\n\
               \tgithub.com/stretchr/testify v1.7.0\n\
             )\n",
        );
        m.insert(
            "github.com/spf13/viper/@v/v1.10.1.mod",
            "module github.com/spf13/viper\n\
             go 1.18\n\
             require (\n\
               \tgithub.com/sirupsen/logrus v1.8.1\n\
               \tgopkg.in/yaml.v3 v3.0.1\n\
               \tgithub.com/stretchr/testify v1.7.0\n\
             )\n",
        );
        m.insert(
            "github.com/stretchr/testify/@v/v1.7.0.mod",
            "module github.com/stretchr/testify\n\
             go 1.13\n\
             require (\n\
               \tgithub.com/pkg/errors v0.9.1\n\
               \tgopkg.in/yaml.v3 v3.0.1\n\
             )\n",
        );
        m.insert(
            "github.com/sirupsen/logrus/@v/v1.8.1.mod",
            "module github.com/sirupsen/logrus\n\
             go 1.13\n\
             require github.com/stretchr/testify v1.7.0\n",
        );
        m.insert(
            "github.com/golang/protobuf/@v/v1.5.2.mod",
            "module github.com/golang/protobuf\n\
             go 1.9\n\
             require google.golang.org/protobuf v1.36.11\n",
        );
        m.insert(
            "github.com/google/uuid/@v/v1.3.0.mod",
            "module github.com/google/uuid\n\
             go 1.12\n",
        );
        m.insert(
            "github.com/pkg/errors/@v/v0.9.1.mod",
            "module github.com/pkg/errors\n\
             go 1.13\n",
        );
        m.insert(
            "github.com/prometheus/client_golang/@v/v1.12.1.mod",
            "module github.com/prometheus/client_golang\n\
             go 1.13\n\
             require (\n\
               \tgithub.com/golang/protobuf v1.5.2\n\
               \tgithub.com/sirupsen/logrus v1.8.1\n\
             )\n",
        );
        m.insert(
            "google.golang.org/grpc/@v/v1.80.0.mod",
            "module google.golang.org/grpc\n\
             go 1.20\n\
             require (\n\
               \tgithub.com/golang/protobuf v1.5.2\n\
               \tgoogle.golang.org/protobuf v1.36.11\n\
             )\n",
        );
        m.insert(
            "google.golang.org/protobuf/@v/v1.36.11.mod",
            "module google.golang.org/protobuf\n\
             go 1.20\n\
             require github.com/golang/protobuf v1.5.2\n",
        );
        m.insert(
            "gopkg.in/yaml.v2/@v/v2.4.0.mod",
            "module gopkg.in/yaml.v2\n\
             go 1.15\n\
             require github.com/stretchr/testify v1.7.0\n",
        );
        m.insert(
            "gopkg.in/yaml.v3/@v/v3.0.1.mod",
            "module gopkg.in/yaml.v3\n\
             go 1.13\n\
             require github.com/stretchr/testify v1.7.0\n",
        );
        m.insert(
            "k8s.io/api/@v/v0.24.3.mod",
            "module k8s.io/api\n\
             go 1.16\n\
             require github.com/golang/protobuf v1.5.2\n",
        );
        m.insert(
            "k8s.io/client-go/@v/v0.24.3.mod",
            "module k8s.io/client-go\n\
             go 1.16\n\
             require (\n\
               \tk8s.io/api v0.24.3\n\
               \tgoogle.golang.org/grpc v1.80.0\n\
             )\n",
        );
        m
    }

    fn argo_fixture_dir() -> PathBuf {
        PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join(ARGO_FIXTURE_SUBPATH)
    }

    async fn start_mock_proxy() -> MockServer {
        let server = MockServer::start().await;
        for (suffix, body) in synth_mod_bodies() {
            Mock::given(method("GET"))
                .and(path(format!("/{suffix}")))
                .respond_with(ResponseTemplate::new(200).set_body_string(body))
                .mount(&server)
                .await;
        }
        server
    }

    /// Build a `WorkspaceContext` against the argo fixture, with
    /// `$GOPROXY` overridden to the mock URL (rather than reading from
    /// the live process env, which would be racy across tests).
    fn build_argo_context(mock_url: &str, offline: bool) -> WorkspaceContext {
        use crate::scan_fs::package_db::golang::goprivate::parse_proxy_chain;
        use crate::scan_fs::package_db::golang::legacy::parse_go_mod;

        let fixture = argo_fixture_dir();
        let go_mod_text = std::fs::read_to_string(fixture.join("go.mod")).unwrap();
        let go_sum_text = std::fs::read_to_string(fixture.join("go.sum")).unwrap();
        let doc = parse_go_mod(&go_mod_text);
        let sums = parse_go_sum(&go_sum_text);

        let mut ctx = WorkspaceContext::from_parts(fixture, &doc, &sums, offline);
        ctx.goproxy = parse_proxy_chain(Some(mock_url)).unwrap();
        ctx
    }

    fn argo_go_sum_modules() -> Vec<ModuleId> {
        let go_sum_text =
            std::fs::read_to_string(argo_fixture_dir().join("go.sum")).unwrap();
        parse_go_sum(&go_sum_text)
            .into_iter()
            .filter(|s| s.kind == GoSumKind::Module)
            .map(|s| ModuleId::new(s.module, s.version))
            .collect()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn ladder_step3_only_argo_fixture() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // SC-001 + SC-006 + SC-007 + FR-012: empty cache, no `go`,
        // proxy fetch supplies edges. Asserts ≥ 90% of expected-with-
        // edges modules emit at least one outgoing edge, every edge
        // target is in go.sum, and the FR-009 summary's proxy_count > 0.
        // The resolver also reads WAYBILL_OFFLINE, which another test in
        // the same `cargo test` process may set: hold it unset (#1888).
        let mut env = waybill_catalog::env_guard::EnvGuard::acquire();
        env.remove("WAYBILL_OFFLINE");
        let server = start_mock_proxy().await;
        let mock_url = server.uri();

        let ctx = build_argo_context(&mock_url, false);
        // GoModCache::discover reads $GOMODCACHE / $GOPATH / $HOME env
        // vars and would pick up the host machine's real cache, which
        // would let step 2 fill edges before step 3 even runs. Using
        // Default explicitly gives an empty-roots cache so step 3 is
        // the only path that can supply edges (the spec's US1 case).
        let cache = crate::scan_fs::package_db::golang::legacy::GoModCache::default();
        assert!(cache.is_empty(), "Default GoModCache must be empty");

        let resolver = GraphResolver::new(GraphResolverConfig::default());
        let map = tokio::task::spawn_blocking(move || {
            resolver.resolve(&ctx, &cache).unwrap()
        })
        .await
        .unwrap();

        let summary = map.summary();
        eprintln!(
            "ladder summary: graph={} cache={} proxy={} missing={}",
            summary.graph_count,
            summary.cache_count,
            summary.proxy_count,
            summary.missing_count
        );

        let go_sum_modules = argo_go_sum_modules();

        // Modules whose synthesized .mod has NO requires (leaves) are
        // excluded from the SC-001 ratio's denominator — there's no edge
        // to expect for them. Per synth_mod_bodies(), the leaves are
        // `github.com/google/uuid` and `github.com/pkg/errors`.
        let expected_with_edges: Vec<&ModuleId> = go_sum_modules
            .iter()
            .filter(|m| {
                !matches!(
                    m.path(),
                    "github.com/google/uuid" | "github.com/pkg/errors"
                )
            })
            .collect();
        let actual_with_edges: usize = expected_with_edges
            .iter()
            .filter(|m| !map.requires(m).is_empty())
            .count();
        let ratio = actual_with_edges as f64 / expected_with_edges.len() as f64;
        assert!(
            ratio >= 0.90,
            "SC-001: expected ≥ 90% of expected-with-edges modules to emit edges, got {actual_with_edges}/{} = {:.1}%",
            expected_with_edges.len(),
            ratio * 100.0
        );

        // FR-003 / SC-006: every emitted edge target is in go.sum.
        let go_sum_set: HashSet<&ModuleId> = go_sum_modules.iter().collect();
        for (parent, entry) in map.iter() {
            for child in &entry.requires {
                assert!(
                    go_sum_set.contains(child),
                    "FR-003: edge {parent} → {child} target not in go.sum",
                );
            }
        }

        // SC-007: proxy step contributed.
        assert!(
            summary.proxy_count > 0,
            "SC-007: expected proxy_count > 0, got 0",
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn offline_makes_no_network_calls() {
        // SC-005 / FR-005: --offline disables ALL network. wiremock
        // catch-all 500 stub asserts no requests reach it.
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let mock_url = server.uri();

        let ctx = build_argo_context(&mock_url, true);
        // GoModCache::discover reads $GOMODCACHE / $GOPATH / $HOME env
        // vars and would pick up the host machine's real cache, which
        // would let step 2 fill edges before step 3 even runs. Using
        // Default explicitly gives an empty-roots cache so step 3 is
        // the only path that can supply edges (the spec's US1 case).
        let cache = crate::scan_fs::package_db::golang::legacy::GoModCache::default();

        let resolver = GraphResolver::new(GraphResolverConfig::default());
        let _map = tokio::task::spawn_blocking(move || {
            resolver.resolve(&ctx, &cache).unwrap()
        })
        .await
        .unwrap();

        let received = server.received_requests().await.unwrap_or_default();
        assert_eq!(
            received.len(),
            0,
            "SC-005: expected zero HTTP requests when offline=true, got {}",
            received.len()
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn step1_real_go_mod_graph_parity_simple_module() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // T035: when `go` is available, waybill's edge set against the
        // simple-module fixture matches `go mod graph` (intersected
        // with go.sum). Skips cleanly when `go` is not on PATH so CI
        // runners without the toolchain stay green.
        let go_present = std::process::Command::new("go")
            .arg("version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .is_some();
        if !go_present {
            eprintln!("skipping T035: `go` not on PATH");
            return;
        }

        // Run `go mod graph` against the simple-module fixture.
        // Milestone 090: fixture moved to `waybill-test-fixtures` repo.
        let fixture = PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join("go/simple-module");
        let output = std::process::Command::new("go")
            .args(["mod", "graph"])
            .current_dir(&fixture)
            .output()
            .expect("go mod graph runs");
        if !output.status.success() {
            eprintln!(
                "skipping T035: `go mod graph` exited non-zero ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let go_graph = crate::scan_fs::package_db::golang::go_mod_graph::parse_go_mod_graph(
            &stdout,
        );

        // Run waybill's resolver against the same fixture (no `--offline`,
        // so step 1 is allowed). WAYBILL_OFFLINE may be set by other
        // tests in the same binary: clear it under the shared lock, so it
        // cannot change under a test that set it (#1888).
        let mut env = waybill_catalog::env_guard::EnvGuard::acquire();
        env.remove("WAYBILL_OFFLINE");
        let go_mod_text = std::fs::read_to_string(fixture.join("go.mod")).unwrap();
        let go_sum_text = std::fs::read_to_string(fixture.join("go.sum")).unwrap();
        let doc = crate::scan_fs::package_db::golang::legacy::parse_go_mod(&go_mod_text);
        let sums = crate::scan_fs::package_db::golang::legacy::parse_go_sum(&go_sum_text);
        let ctx = WorkspaceContext::from_parts(fixture.clone(), &doc, &sums, false);
        let cache = crate::scan_fs::package_db::golang::legacy::GoModCache::default();
        let resolver = GraphResolver::new(GraphResolverConfig::default());
        let map = tokio::task::spawn_blocking(move || resolver.resolve(&ctx, &cache).unwrap())
            .await
            .unwrap();

        // Build the comparison sets. Both are intersected with go.sum
        // and indexed by parent path. The MVS rewrite means edge target
        // versions in waybill's output match go.sum's; `go mod graph`
        // emits the declared (pre-MVS) versions, so we compare on path.
        let go_sum_paths: HashSet<&str> = sums
            .iter()
            .filter(|s| s.kind == GoSumKind::Module)
            .map(|s| s.module.as_str())
            .collect();

        // Exclude main-module edges from the comparison: milestone 053
        // emits those via `build_main_module_entry`, not via the
        // resolver. The resolver's step 1 explicitly skips parents
        // with empty version (the main-module sentinel) per the
        // implementation.
        // Also exclude parents that aren't `Module`-kind entries in
        // `go.sum` — they're "Mod"-kind entries that contribute to MVS
        // resolution but aren't installed as components, so the
        // resolver has no parent to attach edges to.
        let main_module_path = doc.module_path.as_deref().unwrap_or("");
        let mut go_graph_edges: HashSet<(String, String)> = HashSet::new();
        for (parent, children) in go_graph.iter() {
            if parent.path() == main_module_path {
                continue;
            }
            if !go_sum_paths.contains(parent.path()) {
                continue;
            }
            let parent_path = parent.path().to_string();
            for child in children {
                if go_sum_paths.contains(child.path()) {
                    go_graph_edges.insert((parent_path.clone(), child.path().to_string()));
                }
            }
        }

        let mikebom_edges: HashSet<(String, String)> = map
            .iter()
            .flat_map(|(parent, entry)| {
                let parent_path = parent.path().to_string();
                entry
                    .requires
                    .iter()
                    .map(move |child| (parent_path.clone(), child.path().to_string()))
            })
            .collect();

        // Waybill may emit edges from go.sum modules that go mod graph
        // doesn't list (e.g., a module's go.mod requires that didn't
        // make MVS — go mod graph would prune them). The other
        // direction is the meaningful check: every go-mod-graph edge
        // between go.sum modules SHOULD appear in waybill's output.
        for edge in &go_graph_edges {
            assert!(
                mikebom_edges.contains(edge),
                "SC-002: missing edge in waybill output: {} → {}",
                edge.0, edge.1
            );
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn ladder_fall_through_with_404_proxy() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // FR-008 + FR-009 + spec Edge Case ("network failure"): every
        // proxy fetch returns 404 → resolver falls through to step 4
        // gracefully; missing_count > 0; fetch_errors records http_404.
        // As above: hold WAYBILL_OFFLINE unset (#1888).
        let mut env = waybill_catalog::env_guard::EnvGuard::acquire();
        env.remove("WAYBILL_OFFLINE");
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        let mock_url = server.uri();

        let ctx = build_argo_context(&mock_url, false);
        // GoModCache::discover reads $GOMODCACHE / $GOPATH / $HOME env
        // vars and would pick up the host machine's real cache, which
        // would let step 2 fill edges before step 3 even runs. Using
        // Default explicitly gives an empty-roots cache so step 3 is
        // the only path that can supply edges (the spec's US1 case).
        let cache = crate::scan_fs::package_db::golang::legacy::GoModCache::default();

        let resolver = GraphResolver::new(GraphResolverConfig::default());
        let map = tokio::task::spawn_blocking(move || {
            resolver.resolve(&ctx, &cache).unwrap()
        })
        .await
        .unwrap();

        let summary = map.summary();
        // Milestone 091: post-step-5 introduction, modules that proxy
        // 404s on now land in gosum_fallback_count (step 5 claims them
        // before step 4's empty-fallthrough runs). Pre-091 the same
        // modules ended up in missing_count.
        assert!(
            summary.gosum_fallback_count > 0,
            "FR-009: expected gosum_fallback_count > 0 when every proxy fetch 404s (post-milestone-091); got summary={summary:?}",
        );
        assert_eq!(summary.missing_count, 0, "step 5 claims everything; step 6 finds nothing left");
        assert_eq!(summary.proxy_count, 0);
        assert!(
            summary.fetch_errors.contains_key("http_404"),
            "FR-008: expected http_404 in fetch_errors, got {:?}",
            summary.fetch_errors.keys().collect::<Vec<_>>()
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn t031_gosum_fallback_triggers_on_step3_failure() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // SC-008 (f): T018 regression guard — when step 3 (proxy fetch)
        // returns Failed for every module, step 5 (go.sum fallback) MUST
        // still claim them so they don't end up in `missing_count`. This
        // was the milestone-091 contract; the ladder_fall_through_with_404
        // integration test above covers it end-to-end, but this test
        // pins the invariant explicitly.
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(500)) // 5xx → Failed(Http5xx)
            .mount(&server)
            .await;
        let ctx = build_argo_context(&server.uri(), false);
        let cache = crate::scan_fs::package_db::golang::legacy::GoModCache::default();
        let resolver = GraphResolver::new(GraphResolverConfig::default());
        let map = tokio::task::spawn_blocking(move || {
            resolver.resolve(&ctx, &cache).unwrap()
        })
        .await
        .unwrap();

        let summary = map.summary();
        // Every module fails proxy fetch (5xx) — step 5 claims them all.
        assert_eq!(summary.proxy_count, 0);
        assert!(
            summary.gosum_fallback_count > 0,
            "T018 FR-006b regression: step 5 must claim modules step 3 Failed on; got summary={summary:?}",
        );
        assert_eq!(
            summary.missing_count, 0,
            "T018 FR-006b regression: no modules should remain unclaimed"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn t032_offline_mode_skips_step3_entirely() {
        // SC-008 (g): T019 FR-006c — offline mode skips step 3 at
        // ladder-start, not per-fetch. This is the compile-time evidence
        // that the `if !ctx.offline { self.step3_proxy_fetch(...) }` guard
        // remains in `resolve()`. The ladder still descends through step 5.
        let server = MockServer::start().await;
        // No matcher installed — if step 3 attempted a fetch we'd see a
        // 404 back from wiremock's default; but offline should never call.
        let ctx = build_argo_context(&server.uri(), true); // offline=true
        let cache = crate::scan_fs::package_db::golang::legacy::GoModCache::default();
        let resolver = GraphResolver::new(GraphResolverConfig::default());
        let map = tokio::task::spawn_blocking(move || {
            resolver.resolve(&ctx, &cache).unwrap()
        })
        .await
        .unwrap();

        let summary = map.summary();
        assert_eq!(summary.proxy_count, 0, "offline: step 3 must not have run");
        assert!(
            summary.gosum_fallback_count > 0,
            "offline: step 5 must still claim modules; got summary={summary:?}",
        );
        // Coverage should be Unknown per Q1 caution-first (offline trumps counts).
        match map.coverage() {
            Some(GoTransitiveCoverage::Unknown(reason)) => {
                assert!(
                    reason.starts_with("offline-mode:"),
                    "offline: coverage reason must start with 'offline-mode:', got: {reason}"
                );
            }
            other => panic!("offline: expected Unknown coverage, got {other:?}"),
        }
    }
}
