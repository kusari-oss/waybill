// Milestone 003 T012: production code MUST NOT use `.unwrap()` — see
// `.specify/memory/constitution.md` Principle IV and
// `specs/003-multi-ecosystem-expansion/research.md` R10. Test modules
// opt back in via `#[cfg_attr(test, allow(clippy::unwrap_used))]` on
// their `#[cfg(test)] mod tests` block; see existing examples in
// `scan_fs/package_db/npm.rs` and friends.
#![deny(clippy::unwrap_used)]

use clap::{Parser, Subcommand, ValueEnum};
use tracing_subscriber::EnvFilter;

/// Lifecycle-scope variants the `--exclude-scope` flag accepts:
/// every `waybill_common::resolution::LifecycleScope` except
/// `Runtime`, which is deliberately not exposed because excluding it
/// would produce an empty SBOM. Milestone 052/part-3; `Optional`
/// added by #1275.
///
/// This enum mirrors a lattice that lives in another crate, and
/// `Optional` is why it carries [`ExcludeScopeArg::from_lifecycle_scope`]
/// rather than only the forward map. m179 added `Optional` to
/// `LifecycleScope` four milestones after this flag shipped and did
/// not extend this list, so the flag could not name a scope waybill
/// assigns — including the one the #1209 propagation pass infers on
/// the only hermetic fixture where it does the work. Nothing failed:
/// both enums were internally consistent and nothing compared them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
#[clap(rename_all = "lowercase")]
pub enum ExcludeScopeArg {
    Dev,
    Build,
    Test,
    /// A dependency the consumer may or may not install. Excluding it
    /// answers a different question from excluding `dev`: a dev
    /// dependency does not ship, an optional one may.
    Optional,
}

impl ExcludeScopeArg {
    pub fn as_lifecycle_scope(self) -> waybill_common::resolution::LifecycleScope {
        use waybill_common::resolution::LifecycleScope;
        match self {
            ExcludeScopeArg::Dev => LifecycleScope::Development,
            ExcludeScopeArg::Build => LifecycleScope::Build,
            ExcludeScopeArg::Test => LifecycleScope::Test,
            ExcludeScopeArg::Optional => LifecycleScope::Optional,
        }
    }

    /// The flag value that excludes `scope`, or `None` for a scope
    /// the flag deliberately does not expose.
    ///
    /// The reverse direction exists for its exhaustiveness, not for
    /// its callers: a sixth `LifecycleScope` variant fails to compile
    /// here, where the forward map above would have accepted it in
    /// silence. Whoever adds it must then say which this is —
    /// a droppable scope, or another `Runtime`-style exception — and
    /// `the_flag_covers_every_scope_but_runtime` holds them to it.
    pub fn from_lifecycle_scope(
        scope: waybill_common::resolution::LifecycleScope,
    ) -> Option<Self> {
        use waybill_common::resolution::LifecycleScope;
        match scope {
            LifecycleScope::Development => Some(ExcludeScopeArg::Dev),
            LifecycleScope::Build => Some(ExcludeScopeArg::Build),
            LifecycleScope::Test => Some(ExcludeScopeArg::Test),
            LifecycleScope::Optional => Some(ExcludeScopeArg::Optional),
            // Excluding runtime would empty the document.
            LifecycleScope::Runtime => None,
        }
    }
}

mod attestation;
mod cli;
mod config;
mod edit;
mod enrich;
mod error;
// Spec 2025 phase 4h: the writers and the supplement are in `waybill-sbom`.
use waybill_sbom::generate;
mod policy;
mod report;
use waybill_scan::resolve;
mod sbom;
use waybill_scan::scan_fs;
use waybill_sbom::supplement;
#[cfg(test)]
mod testing;
// Spec 1954 and 1955: source and key audits over the whole program, kept in
// this crate because they read `parity` and every crate's source.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod source_mechanism_guard;
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod annotation_key_audit;
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod document_fact_audit;
// The Go resolver's and rpm's tests that read the fixtures cache, whose
// directory this crate's build script provides (spec 2025).
#[cfg(test)]
mod go_fixture_tests;
#[cfg(test)]
mod rpm_fixture_tests;
mod trace;
// Spec 2025: the version lives in `waybill-version`, read as `crate::version`.
use waybill_version as version;

