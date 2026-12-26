//! Corpus manifest — data-model.md Entity 1.
//!
//! Each entry pins one publicly-reachable source (git repo or OCI image)
//! and binds it to a Layer 1 assertion function. Public-only constraint
//! (FR-003) is enforced at test-time by `public_only_audit` +
//! `public_hostname_allowlist` + `no_credentials_required`.

use super::harness::{AssertionFailure, EmittedSboms};

/// One corpus target — the manifest is `TARGETS: &[CorpusTarget]`.
pub struct CorpusTarget {
    pub name: &'static str,
    pub source: SourceKind,
    pub pinned: PinnedRef,
    /// Coarse **target classifier** — what kind of thing this target is.
    /// One of seven categories, one of which (`PolyglotImage`) is not an
    /// ecosystem at all. `cross_ecosystem_coverage_check` asserts over
    /// this field. Not the same axis as `reader_ecosystems`.
    pub ecosystem: Ecosystem,
    pub exercises: &'static str,
    /// Which **reader ecosystems** this target actually exercises, named
    /// as `docs/ecosystems.md`'s coverage matrix names them. A different
    /// question from `ecosystem` above: `image-postgres16` classifies as
    /// `PolyglotImage` and exercises `deb` + `golang`.
    ///
    /// Each entry is derived from the manifest files the target's
    /// components actually cite, not from its repository's advertised
    /// language — see milestone 1155 T010. Restricted to ecosystems the
    /// coverage matrix documents, so a target may exercise a reader that
    /// cannot be named here; `maven-guice` also trips the bazel reader,
    /// which has no matrix row.
    pub reader_ecosystems: &'static [EcosystemId],
    pub expectations: fn(&EmittedSboms) -> Result<(), AssertionFailure>,
    pub scan_mode: ScanMode,
    /// What is done to the pinned tree before it is scanned (#1677).
    pub prepare: Prepare,
}

/// #1677: a change made to the pinned tree before the scan, so a target can
/// measure a layout its repository does not commit.
///
/// The change is never made in the shared clone: two targets pinned to one
/// commit share one cache directory, and editing it would change the other's
/// input. `harness::scan_target` checks the pinned commit out as a git
/// worktree at a fixed path beside the clone and changes that. The path is
/// fixed, not a temporary directory, because a document can record the
/// scanned paths (C200 lists absolute manifest paths), and a path that
/// changed every run would make the golden drift every run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prepare {
    /// Scan the tree as committed.
    None,
    /// Delete every `*.cabal` whose first four lines contain `hpack`, the
    /// header hpack writes into the files it generates. Many hpack projects
    /// commit no generated `.cabal`; this one is how they look to waybill.
    /// With the generated file present, waybill falls back to it when a
    /// `package.yaml` cannot be read, which hides that loss from a golden.
    RemoveHpackGeneratedCabal,
}

impl Prepare {
    /// The directory name the prepared worktree takes, or `None` to scan the
    /// clone itself.
    pub fn dir_name(self) -> Option<&'static str> {
        match self {
            Prepare::None => None,
            Prepare::RemoveHpackGeneratedCabal => Some("prepared-no-generated-cabal"),
        }
    }
}

/// One ecosystem as `docs/ecosystems.md`'s coverage matrix names it —
/// the universe FR-015's covered/uncovered statement is computed over.
///
/// This is an enum rather than a string because the failure mode of a
/// typo is silent and backwards: a misspelled entry makes a *covered*
/// ecosystem read as uncovered, which is a false claim of exactly the
/// kind this layer exists to catch. `invariants::report` gates the
/// variants against the document's rows in both directions, so a doc
/// rename reddens the lane instead of quietly shrinking the covered set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EcosystemId {
    Apk,
    Cargo,
    Conan,
    Deb,
    Deno,
    Gem,
    Golang,
    Haskell,
    Maven,
    Nix,
    Npm,
    Nuget,
    Pip,
    PantsPython,
    PantsJvm,
    PantsShell,
    PantsGo,
    Kotlin,
    Rpm,
    Swift,
    Vcpkg,
    Yocto,
}