#[derive(Parser)]
#[command(
    name = "waybill",
    version = crate::version::VERSION,
    about = "SBOM generator with optional eBPF build-tracing",
    long_about = "SBOM generator.\n\n\
                  - `waybill sbom scan` (stable): filesystem / image scanning with \
                  lockfile-aware dep-graph extraction. Cross-platform, no privileges.\n\
                  - `waybill sbom verify` / `policy init` / `sbom enrich` (stable): \
                  signed attestation verification + in-toto layouts + RFC 6902 \
                  SBOM enrichment.\n\
                  - `waybill trace` (experimental, Linux only): eBPF-based build-time \
                  capture. Produces attestations bound to the build event. Requires \
                  CAP_BPF + CAP_PERFMON; 2-3× slowdown on syscall-heavy builds. See \
                  docs/user-guide/quickstart.md for stability notes."
)]
struct Cli {
    /// Disable all outbound network calls (deps.dev license/CPE lookups,
    /// deps.dev hash queries). When set, enrichment falls back to what
    /// can be derived from the local filesystem and package databases
    /// alone. Useful for air-gapped scanners, reproducible-build
    /// environments, and CI runs that can't reach the internet.
    ///
    /// Accepted forms: `--offline` (alone, equivalent to `--offline=true`),
    /// `--offline=true`, `--offline=false`. The `=` is required when a
    /// value is supplied (e.g. `--offline true` is rejected); this keeps
    /// the next positional argument from being silently consumed.
    #[arg(
        long,
        global = true,
        require_equals = true,
        num_args = 0..=1,
        default_value_t = false,
        default_missing_value = "true",
    )]
    offline: bool,

    /// Skip Go build-inclusion classification (~30-50% scan-time savings on Go projects).
    #[arg(
        long = "no-go-mod-why",
        global = true,
        long_help = "\
Skip Go package-level build-inclusion classification.

By default, when a `go` toolchain is found on PATH during a Go source scan, \
waybill runs `go mod why -m -vendor` against each main module (modules batched in chunks of \
up to 500 per invocation with a defensive argv-length guard; 60-second total budget shared \
across the scan) to classify `go.sum`-fallback modules that sit outside the build graph:
  - not needed        → CDX `scope: \"excluded\"` + `waybill:build-inclusion: not-needed`
  - test-only         → test lifecycle scope + `waybill:lifecycle-scope-derivation: go-mod-why`
  - needed by any main module → emitted unchanged

WHEN TO USE:
  * Scanning large Go monorepos (kubernetes, moby, podman) where scan wall-time matters.
  * You don't need fine-grained dev/build/test edge typing.
  * Empirical: podman 4.4s → 2.5s (~45% faster) with this flag set.

WHEN NOT TO USE:
  * You need CDX `scope: excluded` on test-only modules for downstream vulnerability filtering.
  * You care about the m179 typed dev/build/test dep-edge classification.

With this flag set, the subprocess never runs and affected modules keep the conservative \
always-on `waybill:build-inclusion: unknown` marker instead. Output is otherwise byte-identical.