impl EcosystemId {
    /// Every variant, for the bidirectional gate against the catalog doc.
    pub const ALL: &'static [EcosystemId] = &[
        EcosystemId::Apk,
        EcosystemId::Cargo,
        EcosystemId::Conan,
        EcosystemId::Deb,
        EcosystemId::Deno,
        EcosystemId::Gem,
        EcosystemId::Golang,
        EcosystemId::Haskell,
        EcosystemId::Maven,
        EcosystemId::Nix,
        EcosystemId::Npm,
        EcosystemId::Nuget,
        EcosystemId::Pip,
        EcosystemId::PantsPython,
        EcosystemId::PantsJvm,
        EcosystemId::PantsShell,
        EcosystemId::PantsGo,
        EcosystemId::Kotlin,
        EcosystemId::Rpm,
        EcosystemId::Swift,
        EcosystemId::Vcpkg,
        EcosystemId::Yocto,
    ];

    /// The row label in `docs/ecosystems.md`'s coverage matrix, with the
    /// markdown link wrapper stripped. `[golang](#golang)` → `golang`.
    pub fn doc_row(self) -> &'static str {
        match self {
            EcosystemId::Apk => "apk",
            EcosystemId::Cargo => "cargo",
            EcosystemId::Conan => "conan",
            EcosystemId::Deb => "deb",
            EcosystemId::Deno => "deno",
            EcosystemId::Gem => "gem",
            EcosystemId::Golang => "golang",
            EcosystemId::Haskell => "haskell",
            EcosystemId::Maven => "maven",
            EcosystemId::Nix => "nix",
            EcosystemId::Npm => "npm",
            EcosystemId::Nuget => "nuget",
            EcosystemId::Pip => "pip",
            EcosystemId::PantsPython => "pants (Python)",
            EcosystemId::PantsJvm => "pants (JVM)",
            EcosystemId::PantsShell => "pants (shell)",
            EcosystemId::PantsGo => "pants (Go)",
            EcosystemId::Kotlin => "kotlin",
            EcosystemId::Rpm => "rpm",
            EcosystemId::Swift => "swift",
            EcosystemId::Vcpkg => "vcpkg",
            EcosystemId::Yocto => "yocto",
        }
    }
}