Also settable via `WAYBILL_NO_GO_MOD_WHY` (any non-empty value other than `0` disables). \
Flag or env var — either one disables. Milestone 112.\
"
    )]
    no_go_mod_why: bool,

    /// Drop components whose lifecycle scope matches any of the
    /// listed values. Comma-separated. Valid values: `dev`,
    /// `build`, `test`, `optional`. Runtime-scope is always retained
    /// (excluding all runtime would produce an empty SBOM).
    ///
    /// Example: `--exclude-scope dev,build,test` produces the
    /// strict "what shipped to production" view (alpha.9 default
    /// behavior). `--exclude-scope test` drops only test deps;
    /// `--exclude-scope dev,build` keeps test for security-audit
    /// workflows.
    ///
    /// `optional` is not a fourth flavor of "does not ship": an
    /// optional dependency is one the consumer MAY install, so
    /// dropping it answers a different question from dropping a dev
    /// dependency, and a document filtered with it describes a build
    /// that declined every optional. Name it deliberately rather
    /// than reaching for it as part of "everything but runtime".
    ///
    /// Components the #1209 propagation pass scoped carry
    /// `waybill:lifecycle-scope-derivation = transitive`, and this
    /// flag drops them on the same footing as the declared members
    /// they were inferred from.
    ///
    /// When omitted, waybill emits all scopes (Runtime +
    /// Development + Build + Test + Optional) — the milestone-052
    /// default.
    ///
    /// Read by `sbom scan`. `sbom edit` refuses it; use
    /// `--drop 'scope=…'` there (#1422).
    #[arg(long, global = true, value_delimiter = ',')]
    exclude_scope: Vec<ExcludeScopeArg>,

    /// Skip directory subtrees matching the given path or glob pattern
    /// during scan. Repeatable for multiple entries. Entries containing
    /// glob metacharacters (`*`, `?`, `[`) are treated as patterns
    /// matched at any depth in the tree; entries containing none are
    /// literal paths anchored at the scan root (e.g.
    /// `--exclude-path tests/fixtures` matches `<root>/tests/fixtures`
    /// only, while `--exclude-path '**/testdata'` matches every
    /// `testdata` directory at any depth).
    ///
    /// Honored across every ecosystem walker (cargo, maven, gem, pip,
    /// npm, gradle, nuget, yocto, Go source, Go binary). Additive on
    /// top of the scanner's built-in skip set (`vendor/`,
    /// `node_modules/`, `target/`, `dist/`, `build/`, `__pycache__/`,
    /// `.`-prefixed dirs, the Go-tool unconditional skips of
    /// `testdata/` and `_`-prefixed dirs).
    ///
    /// Also via `WAYBILL_EXCLUDE_PATH` using the platform's path-list
    /// separator (`:` on Unix, `;` on Windows). CLI flags and env-var
    /// entries combine by union.
    ///
    /// When any exclusion is in effect the emitted SBOM carries a
    /// `waybill:exclude-path` envelope annotation listing the active
    /// entries (Constitution Principle X). When omitted the emitted
    /// SBOM is byte-identical to a pre-feature build.
    ///
    /// See docs/user-guide/cli-reference.md#--exclude-path.
    #[arg(long, global = true, action = clap::ArgAction::Append, value_name = "PATH_OR_PATTERN")]
    exclude_path: Vec<String>,

    /// Milestone 119 (#326) — operator-supplied CDX 1.6 JSON
    /// supplement file declaring ground truth the scanner cannot
    /// observe: SaaS dependencies, vendored libraries without
    /// recognizable manifests, license + supplier + copyright
    /// metadata on otherwise-known components.
    ///
    /// At scan startup waybill parses + structurally validates the
    /// file (zero new runtime deps — hand-rolled subset check), then
    /// merges it into the emitted SBOM:
    /// - **Solo entries** (PURL not in scanner output) become new
    ///   components/services tagged `waybill:source-tier = declared`.
    /// - **Collisions** (PURL matches scanner output) resolve via
    ///   the hard/soft split: scanner wins on bytes-derived facts
    ///   (hashes, cpe, canonical purl, version, binary role);
    ///   developer wins on metadata (licenses, supplier, copyright,
    ///   display name, description, externalReferences). Each
    ///   disagreement annotated `waybill:assertion-conflict` for
    ///   audit.
    ///
    /// Safety property: developer CANNOT suppress scanner detection
    /// of bytes-evident content. A supplement asserting "no openssl"
    /// still produces an SBOM containing the openssl the scanner
    /// fingerprinted; the assertion appears as an annotated conflict.
    ///
    /// Provenance: the emitted SBOM carries a document-scope
    /// `waybill:supplement-cdx = <path>@sha256:<hex>` annotation so
    /// consumers can verify which supplement file fed the merge.
    ///
    /// Parse / I/O / schema-validation failures cause non-zero exit
    /// BEFORE any walker begins (Constitution Principle III). No
    /// partial SBOM emitted on supplement failure.
    ///
    /// Single-occurrence in v0.1 (FR-001); the supplement's
    /// `metadata.component` is IGNORED — `--scan-as` continues to
    /// own scan-target identity.
    ///
    /// See `docs/user-guide/cli-reference.md#--supplement-cdx`.
    #[arg(long, global = true, value_name = "PATH")]
    supplement_cdx: Option<std::path::PathBuf>,

    /// Include declared-but-not-on-disk dependencies (manifest SBOM).
    /// By default, waybill emits only components physically present in
    /// the scanned tree or image ("artifact SBOM" — if it's in the
    /// image, it's in the SBOM). When set, also emits: (1) deps.dev-
    /// reported transitives with no on-disk trace
    /// (`source_type = declared-not-cached`); (2) Maven pom.xml-
    /// declared direct deps with no matching JAR or `.m2` cache entry
    /// (`source_type = workspace`); (3) Maven BFS cache-miss
    /// transitives (`source_type = transitive`, no `.pom` on disk).
    /// Auto-enabled for `sbom scan --path` so source-tree scans keep
    /// the "what would be pulled in on build" view; explicit for
    /// `--image` when you want the same permissive output from a
    /// container scan. See docs/reference/sbom-scopes.md ("Scope: artifact vs
    /// manifest SBOM" for the full rationale. Common causes of
    /// declared-but-not-shipped: Maven `<scope>provided</scope>` deps
    /// (servlet-api, etc.), JDK-bundled classes, optional deps,
    /// aggressive shade-plugin metadata stripping, and closure-union
    /// inflation across many observed roots.
    #[arg(long, global = true)]
    include_declared_deps: bool,

    /// Removed (spec 1994, #1863): it never had an effect. Still declared,
    /// hidden, so that giving it is an error naming the removal rather than
    /// clap's "unexpected argument". `WAYBILL_INCLUDE_LEGACY_RPMDB` is not
    /// bound to it: a scan with the variable set warns that it is ignored.
    #[arg(long, global = true, hide = true)]
    include_legacy_rpmdb: bool,

    /// Wall-clock time limit for the entire waybill invocation, in
    /// seconds. If exceeded, waybill emits a tracing::error and exits
    /// with status 124 (POSIX `timeout(1)` convention).
    ///
    /// Use cases: bound a runaway scan in CI; protect a Kubernetes
    /// CronJob's pod-disruption budget; cap exploratory image scans
    /// against unknown content.
    ///
    /// Disabled when omitted or set to 0. Mutually exclusive with no
    /// other flag — it complements `--offline`, registry timeouts,
    /// and the existing `trace run --timeout` (which caps the
    /// SUBPROCESS being traced, not waybill itself; whichever fires
    /// first wins).
    ///
    /// Partial output may not be written when the watchdog fires —
    /// no atomic-flush guarantees apply. Operators who need
    /// "produce-the-best-SBOM-you-can-in-N-seconds" semantics should
    /// pair `--timeout` with `--output` to a specific path and check
    /// for that file's presence after the run.
    #[arg(long, global = true, value_name = "SECONDS")]
    timeout: Option<u64>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)] // m188: ScanArgs continues to grow with per-milestone flags; boxing per variant is more churn than the size delta justifies