/// How the harness invokes `waybill sbom scan` for a target.
pub enum ScanMode {
    /// `--offline`: waybill makes no network call. Every target but the
    /// closure one.
    Offline,
    /// `--nix-closure --nix-closure-attr <attr>`, which `--offline`
    /// refuses by design (m1034: resolving a flake can fetch inputs, and
    /// nix's own `--offline` governs substituters, not flake inputs).
    ///
    /// The one sanctioned exception to the offline rule. To keep it as
    /// close to offline as the tier allows: hydration runs
    /// `nix flake archive` first, so every input is in the store before
    /// the scan and nix has nothing to fetch; and the scan turns off
    /// waybill's own online enrichment (`--no-deps-dev
    /// --no-clearly-defined`), so nix is the only process that could
    /// reach the network at all.
    ///
    /// `allow_ifd` adds `--nix-allow-ifd` (feature 1283). Evaluating such a
    /// flake builds derivations — cabal2nix runs, for callCabal2nix — so nix
    /// may substitute or build during the scan itself, beyond what the
    /// pre-warm put in the store. Only for flakes whose code is pinned and
    /// public here, which is every corpus target by FR-003.
    NixClosure { attr: &'static str, allow_ifd: bool },
}

pub enum SourceKind {
    Git { clone_url: &'static str },
    OciImage { image_ref: &'static str },
}

pub enum PinnedRef {
    Sha { hex: &'static str },
    Digest { algo_hex: &'static str },
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub enum Ecosystem {
    Go,
    Rust,
    Npm,
    Python,
    JavaMaven,
    Haskell,
    PolyglotImage,
}

/// The corpus manifest — populated per US1 / US2 per tasks.md.
/// Empty until at least T017 (go-cobra) lands.
pub const TARGETS: &[CorpusTarget] = &[
    // T017 (US1) — Go source target:
    CorpusTarget {
        name: "go-cobra",
        source: SourceKind::Git { clone_url: "https://github.com/spf13/cobra" },
        pinned: PinnedRef::Sha {
            // v1.9.1 — resolved via `git ls-remote --tags https://github.com/spf13/cobra v1.9.1`
            hex: "a655097faf7d54f78933a815984b9919d51a05d2",
        },
        ecosystem: Ecosystem::Go,
        exercises: "m194 US1 (Go stdlib edge synthesis) + m053 main-module version-resolution + m055 transitive-edges",
        reader_ecosystems: &[EcosystemId::Golang],
        expectations: super::expectations::go_cobra_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // #879 — the first MULTI-MODULE Go target. `go-cobra` and
    // `pants-example-golang` each have one go.sum, so the path where
    // several modules in one tree declare the same dependency had no corpus
    // coverage at all. Two defects lived there, both fixed in #1066: a
    // shared module recorded only the first declaring go.sum, and every
    // module after the first that shared a `go` version lost its stdlib
    // edge.
    //
    // Measured before adding, offline, in this harness's configuration:
    // 29 go.mod / 29 go.sum, 334 components, every one of the 29 modules
    // linked to stdlib, and `testify@v1.12.1` recorded in all 29 go.sum
    // files. Before #1066 the same tree gave 2 stdlib edges and no
    // component with more than one go.sum occurrence.
    CorpusTarget {
        name: "go-opentelemetry",
        source: SourceKind::Git {
            clone_url: "https://github.com/open-telemetry/opentelemetry-go",
        },
        pinned: PinnedRef::Sha {
            // HEAD of `main` as of 2026-10-01.
            hex: "55899e389dcbc559393069a2a46dac41a88b0772",
        },
        ecosystem: Ecosystem::Go,
        exercises: "#879 multi-module Go: a dependency shared by several modules records \
                    every declaring go.sum, and every module sharing a `go` version keeps \
                    its stdlib edge",
        reader_ecosystems: &[EcosystemId::Golang, EcosystemId::Pip],
        expectations: super::expectations::go_opentelemetry_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // The first corpus target that runs `--nix-closure`, so the first to
    // exercise milestones 1034 (closure query), 1035 (closure-derived
    // components, patch evidence) and 1050 (nixpkgs declaration pass) end to
    // end. Until it existed those tiers had unit tests and no corpus
    // coverage, because every target ran `--offline`, which the tier refuses.
    //
    // moat is the project milestone 1034/1035 measured against. Measured
    // here before adding (aarch64-darwin, so counts differ from CI's
    // x86_64-linux closure, which the goldens pin): 1,275 derivations,
    // all four roles populated (264 artifact-input / 134 build-tooling /
    // 52 both / 825 unreferenced), 316 closure components appended and 32
    // merged into manifest-derived ones, 187 patches of which 18 distinct
    // CVEs, and 280 members checked by the declaration pass. Its
    // `flake.lock` pins nixpkgs `a799d3e3` — the revision #1051's census
    // was taken at.
    //
    // Not covered: no member of this closure carries
    // `meta.knownVulnerabilities`, so the declaration → VEX path (#1051) is
    // exercised only up to "checked, nothing declared".
    CorpusTarget {
        name: "nix-closure-moat",
        source: SourceKind::Git {
            clone_url: "https://github.com/MercuryTechnologies/moat",
        },
        pinned: PinnedRef::Sha {
            // HEAD of `master` as of 2026-10-02 (last commit 2026-06-11).
            hex: "d06905558ba68b49b17f36c875e97f7234a9c19b",
        },
        ecosystem: Ecosystem::Haskell,
        exercises: "--nix-closure end to end: closure classification and roles (m1034), \
                    closure-derived components and patch evidence (m1035), and the nixpkgs \
                    declaration pass's coverage record (m1050)",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Nix],
        expectations: super::expectations::nix_closure_moat_expectations,
        scan_mode: ScanMode::NixClosure { attr: "default", allow_ifd: false },
        prepare: Prepare::None,
    },
    // Milestone 1423 (T036, FR-016) — the live runtime-closure path.
    //
    // moat's output is in no store on CI, so it only ever exercises the
    // reachability walk. This wrapper flake exposes nixpkgs' `shellcheck`
    // at the same pinned revision (`a799d3e3`): a statically linked Haskell
    // executable whose output cache.nixos.org holds, so the scan's scope
    // comes from the runtime closure the substituter returns, signature-
    // verified, and its Haskell libraries are runtime only by static
    // linking (SC-007). Measured on aarch64-darwin: 5 runtime paths, none
    // of them a Haskell library; 50 libraries linked per the cabal metadata.
    CorpusTarget {
        name: "nix-closure-shellcheck",
        source: SourceKind::Git {
            clone_url: "https://github.com/kusari-sandbox/waybill-fixture-nix-shellcheck",
        },
        pinned: PinnedRef::Sha {
            // Initial commit, 2026-11-11: flake.nix + flake.lock pinning nixpkgs a799d3e3.
            hex: "dc4e4509686df76a2e060a019097e2b7a8167073",
        },
        ecosystem: Ecosystem::Haskell,
        exercises: "--nix-closure scope from the runtime closure a substituter returns, \
                    signature-verified, with statically linked Haskell libraries kept \
                    runtime (m1423)",
        reader_ecosystems: &[EcosystemId::Nix],
        expectations: super::expectations::nix_closure_shellcheck_expectations,
        scan_mode: ScanMode::NixClosure { attr: "default", allow_ifd: false },
        prepare: Prepare::None,
    },
    // Feature 1283 (FR-014, SC-001–SC-003) — three Haskell projects whose
    // flakes need import-from-derivation, so their closure is unreachable
    // without `--nix-allow-ifd`. Measured on aarch64-darwin, refusing IFD:
    // slack-web recalled 6 of 88 real vulnerabilities, openai 7 of 59, and
    // slacklinker degraded (`import-from-derivation-required`); its output
    // only builds on x86_64-linux, which is why truth for all three is
    // produced there (`.github/workflows/recall-truth.yml`) and committed as
    // `recall-truth.json` beside the goldens. Pins are the same commits the
    // measurements used; see
    // `specs/1283-nix-allow-ifd/measurements/recall/targets.tsv`, which the
    // default lane checks against these entries.
    CorpusTarget {
        name: "nix-closure-slack-web",
        source: SourceKind::Git {
            clone_url: "https://github.com/MercuryTechnologies/slack-web",
        },
        pinned: PinnedRef::Sha {
            // HEAD of `master` as of 2026-10-13.
            hex: "7b46273d3723ba37da26e4c4f7a3c5575ae9e837",
        },
        ecosystem: Ecosystem::Haskell,
        exercises: "--nix-closure with --nix-allow-ifd on a callCabal2nix flake (1283): \
                    the closure is read, C217 records the allowance, and the runtime-only \
                    view recalls >= 90% of the recall-truth findings",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Nix],
        expectations: super::expectations::nix_closure_slack_web_expectations,
        scan_mode: ScanMode::NixClosure { attr: "default", allow_ifd: true },
        prepare: Prepare::None,
    },
    CorpusTarget {
        name: "nix-closure-openai",
        source: SourceKind::Git {
            clone_url: "https://github.com/MercuryTechnologies/openai",
        },
        pinned: PinnedRef::Sha {
            // HEAD of `main` as of 2026-08-25.
            hex: "8a357137b9d3f1727b1dbb6ea3574e7b1b0fb4b7",
        },
        ecosystem: Ecosystem::Haskell,
        exercises: "--nix-closure with --nix-allow-ifd on an override overlay plus \
                    packageSourceOverrides (1283); its truth is C libraries reached \
                    through GHC's toolchain",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Nix],
        expectations: super::expectations::nix_closure_openai_expectations,
        scan_mode: ScanMode::NixClosure { attr: "default", allow_ifd: true },
        prepare: Prepare::None,
    },
    CorpusTarget {
        name: "nix-closure-slacklinker",
        source: SourceKind::Git {
            clone_url: "https://github.com/MercuryTechnologies/slacklinker",
        },
        pinned: PinnedRef::Sha {
            // HEAD of `main` as of 2026-10-15.
            hex: "72af26a71622bcf1eb4b84d017677be711c6fc7b",
        },
        ecosystem: Ecosystem::Haskell,
        exercises: "--nix-closure with --nix-allow-ifd on cabal2nix-via-IFD with an \
                    overlay of pinned dependencies (1283); x86_64-linux only",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Nix],
        expectations: super::expectations::nix_closure_slacklinker_expectations,
        scan_mode: ScanMode::NixClosure { attr: "default", allow_ifd: true },
        prepare: Prepare::None,
    },
    // T022 (US2) — Rust source target:
    CorpusTarget {
        name: "rust-ripgrep",
        source: SourceKind::Git { clone_url: "https://github.com/BurntSushi/ripgrep" },
        pinned: PinnedRef::Sha {
            // 14.1.1 — resolved via `git ls-remote --tags https://github.com/BurntSushi/ripgrep 14.1.1`
            hex: "0e8390a66fbcf6eeac1aeb0541b367663a597c79",
        },
        ecosystem: Ecosystem::Rust,
        exercises: "m064 cargo main-module + m087 workspace-version + m088 procmacro edges",
        reader_ecosystems: &[EcosystemId::Cargo],
        expectations: super::expectations::rust_ripgrep_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // T025 (US2) — npm source target:
    CorpusTarget {
        name: "npm-express",
        source: SourceKind::Git { clone_url: "https://github.com/expressjs/express" },
        pinned: PinnedRef::Sha {
            // v5.1.0 — resolved via `git ls-remote --tags https://github.com/expressjs/express v5.1.0`
            hex: "e99649895f714c9dc9b3538e2cb0f58954f0ecfa",
        },
        ecosystem: Ecosystem::Npm,
        exercises: "m066 npm main-module + m147 peer-edges + m180 optional-dep classification",
        reader_ecosystems: &[EcosystemId::Npm],
        expectations: super::expectations::npm_express_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // T028 (US2) — Python source target:
    CorpusTarget {
        name: "python-flask",
        source: SourceKind::Git { clone_url: "https://github.com/pallets/flask" },
        pinned: PinnedRef::Sha {
            // 3.1.2 — resolved via `git ls-remote --tags https://github.com/pallets/flask 3.1.2`
            hex: "80be49be88b534d2a72ef6bf5ea4aabf89f3305b",
        },
        ecosystem: Ecosystem::Python,
        exercises: "m068 pip main-module + m183 pip extras/optional",
        reader_ecosystems: &[EcosystemId::Pip],
        expectations: super::expectations::python_flask_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // T031 (US2) — Java/Maven source target:
    CorpusTarget {
        name: "maven-guice",
        source: SourceKind::Git { clone_url: "https://github.com/google/guice" },
        pinned: PinnedRef::Sha {
            // 7.0.0 — resolved via `git ls-remote --tags https://github.com/google/guice 7.0.0`
            hex: "b0e1d0fab0167cd555ab8d262333c1a32db7d492",
        },
        ecosystem: Ecosystem::JavaMaven,
        exercises: "m070 Maven main-module + m085 Maven SPDX dep edges + m184 optional deps",
        reader_ecosystems: &[EcosystemId::Maven],
        expectations: super::expectations::maven_guice_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // T034 (US2) — Polyglot container image target:
    CorpusTarget {
        name: "image-postgres16",
        source: SourceKind::OciImage {
            image_ref: "docker.io/library/postgres:16",
        },
        pinned: PinnedRef::Digest {
            // m196 US2 — resolved 2026-07-15 via:
            //   docker manifest inspect --verbose docker.io/library/postgres:16 \
            //     | jq -r '.[] | select(.Descriptor.platform.architecture == "amd64"
            //         and .Descriptor.platform.os == "linux"
            //         and (.Descriptor.platform.variant // "") == "") | .Descriptor.digest'
            // linux/amd64-specific digest — the nightly runner is ubuntu-latest
            // (amd64), so pinning the amd64 platform descriptor guarantees
            // reproducibility. Multi-arch top-level manifest would drift per-runner.
            algo_hex: "sha256:4c9405bdf36a7a96c5637acec4b39545681f0d2154a7b1e622890607aad6bf56",
        },
        ecosystem: Ecosystem::PolyglotImage,
        exercises: "deb reader + Go BuildInfo (gosu bin) + m177 TransitiveEdgesUnresolvable classifier",
        reader_ecosystems: &[EcosystemId::Deb, EcosystemId::Golang],
        expectations: super::expectations::image_postgres16_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // Pants example repos — permanent regression gates for m223 (pex-lockfile
    // reader), m224 (coursier-JVM), m226 (Pants Go enricher), m672 (front-
    // matter tolerance + `[python.resolves]` map), m673 (repo-root +
    // `lockfiles/` discovery), m674 (uv.lock reader + Pants FR-002 fallback).
    // Forked into kusari-sandbox/* as insurance against upstream force-push
    // or deletion; refresh via `git fetch upstream && git merge upstream/main`
    // in each fork, then bump the SHA below.
    CorpusTarget {
        name: "pants-example-python",
        source: SourceKind::Git {
            clone_url: "https://github.com/kusari-sandbox/example-python",
        },
        pinned: PinnedRef::Sha {
            // Fork of pantsbuild/example-python HEAD as of 2026-09-02
            hex: "e8cfd79b5e2670b242d2e680515473fa48a2b6b2",
        },
        ecosystem: Ecosystem::Python,
        exercises: "m673 US1 (repo-root `python-default.lock` discovery) + m223 Pants pex-lockfile reader",
        reader_ecosystems: &[EcosystemId::PantsPython, EcosystemId::Pip],
        expectations: super::expectations::pants_example_python_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    CorpusTarget {
        name: "pants-example-django",
        source: SourceKind::Git {
            clone_url: "https://github.com/kusari-sandbox/example-django",
        },
        pinned: PinnedRef::Sha {
            // Fork of pantsbuild/example-django HEAD as of 2026-09-02
            hex: "7da716ffb9af72c9ab5d10d43c221ae7d6469ad9",
        },
        ecosystem: Ecosystem::Python,
        exercises: "m673 US2 (`lockfiles/python-default.lock` discovery) + m223 Pants pex-lockfile reader",
        reader_ecosystems: &[EcosystemId::PantsPython, EcosystemId::Pip],
        expectations: super::expectations::pants_example_django_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // Feature 676 (issue #756 fix) — re-enable pants-example-jvm now that
    // the m224 reader accepts both string and coord-table shapes for the
    // `dependencies` field. Fork was created during PR #757 preparation.
    CorpusTarget {
        name: "pants-example-jvm",
        source: SourceKind::Git {
            clone_url: "https://github.com/kusari-sandbox/example-jvm",
        },
        pinned: PinnedRef::Sha {
            // Fork of pantsbuild/example-jvm HEAD as of 2026-09-02
            hex: "675ee75d36f2c1b096b0def51efcfffd02bd1251",
        },
        ecosystem: Ecosystem::JavaMaven,
        exercises: "m224 Pants coursier-JVM reader (3rdparty/jvm/default.lock) — \
                    unblocked by #676 (coord-table directDependencies + \
                    dependencies fix)",
        reader_ecosystems: &[EcosystemId::PantsJvm],
        expectations: super::expectations::pants_example_jvm_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // #925 — the first polyglot Pants target: `[python.resolves]` and
    // `[jvm.resolves]` in one pants.toml. The pantsbuild/example-* repos are
    // single-language by design. Pinned upstream; no changes were needed.
    // Scanning it found #1099 (--split=resolve and a missing --output-dir)
    // and #1100 (pypi names not matched under full PEP 503).
    CorpusTarget {
        name: "pants-clojure-polyglot",
        source: SourceKind::Git {
            clone_url: "https://github.com/enragedginger/pants_backend_clojure",
        },
        pinned: PinnedRef::Sha {
            // HEAD as of 2026-10-03 — `git ls-remote <url> HEAD`
            hex: "e068ffbaa61c83973ddad5c65a2002fde3025dfe",
        },
        ecosystem: Ecosystem::Python,
        exercises: "m223 Pants pex reader + m224 coursier-JVM reader in one repo; \
                    resolve membership across both namespaces (m868/#919)",
        reader_ecosystems: &[EcosystemId::PantsPython, EcosystemId::PantsJvm],
        expectations: super::expectations::pants_clojure_polyglot_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    CorpusTarget {
        name: "pants-example-golang",
        source: SourceKind::Git {
            clone_url: "https://github.com/kusari-sandbox/example-golang",
        },
        pinned: PinnedRef::Sha {
            // Fork of pantsbuild/example-golang HEAD as of 2026-09-02
            hex: "048c22e53f0fac68a4b1d49e1c99b8ce6746cf0a",
        },
        ecosystem: Ecosystem::Go,
        exercises: "m226 Pants Go enricher + m053/m055 Go go.sum reader",
        reader_ecosystems: &[EcosystemId::Golang, EcosystemId::PantsGo],
        expectations: super::expectations::pants_example_golang_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // Feature 675 — Pants JavaScript / npm regression gate.
    // Locks in current behavior of the standard npm reader stack
    // (m066 + m147 + m180) against a Pants-managed JS monorepo.
    // Issue #760 tracks the follow-up "option A" pants_js enricher;
    // this entry is the "option B" corpus-only regression gate.
    // Layer 2 goldens are JS-filtered per FR-008 clarification.
    CorpusTarget {
        name: "pants-example-javascript",
        source: SourceKind::Git {
            clone_url: "https://github.com/kusari-sandbox/example-javascript",
        },
        pinned: PinnedRef::Sha {
            // Fork of pantsbuild/example-javascript HEAD as of 2026-09-03
            hex: "da76d5dbb407d82c136cfe8f18dc06f3c8a440e5",
        },
        ecosystem: Ecosystem::Npm,
        exercises: "npm reader stack (m066 + m147 + m180) against a \
                    Pants-managed JavaScript monorepo — regression-locks \
                    issue #760 option-B behavior",
        reader_ecosystems: &[EcosystemId::Npm],
        expectations: super::expectations::pants_example_javascript_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // #898 — Haskell source target. The FIRST Haskell target in either
    // corpus; its absence is what let the #891 defects live, and the gap
    // recurred as #937, #936, #938 and #943 in a single week, each found by
    // hand rather than by a gate.
    //
    // Pinned upstream by SHA rather than through a kusari-sandbox mirror,
    // matching go-cobra / rust-ripgrep / npm-express / python-flask /
    // maven-guice. A commit SHA is already immutable; the Pants examples are
    // mirrored for reasons specific to them.
    //
    // Verified at this revision before pinning: no `cabal.project.freeze` and
    // no `stack.yaml.lock` (so the design-tier path is exercised, not a
    // lockfile path); six `*.cabal` manifests across six directories, one
    // reached through a `benchmarks/examples -> ../examples` symlink; eight
    // `build-depends:` blocks and five conditional branches in the root
    // manifest; 58 distinct declared dependencies, 48 of them in `aeson.cabal`
    // alone. That denominator is what SC-002 measures against.
    CorpusTarget {
        name: "haskell-aeson",
        source: SourceKind::Git { clone_url: "https://github.com/haskell/aeson" },
        pinned: PinnedRef::Sha {
            // v2.3.2.0 — resolved via `git ls-remote --tags https://github.com/haskell/aeson v2.3.2.0`
            hex: "682162c66d26a770fbfb6271c797e646bc5c4f2e",
        },
        ecosystem: Ecosystem::Haskell,
        exercises: "m143 .cabal design-tier emission + #936 cross-manifest constraint union + #938 per-dependency lockfile scoping + #943 case-preserving Hackage identifiers",
        reader_ecosystems: &[EcosystemId::Haskell],
        expectations: super::expectations::haskell_aeson_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // The SECOND corpus target that resolves through nixpkgs, and the reason
    // it exists: until it did, `haskell-language-server` was the only one, so
    // every statement about nixpkgs Haskell resolution — including "100%
    // agreement with `nix eval`" after #1032 and #1033 — was a statement about
    // one project rather than about waybill.
    //
    // It was chosen for three properties, each verified before it was added:
    //
    //   * a DIFFERENT pinned nixpkgs revision (567a49d1…, against HLS's
    //     cbb5cf35…), so a defect specific to one revision's package set
    //     cannot hide behind agreement on the other;
    //
    //   * a DIFFERENT `cabal.project` shape. HLS lists directories
    //     explicitly; this declares `packages: code/*/*.cabal`, a two-wildcard
    //     glob. Issue #1032's filter has to handle both, and the glob arm was
    //     otherwise unexercised by any corpus target;
    //
    //   * a large TRANSITIVE population — 59 declared against 189 transitive,
    //     1,469 closure edges. #1033's defect lived on the transitive path
    //     and waybill's version-disagreement detector still does not cover it,
    //     so that is where an undisclosed wrong answer would appear.
    //
    // Measured against `nix eval` before adding: 217 agree, 4 disclosed,
    // 0 absent, 0 disagreeing.
    CorpusTarget {
        name: "haskell-security-advisories",
        source: SourceKind::Git {
            clone_url: "https://github.com/haskell/security-advisories",
        },
        pinned: PinnedRef::Sha {
            // HEAD of `main` as of 2026-09-28.
            hex: "4dc0b9b921bd71688388b1cd8486c26fde568b76",
        },
        ecosystem: Ecosystem::Haskell,
        exercises: "nixpkgs-backed Haskell resolution at a second revision (#971 oracle \
                    generality), the #1032 cabal.project glob arm (`code/*/*.cabal`), and \
                    the transitive closure path where #1033's defect lived",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Nix],
        expectations: super::expectations::haskell_security_advisories_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // #969 — the FIRST corpus target that exercises nixpkgs-backed Haskell
    // version resolution. `haskell-aeson` has no `flake.lock` at all, so the
    // whole #947 code path was uncovered by any corpus target; every one of
    // its four defects was caught by hand or by CI, none by a test.
    //
    // The decisive property is the `flake.lock` shape. Verified at the
    // pinned tag (not merely at master):
    //
    //   locked   {owner: NixOS, repo: nixpkgs, rev: cbb5cf35…}
    //   original {owner: NixOS, repo: nixpkgs, ref: nixpkgs-unstable}
    //
    // `original.ref` set with `original.rev` ABSENT, and `locked.rev`
    // present. That is the ordinary shape -- and it is exactly what the
    // #947 gate rejected, resolving 0 of 19 and 0 of 44 on two real
    // repositories. Every fixture written for that milestone encoded the
    // same assumption as the code, so the whole suite agreed with the bug.
    // This target would have failed on its first CI run.
    //
    // Also verified at this revision: `flake.lock` present,
    // `cabal.project.freeze` and `stack.yaml.lock` ABSENT (so the design
    // tier is exercised, not a lockfile path), and `flake.nix` naming five
    // GHC series (ghc96/98/910/912/914), which is what drives the candidate
    // set the boot-library union is taken over.
    //
    // Size was measured before pinning rather than assumed: 25.9 MB against
    // `haskell/aeson`'s 41.5 MB, so this does NOT raise the corpus's largest
    // clone.
    CorpusTarget {
        name: "haskell-language-server",
        source: SourceKind::Git {
            clone_url: "https://github.com/haskell/haskell-language-server",
        },
        pinned: PinnedRef::Sha {
            // 2.15.0.0 -- resolved via
            // `git ls-remote --tags https://github.com/haskell/haskell-language-server 2.15.0.0`
            hex: "1b4b3c6bdd2bf8d1e1182e2e770f5dea9198db80",
        },
        ecosystem: Ecosystem::Haskell,
        exercises: "m926 nixpkgs-backed Haskell version resolution (#947) -- \
                    the flake.lock gate, package-set version + native SHA-256 \
                    assignment, boot-library classification, and the #973 \
                    document-scope resolution record",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Nix],
        expectations: super::expectations::haskell_language_server_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // #1677 — hpack monorepos, so #1673–#1676 are measured on real projects
    // rather than synthetic fixtures. No earlier Haskell target uses these
    // constructs: haskell-aeson, haskell-language-server and
    // haskell-security-advisories are `.cabal`-driven, and the Nix targets
    // have at most one `package.yaml`. These goldens record the behaviour
    // before #1673–#1676 land, so each fix shows as a golden diff.
    //
    // Every target below commits the hpack-generated `.cabal` beside each
    // `package.yaml`, and waybill falls back to that file when the
    // `package.yaml` cannot be read, which hides the loss. So each target
    // whose loss is masked has a second entry scanned with the generated
    // files removed (`Prepare::RemoveHpackGeneratedCabal`). Measured at
    // `main` 8e5080df with the scans this harness makes:
    //
    //   target            committed (hackage / main modules)   generated .cabal removed
    //   hs-opentelemetry  127 / 37                             89 / 21
    //   lootbox            62 / 7                               7 / 0
    //   hs-temporal-sdk    73 / 7                              73 / 7  (no variant: all read)
    //   ogmios            102 / 7                               0 / 0
    //
    // #1676 (root-only drops nested Haskell packages) is not reachable with
    // these four: `--project-discovery=root-only` gives identical output on
    // each, because none has a root manifest of another ecosystem, so
    // root-only falls back to full scope. No root-only entry is added.
    //
    // hs-opentelemetry: the largest unread population. 24 `package.yaml`
    // seen, 8 read, 16 unread on YAML anchors defined in an `!include`d file
    // (#1673). A `callCabal2nix` flake, so a later `--nix-closure` entry with
    // `allow_ifd` can reuse this pin. 12 MB on GitHub.
    CorpusTarget {
        name: "hpack-hs-opentelemetry",
        source: SourceKind::Git { clone_url: "https://github.com/iand675/hs-opentelemetry" },
        pinned: PinnedRef::Sha { hex: "25f5b2d65744af384e06f61040e5c037d7cb8db9" },
        ecosystem: Ecosystem::Haskell,
        exercises: "#1673 hpack anchors defined in an !include'd file (16 of 24 package.yaml unread), as committed (generated .cabal fallback)",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Nix],
        expectations: super::expectations::hpack_hs_opentelemetry_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // The same pin with the 24 hpack-generated `.cabal` removed: the 16 unread
    // manifests' packages disappear (127 -> 89 hackage, 37 -> 21 main
    // modules), which is what #1673 has to restore.
    CorpusTarget {
        name: "hpack-hs-opentelemetry-no-generated-cabal",
        source: SourceKind::Git { clone_url: "https://github.com/iand675/hs-opentelemetry" },
        pinned: PinnedRef::Sha { hex: "25f5b2d65744af384e06f61040e5c037d7cb8db9" },
        ecosystem: Ecosystem::Haskell,
        exercises: "#1673 with the hpack-generated .cabal removed, so the unread manifests' loss is visible",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Nix],
        expectations: super::expectations::hpack_hs_opentelemetry_no_generated_cabal_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::RemoveHpackGeneratedCabal,
    },
    // lootbox: the only public duplicate-`<<` merge key found (#1674). 7
    // `package.yaml` seen, 1 read, 6 unread (5 anchors, 1 duplicate `<<`).
    // 0.5 MB on GitHub. No licence is declared; the golden records only
    // derived metadata, as every corpus golden does.
    CorpusTarget {
        name: "hpack-lootbox",
        source: SourceKind::Git { clone_url: "https://github.com/serokell/lootbox" },
        pinned: PinnedRef::Sha { hex: "2cd7b1e0fde3888593404d1e1842d45e1b62bb6c" },
        ecosystem: Ecosystem::Haskell,
        exercises: "#1674 YAML merge keys, including a duplicate << (6 of 7 package.yaml unread), as committed",
        reader_ecosystems: &[EcosystemId::Haskell],
        expectations: super::expectations::hpack_lootbox_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // lootbox without its 7 generated `.cabal`: 62 -> 7 hackage, 7 -> 0 main
    // modules.
    CorpusTarget {
        name: "hpack-lootbox-no-generated-cabal",
        source: SourceKind::Git { clone_url: "https://github.com/serokell/lootbox" },
        pinned: PinnedRef::Sha { hex: "2cd7b1e0fde3888593404d1e1842d45e1b62bb6c" },
        ecosystem: Ecosystem::Haskell,
        exercises: "#1674 with the hpack-generated .cabal removed",
        reader_ecosystems: &[EcosystemId::Haskell],
        expectations: super::expectations::hpack_lootbox_no_generated_cabal_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::RemoveHpackGeneratedCabal,
    },
    // hs-temporal-sdk: `!include` that reads partially rather than failing
    // (#1673's partial arm). 7 seen, 7 read, 6 partial. Every manifest is
    // read, so removing the generated `.cabal` changes nothing and there is
    // no second entry. Also a `callCabal2nix` flake, and 354 Rust crates
    // from the SDK core's `Cargo.lock`. 8.9 MB on GitHub.
    CorpusTarget {
        name: "hpack-hs-temporal-sdk",
        source: SourceKind::Git { clone_url: "https://github.com/mercury/hs-temporal-sdk" },
        pinned: PinnedRef::Sha { hex: "d24313e37a009cc4121012e509e16a3e749811d3" },
        ecosystem: Ecosystem::Haskell,
        exercises: "#1673 partial reads through !include (6 of 7 partial), plus Cargo.lock and a flake",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Cargo, EcosystemId::Nix],
        expectations: super::expectations::hpack_hs_temporal_sdk_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // ogmios: a complete failure, 8 seen and 8 unread on anchors (#1675,
    // salvage from an unreadable manifest). Also 1,031 npm components from
    // its clients' `yarn.lock`. 71 MB on GitHub, the corpus's largest clone
    // (haskell-aeson was 41.5 MB). BardurArantsson/cqrs (7 unread, all on
    // anchors) is the smaller fallback #1677 lists.
    CorpusTarget {
        name: "hpack-ogmios",
        source: SourceKind::Git { clone_url: "https://github.com/CardanoSolutions/ogmios" },
        pinned: PinnedRef::Sha { hex: "435189aea2d9a047dc395a6f1cdef737d52f1cbe" },
        ecosystem: Ecosystem::Haskell,
        exercises: "#1675 a complete hpack failure (8 of 8 package.yaml unread), as committed",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Npm],
        expectations: super::expectations::hpack_ogmios_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::None,
    },
    // ogmios without its 8 generated `.cabal`: 102 -> 0 hackage. Nothing of
    // the Haskell project is reported, the case #1675 is about.
    CorpusTarget {
        name: "hpack-ogmios-no-generated-cabal",
        source: SourceKind::Git { clone_url: "https://github.com/CardanoSolutions/ogmios" },
        pinned: PinnedRef::Sha { hex: "435189aea2d9a047dc395a6f1cdef737d52f1cbe" },
        ecosystem: Ecosystem::Haskell,
        exercises: "#1675 with the hpack-generated .cabal removed: no Haskell component survives",
        reader_ecosystems: &[EcosystemId::Haskell, EcosystemId::Npm],
        expectations: super::expectations::hpack_ogmios_no_generated_cabal_expectations,
        scan_mode: ScanMode::Offline,
        prepare: Prepare::RemoveHpackGeneratedCabal,
    },
];