enum Commands {
    /// [EXPERIMENTAL, Linux-only] eBPF build-process tracing.
    /// Produces attestations bound to the build event. Requires CAP_BPF +
    /// CAP_PERFMON. Adds ~2-3× wall-clock overhead on syscall-heavy builds.
    /// For most SBOM use cases, prefer `waybill sbom scan`.
    Trace(cli::trace_cmd::TraceCommand),
    /// SBOM generation, enrichment, and validation
    Sbom(cli::sbom_cmd::SbomCommand),
    /// Attestation management
    Attestation(cli::attestation_cmd::AttestationCommand),
    /// In-toto policy layout management (feature 006 US4)
    Policy(cli::policy::PolicyCommand),
    /// Deprecated (spec 1965): the symbol fingerprints are the identity
    /// corpus's data; use `waybill corpus update` and `waybill corpus status`.
    Fingerprints(cli::fingerprints_cmd::FingerprintsCommand),
    /// Diagnostics that report what waybill's readers actually see.
    /// Calls the same functions the emitters do, so an answer here cannot
    /// disagree with what a scan emits.
    Debug(cli::debug_cmd::DebugCommand),
    /// Repository observation — what waybill understood, ignored, and could
    /// not determine (milestone 924, issue #932).
    Repo(cli::report_cmd::RepoCommand),
    /// The catalogers a scan can run, and what `sbom scan --catalogers`
    /// selects them by (spec 1703).
    Catalogers(cli::catalogers_cmd::CatalogersCommand),
    /// The identity corpus: the curated libraries' entries a scan
    /// identifies them by. `update` fetches newer data on request; scans
    /// never fetch it by themselves (spec 1962).
    Corpus(cli::corpus_cmd::CorpusCommand),
}

/// Spec 2022 (FR-006): in a debug build run by a nextest test, one line per
/// run naming that test, in `$WAYBILL_INVOCATION_COUNT_DIR/<run>.log`.
/// `.cargo/config.toml` sets the directory for everything cargo runs;
/// `scripts/verify/scan-budget.py` counts each integration test's runs. The
/// test is in `NEXTEST_ATTEMPT_ID` (`<run>:<binary>$<test>`). A release build
/// never reads either variable.
fn record_invocation() {
    if !cfg!(debug_assertions) {
        return;
    }
    let Some(dir) = std::env::var_os("WAYBILL_INVOCATION_COUNT_DIR").filter(|v| !v.is_empty()) else {
        return;
    };
    let Some((run, test)) = std::env::var("NEXTEST_ATTEMPT_ID").ok().and_then(|a| a.split_once(':').map(|(r, t)| (r.to_string(), t.to_string()))) else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(format!("{run}.log"))) {
        // One short write, appended: concurrent runs do not interleave a line.
        let _ = f.write_all(format!("{test}\n").as_bytes());
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<std::process::ExitCode> {
    // Default: INFO + WARN visible at stderr; users override via RUST_LOG.
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with_writer(std::io::stderr)
        .init();
    record_invocation();

    // Milestone 665: honor the contract clause "Empty string treated
    // as absent" for `WAYBILL_NO_BINARY_SCAN`. clap-derive's `env`
    // attribute reads an empty env-var as a present-but-empty value,
    // which then fails `value_enum` parsing. Strip it before clap
    // sees it so an empty env-var behaves the same as an unset one.
    // See `specs/665-no-binary-scan-flag/contracts/cli-flag.md`
    // §Environment variable.
    if std::env::var_os("WAYBILL_NO_BINARY_SCAN").is_some_and(|v| v.is_empty()) {
        // SAFETY: single-threaded prelude before any async runtime
        // workers spawn — env mutation here is race-free.
        unsafe {
            std::env::remove_var("WAYBILL_NO_BINARY_SCAN");
        }
    }

    let cli = Cli::parse();
    // Spec 1994 (#1863): the flag was removed; it stops the command before
    // anything runs, with clap's usage-error status.
    if cli.include_legacy_rpmdb {
        eprintln!(
            "error: --include-legacy-rpmdb was removed: a Berkeley DB rpm database is not read; \
             it is recorded in the document as a known gap (unsupported-database-format)"
        );
        return Ok(std::process::ExitCode::from(2));
    }

    // Milestone 055 (T010): expose --offline as WAYBILL_OFFLINE env var
    // so the Go transitive-edge resolver in `scan_fs::package_db::
    // golang::graph_resolver::WorkspaceContext::from_parts` can honor
    // it without requiring the multi-test-fixture refactor of plumbing
    // a `bool` parameter through `scan_path` → `read_all` → `golang::
    // read`. Future cleanup: replace this env-var bridge with a proper
    // signature parameter when threading through the broader scan API.
    if cli.offline {
        // SAFETY: single-threaded prelude before any async runtime
        // workers spawn — env mutation here is race-free.
        std::env::set_var("WAYBILL_OFFLINE", "1");
    }

    // Milestone 112 (T012): expose --no-go-mod-why as the
    // WAYBILL_NO_GO_MOD_WHY env var so the go-mod-why classification
    // pass in `scan_fs::package_db` can honor it without plumbing a
    // bool through `scan_path` → `read_all` → `golang::read` (same
    // env-var-bridge rationale as WAYBILL_OFFLINE above). The read
    // side treats any non-empty value other than `0` as "disabled",
    // so flag OR pre-set env var disables classification.
    if cli.no_go_mod_why {
        // SAFETY: single-threaded prelude before any async runtime
        // workers spawn — env mutation here is race-free.
        std::env::set_var("WAYBILL_NO_GO_MOD_WHY", "1");
    }

    // Global wall-clock watchdog. When `--timeout <SECONDS>` is set
    // to a non-zero value, spawn a detached tokio task that sleeps
    // for the configured duration; if it fires before the main work
    // completes, emit a tracing::error and exit with status 124
    // (matching POSIX `timeout(1)` from coreutils). The watchdog
    // task is detached because we want the process to exit
    // naturally on success — there's no `.await` on the handle.
    //
    // Whichever finishes first wins: if the main work completes
    // before the timeout, the process exits via the normal return
    // path and the still-sleeping watchdog gets cancelled by tokio
    // runtime shutdown.
    if let Some(secs) = cli.timeout {
        if secs > 0 {
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
                tracing::error!(
                    timeout_secs = secs,
                    "waybill exceeded the configured --timeout wall-clock limit; exiting with status 124"
                );
                std::process::exit(124);
            });
        }
    }

    let exclude_scope: Vec<waybill_common::resolution::LifecycleScope> =
        cli.exclude_scope.iter().map(|a| a.as_lifecycle_scope()).collect();

    // Milestone 113 — user-supplied directory exclusion. CLI flag
    // entries plus WAYBILL_EXCLUDE_PATH env-var entries (split on the
    // platform's path-list separator: `:` on Unix, `;` on Windows)
    // combine by union, in flag-then-env order. Reject malformed
    // entries at parse time (FR-007 / SC-005) so the scan never
    // begins on a bad config.
    let mut exclude_path_entries: Vec<String> = cli.exclude_path.clone();
    if let Ok(env_value) = std::env::var("WAYBILL_EXCLUDE_PATH") {
        for piece in std::env::split_paths(&env_value) {
            let s = piece.to_string_lossy().into_owned();
            if !s.is_empty() {
                exclude_path_entries.push(s);
            }
        }
    }
    let exclude_set = scan_fs::package_db::exclude_path::ExclusionSet::from_iter(
        exclude_path_entries.iter().map(|s| s.as_str()),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;

    // Spec 1991 (#2140): every command that runs readers can start a `go`
    // child, and so create the per-scan scratch directory: `repo report` left
    // one in `$TMPDIR` on every Go tree (found by T015). Held for the whole
    // command; `scan_cmd::execute` keeps its own, which is harmless.
    let _scratch_guard = scan_fs::package_db::golang::scratch::ScratchRootGuard::new();

    match cli.command {
        Commands::Trace(cmd) => {
            cli::trace_cmd::execute(cmd).await?;
            Ok(std::process::ExitCode::from(0))
        }
        Commands::Sbom(cmd) => {
            cli::sbom_cmd::execute(
                cmd,
                cli.offline,
                exclude_scope,
                cli.include_declared_deps,
                exclude_set,
                cli.supplement_cdx,
            )
            .await
        }
        Commands::Attestation(cmd) => {
            cli::attestation_cmd::execute(cmd).await?;
            Ok(std::process::ExitCode::from(0))
        }
        Commands::Policy(cmd) => {
            cli::policy::execute(cmd).await?;
            Ok(std::process::ExitCode::from(0))
        }
        Commands::Fingerprints(cmd) => cli::fingerprints_cmd::execute(cmd, cli.offline),
        Commands::Debug(cmd) => cli::debug_cmd::execute(cmd),
        Commands::Repo(cmd) => cli::report_cmd::execute(cmd),
        Commands::Catalogers(cmd) => cli::catalogers_cmd::execute(cmd),
        Commands::Corpus(cmd) => cli::corpus_cmd::execute(cmd, cli.offline),
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::ExcludeScopeArg;
    use clap::ValueEnum;
    use waybill_common::resolution::LifecycleScope;

    /// #1275. The flag's enum and the lattice it mirrors live in
    /// different crates, and for four milestones they disagreed by
    /// one variant with nothing saying so. This is the test that
    /// would have said so.
    ///
    /// It asserts the *intended* difference rather than equality,
    /// because there is a real exception: `Runtime` is not exposed on
    /// purpose. Asserting "the difference is exactly {Runtime}" is
    /// what makes a second exception a decision someone has to come
    /// here and write down.
    #[test]
    fn the_flag_covers_every_scope_but_runtime() {
        let unexposed: Vec<&'static str> = LifecycleScope::ALL
            .iter()
            .filter(|scope| ExcludeScopeArg::from_lifecycle_scope(**scope).is_none())
            .map(LifecycleScope::as_str)
            .collect();
        assert_eq!(
            unexposed,
            vec!["runtime"],
            "--exclude-scope should name every scope but runtime. \
             A scope listed here beyond `runtime` is one waybill can \
             assign and an operator cannot filter, which is #1275."
        );
    }

    /// The two maps are written by hand in opposite directions, so
    /// they can disagree. `value_variants()` is clap's own list, which
    /// means neither side of this round-trip is a list this file
    /// maintains.
    #[test]
    fn the_flag_round_trips_through_the_lattice() {
        for arg in ExcludeScopeArg::value_variants() {
            let scope = arg.as_lifecycle_scope();
            assert_eq!(
                ExcludeScopeArg::from_lifecycle_scope(scope),
                Some(*arg),
                "{arg:?} maps to {} but {} maps back elsewhere",
                scope.as_str(),
                scope.as_str(),
            );
            assert_ne!(
                scope,
                LifecycleScope::Runtime,
                "{arg:?} maps to Runtime; excluding it would empty the document",
            );
        }
    }

    /// The flag has to keep accepting `optional` as a word, not just
    /// as a variant: the value is what an operator types and what
    /// #1275's repro showed being rejected.
    #[test]
    fn optional_is_an_accepted_flag_value() {
        assert_eq!(
            ExcludeScopeArg::from_str("optional", false).unwrap(),
            ExcludeScopeArg::Optional,
        );
        assert_eq!(
            ExcludeScopeArg::Optional.as_lifecycle_scope(),
            LifecycleScope::Optional,
        );
    }
}
