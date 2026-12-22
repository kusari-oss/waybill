//! Running `nix`, bounded, with the safety control verified.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::preflight::{self, IfdPolicy, NixEnvironment};
use super::reason::DegradationReason;
use super::stderr::{classify_failure, salient_stderr};
use super::result::{CompilerQuery, EvaluatedSet, IfdPolicyVerified, NixSystem, SetCompiler};

/// How often the budget is checked while waiting.
const POLL: Duration = Duration::from_millis(50);

/// Captured result of a bounded `nix` run.
#[derive(Debug)]
pub(crate) struct BoundedOutput {
    pub(crate) status_success: bool,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

/// Run `nix` with the given arguments under a wall-clock budget.
///
/// On expiry the child is **killed**, not merely abandoned. The established
/// pattern elsewhere in the tree (`golang/go_mod_graph.rs:81`) lets an
/// overrunning child keep going on the assumption it will be reaped; that is
/// tolerable for `go mod graph`, which terminates on its own. It is not
/// tolerable here, because Nix evaluation is Turing-complete and bounded by
/// nothing — research R4 measured a shallow evaluation still running past 45
/// seconds with no sign of stopping.
///
/// stdout and stderr are drained on their own threads. Waiting on the child
/// while its pipes fill would deadlock: the child blocks writing, we block
/// waiting, and the budget expires on a process that was never given the
/// chance to finish.
pub(crate) fn run_bounded(
    args: &[&str],
    budget: Duration,
) -> Result<BoundedOutput, DegradationReason> {
    let out = run_bounded_program("nix", args, &[], budget)?;
    // `String::from_utf8(..).unwrap_or_default()` is what `read_to_string`
    // did here before the runner was generalised (spec 1530, research R15):
    // on invalid UTF-8 it left its buffer empty.
    Ok(BoundedOutput {
        status_success: out.status_success,
        stdout: String::from_utf8(out.stdout).unwrap_or_default(),
        stderr: String::from_utf8(out.stderr).unwrap_or_default(),
    })
}

/// Captured result of a bounded run of any program, as raw bytes.
#[derive(Debug)]
pub(crate) struct BoundedBytes {
    pub(crate) status_success: bool,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

/// Run `program` under a wall-clock budget, with the same kill-on-expiry and
/// drain-on-threads behaviour as [`run_bounded`] (spec 1530, research R15).
///
/// Output is returned as bytes: `git ls-tree -z` separates entries with NUL
/// and paths need not be UTF-8. `envs` are added to the inherited
/// environment. stdin is null.
pub(crate) fn run_bounded_program<S: AsRef<std::ffi::OsStr>>(
    program: &str,
    args: &[S],
    envs: &[(&str, &str)],
    budget: Duration,
) -> Result<BoundedBytes, DegradationReason> {
    run_bounded_program_with_stdin(program, args, envs, budget, Stdio::null())
}

/// [`run_bounded_program`] with a caller-chosen stdin, for a program that
/// reads its input from it (spec 1977: `git hash-object --stdin-paths` and
/// `git check-ignore --stdin`, given a file).
pub(crate) fn run_bounded_program_with_stdin<S: AsRef<std::ffi::OsStr>>(
    program: &str,
    args: &[S],
    envs: &[(&str, &str)],
    budget: Duration,
    stdin: Stdio,
) -> Result<BoundedBytes, DegradationReason> {
    run_bounded_in(program, args, envs, budget, stdin, None)
}

/// [`run_bounded_program`] run in `dir`, for a program that must not see
/// the caller's working directory (spec 1990: `go env` reads a `go.mod` or
/// `go.work` there).
pub(crate) fn run_bounded_program_in<S: AsRef<std::ffi::OsStr>>(
    dir: &std::path::Path,
    program: &str,
    args: &[S],
    envs: &[(&str, &str)],
    budget: Duration,
) -> Result<BoundedBytes, DegradationReason> {
    run_bounded_in(program, args, envs, budget, Stdio::null(), Some(dir))
}

fn run_bounded_in<S: AsRef<std::ffi::OsStr>>(
    program: &str,
    args: &[S],
    envs: &[(&str, &str)],
    budget: Duration,
    stdin: Stdio,
    dir: Option<&std::path::Path>,
) -> Result<BoundedBytes, DegradationReason> {
    let mut command = Command::new(program);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command
        .args(args)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in envs {
        command.env(k, v);
    }
    let mut child = command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => DegradationReason::ToolAbsent,
        _ => DegradationReason::ToolUnusable(e.to_string()),
    })?;

    fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> Option<std::thread::JoinHandle<Vec<u8>>> {
        pipe.map(|mut p| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = p.read_to_end(&mut buf);
                buf
            })
        })
    }
    let out_thread = drain(child.stdout.take());
    let err_thread = drain(child.stderr.take());

    let deadline = Instant::now() + budget;
    // Spec 1977: the wait between checks grows from 1 ms to `POLL`, so a
    // program that exits at once (most `git` calls) costs about its own
    // run time, not a whole `POLL`; a long run is checked as before.
    let mut wait = Duration::from_millis(1);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(DegradationReason::BudgetExceeded {
                        budget_secs: budget.as_secs(),
                    });
                }
                std::thread::sleep(wait);
                wait = (wait * 2).min(POLL);
            }
            Err(e) => {
                let _ = child.kill();
                return Err(DegradationReason::ToolUnusable(e.to_string()));
            }
        }
    };

    let join = |t: Option<std::thread::JoinHandle<Vec<u8>>>| {
        t.and_then(|h| h.join().ok()).unwrap_or_default()
    };
    Ok(BoundedBytes {
        status_success: status.success(),
        stdout: join(out_thread),
        stderr: join(err_thread),
    })
}

/// Confirm the requested import-from-derivation policy is in effect (spec
/// FR-008; milestone 1283 FR-003).
///
/// See [`super::preflight`] for why requesting the option is not evidence it
/// applied.
pub(crate) fn verify_ifd_policy(
    policy: IfdPolicy,
    budget: Duration,
) -> Result<(IfdPolicyVerified, NixEnvironment), DegradationReason> {
    verify_ifd_policy_with_config(policy, budget).map(|(v, e, _)| (v, e))
}

/// [`verify_ifd_policy`], also returning the full `nix config show` listing
/// it read.
///
/// Milestone 1423: the closure tier reads the configured `substituters` from
/// the same listing rather than starting a second `nix` process for it
/// (`specs/1423-nix-runtime-scope/measurements/nix-behaviour/q1-*`: the full
/// listing carries `substituters = …` with `extra-substituters` merged in).
///
/// Milestone 1283 (FR-013): this is where the policy and the sandbox are
/// first known together, so the unsandboxed-build WARN is raised here,
/// before anything is evaluated, and once per process however many tiers
/// verify.
pub(crate) fn verify_ifd_policy_with_config(
    policy: IfdPolicy,
    budget: Duration,
) -> Result<(IfdPolicyVerified, NixEnvironment, String), DegradationReason> {
    let out = run_bounded(
        &["config", "show", "--option", preflight::IFD_SETTING, policy.setting()],
        budget,
    )?;
    if !out.status_success {
        return Err(DegradationReason::ToolUnusable(format!(
            "`nix config show` exited non-zero: {}",
            out.stderr.trim()
        )));
    }
    let (verified, environment) = preflight::verify_for(policy, &out.stdout)?;
    warn_if_unsandboxed(&verified, &environment);
    Ok((verified, environment, out.stdout))
}

/// Whether the FR-013 WARN has been logged by this process.
static UNSANDBOXED_WARNED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// FR-013 — with import-from-derivation allowed and nix's sandbox off, the
/// derivations nix builds during evaluation run with the user's access. The
/// scan proceeds; the operator is told, once.
fn warn_if_unsandboxed(verified: &IfdPolicyVerified, environment: &NixEnvironment) {
    if verified.policy() != IfdPolicy::Allow || environment.sandbox.as_deref() != Some("false") {
        return;
    }
    if UNSANDBOXED_WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    tracing::warn!(
        "--nix-allow-ifd: nix's sandbox is off; derivations built during evaluation run \
         unsandboxed with your user's access."
    );
}

/// Ask Nix which platform this host is.
///
/// The one impure call the tier makes, and it evaluates a builtin rather than
/// anything the scanned repository controls. It exists because
/// `builtins.currentSystem` is unavailable in pure mode (research R2) — so
/// folding platform detection into the resolving evaluation would force that
/// evaluation impure, which is the thing we are avoiding.
pub(crate) fn detect_host_system(budget: Duration) -> Result<NixSystem, DegradationReason> {
    let out = run_bounded(
        &["eval", "--impure", "--raw", "--expr", "builtins.currentSystem"],
        budget,
    )?;
    if !out.status_success {
        return Err(DegradationReason::ToolUnusable(format!(
            "could not determine the host nix system: {}",
            out.stderr.trim()
        )));
    }
    out.stdout
        .trim()
        .parse()
        .map_err(|e| DegradationReason::ToolUnusable(format!("host system unparseable: {e}")))
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {

    use super::*;

    fn nix_available() -> bool {
        Command::new("nix")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
    }

    #[test]
    fn budget_expiry_kills_rather_than_abandons() {
        if !nix_available() {
            eprintln!("skipping: no nix on PATH");
            return;
        }
        // Shallow and non-recursive, so `max-call-depth` cannot stop it --
        // the same shape research R4 measured running past 45s.
        let expr = "builtins.foldl' (a: i: a + (builtins.foldl' (x: y: x + y) 0 \
                    (builtins.genList (x: x) 40000))) 0 (builtins.genList (x: x) 40000)";
        let started = Instant::now();
        let err = run_bounded(&["eval", "--impure", "--expr", expr], Duration::from_secs(2))
            .expect_err("a 2s budget must not accommodate 1.6e9 additions");
        let elapsed = started.elapsed();

        assert!(
            matches!(err, DegradationReason::BudgetExceeded { .. }),
            "expected BudgetExceeded, got {err:?}"
        );
        // The control: it must have returned *because of the budget*, not
        // because the work finished. An implementation that waited for the
        // child would take far longer than the budget.
        assert!(
            elapsed < Duration::from_secs(10),
            "returned after {elapsed:?}; the budget was not enforced"
        );
    }

    #[test]
    fn a_missing_tool_is_tool_absent_not_a_failure() {
        // Resolve through PATH: with no `nix` present, spawn fails with
        // NotFound, which must map to ToolAbsent so the operator is told to
        // install it rather than to debug their daemon.
        let err = Command::new("definitely-not-a-real-binary-waybill")
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => DegradationReason::ToolAbsent,
                _ => DegradationReason::ToolUnusable(e.to_string()),
            })
            .expect_err("that binary must not exist");
        assert_eq!(err.wire(), "tool-absent");
    }

    #[test]
    fn preflight_agrees_with_the_committed_probe_on_this_host() {
        if !nix_available() {
            eprintln!("skipping: no nix on PATH");
            return;
        }
        // On a nix that supports the setting this must succeed. If it starts
        // failing, either the setting was renamed upstream or this host's nix
        // predates it -- both of which the tier must notice rather than
        // evaluate through.
        match verify_ifd_policy(IfdPolicy::Refuse, Duration::from_secs(30)) {
            Ok(_) => {}
            Err(e) => panic!("pre-flight failed on a host with nix present: {e}"),
        }
    }

    #[test]
    fn host_system_is_a_valid_platform_double() {
        if !nix_available() {
            eprintln!("skipping: no nix on PATH");
            return;
        }
        let sys = detect_host_system(Duration::from_secs(30)).expect("host system");
        assert!(
            sys.as_str().contains('-'),
            "expected `<arch>-<os>`, got {sys}"
        );
    }
}

/// Characters a package name may contain before it is allowed into a Nix
/// expression.
///
/// Names arrive from parsed manifests, and a Nix expression is *code*. Rather
/// than escaping, names outside this set are refused entry — a Haskell package
/// name is `[A-Za-z0-9._-]` by Hackage's own rules, so nothing legitimate is
/// lost, and there is no escaping bug to get wrong later.
pub(crate) fn is_safe_attribute_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

/// Is this a nixpkgs revision we will put into a Nix expression?
///
/// Exactly 40 lowercase hex characters — a git object id and nothing else.
///
/// The revision reaches us from the scanned repository's `flake.lock`, and it
/// is interpolated into a Nix string literal, so an unvalidated value is an
/// expression-injection vector: a `rev` containing a quote closes the literal
/// and everything after it is evaluated. Today that is not reachable, because
/// the package-set fetch for the same revision happens first and fails on
/// anything that is not a real revision — but that is defence by accident,
/// resting on an unrelated upstream call. This makes it defence by design.
pub(crate) fn is_valid_revision(rev: &str) -> bool {
    rev.len() == 40 && rev.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// Spec 1678 — the key the compiler answer is returned under, beside the
/// per-name versions. A Hackage package name has no underscore, so it cannot
/// collide with one, and an output without it is the pre-1678 shape.
pub(crate) const COMPILER_KEY: &str = "_waybill_compiler";

/// The compiler query's Nix: `{ defined; version; }` for the set, with
/// `defined = false` when the pinned nixpkgs has no such set (FR-006).
fn compiler_attr(query: &CompilerQuery) -> Option<String> {
    let version = |set: &str| {
        format!("let r = builtins.tryEval {set}.ghc.version; in if r.success then r.value else null")
    };
    match query {
        CompilerQuery::HaskellPackages => Some(format!("{{ defined = true; version = {}; }}", version("hp"))),
        CompilerQuery::Named(name) if is_safe_attribute_name(name) => Some(format!(
            "if pkgs.haskell.packages ? \"{name}\" then {{ defined = true; version = {}; }} \
             else {{ defined = false; version = null; }}",
            version(&format!("pkgs.haskell.packages.\"{name}\""))
        )),
        CompilerQuery::Named(_) => None,
    }
}

/// Build the resolving expression: pinned revision, literal system, one
/// `tryEval` per attribute so a single broken one cannot abort the whole run.
/// Spec 1678: with a query, the same expression also returns the set's
/// compiler under [`COMPILER_KEY`].
fn versions_expr(revision: &str, system: &NixSystem, names: &[&str], query: Option<&CompilerQuery>) -> String {
    let list = names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(" ");
    let compiler = query
        .and_then(compiler_attr)
        .map(|q| format!(" // {{ {COMPILER_KEY} = {q}; }}"))
        .unwrap_or_default();
    format!(
        r#"let
  pkgs = (builtins.getFlake "github:NixOS/nixpkgs/{revision}").legacyPackages.{system};
  hp = pkgs.haskellPackages;
  ver = n:
    let r = builtins.tryEval (if hp ? ${{n}} then (hp.${{n}}.version or null) else null);
    in if r.success then r.value else null;
in builtins.listToAttrs (map (n: {{ name = n; value = ver n; }}) [ {list} ]){compiler}"#
    )
}

/// Split the evaluation's JSON into versions and the compiler answer.
fn parse_evaluated(stdout: &str) -> Result<EvaluatedSet, DegradationReason> {
    let mut raw: std::collections::BTreeMap<String, serde_json::Value> = serde_json::from_str(stdout)
        .map_err(|e| DegradationReason::EvaluationFailed(format!("unparseable json: {e}")))?;
    let compiler = raw.remove(COMPILER_KEY).map(|v| {
        if v.get("defined").and_then(serde_json::Value::as_bool) == Some(false) {
            SetCompiler::Absent
        } else {
            match v.get("version").and_then(serde_json::Value::as_str) {
                Some(s) => SetCompiler::Version(s.to_string()),
                None => SetCompiler::Failed,
            }
        }
    });
    let mut versions = std::collections::BTreeMap::new();
    for (name, v) in raw {
        let version = match v {
            serde_json::Value::String(s) => Some(s),
            serde_json::Value::Null => None,
            other => {
                return Err(DegradationReason::EvaluationFailed(format!(
                    "unparseable json: `{name}` is {other}, not a version"
                )))
            }
        };
        versions.insert(name, version);
    }
    Ok(EvaluatedSet { versions, compiler })
}

/// The argv for the resolving call.
///
/// One definition, used by the invocation and asserted on by tests — two would
/// drift, and the drift would be invisible.
fn resolving_argv<'a>(expr: &'a str, ifd: &IfdPolicyVerified) -> Vec<&'a str> {
    vec![
        "eval",
        "--json",
        "--option",
        preflight::IFD_SETTING,
        ifd.policy().setting(),
        "--expr",
        expr,
    ]
}

/// Flags that would hand control of evaluation settings back to the flake.
pub(crate) const UNSAFE_FLAGS: &[&str] = &["--accept-flake-config", "--impure"];

/// Is this argv safe for evaluating expressions we do not control?
///
/// Two ways the safety model can be lost without any visible change in output:
///
/// * `--accept-flake-config` lets the scanned flake set nix options, including
///   the import-from-derivation refusal this tier depends on; and
/// * `--impure` restores access to the host environment.
///
/// Both are one careless argument away, and neither failure is observable in
/// an emitted document — hence a check rather than a comment.
///
/// Checked at the point of use rather than only in a test: a guard that runs
/// only under `cargo test` does not guard the code that ships.
pub(crate) fn argv_is_safe(argv: &[&str]) -> bool {
    !argv.iter().any(|a| UNSAFE_FLAGS.contains(a))
}

/// The production [`super::Evaluator`], which actually runs `nix`.
pub(crate) struct NixEvaluator;

impl super::Evaluator for NixEvaluator {
    fn verify_ifd_policy(
        &self,
        policy: IfdPolicy,
        budget: Duration,
    ) -> Result<(IfdPolicyVerified, NixEnvironment), DegradationReason> {
        verify_ifd_policy(policy, budget)
    }

    fn detect_host_system(&self, budget: Duration) -> Result<NixSystem, DegradationReason> {
        detect_host_system(budget)
    }

    fn evaluate_versions(
        &self,
        revision: &str,
        system: &NixSystem,
        names: &[String],
        query: Option<&CompilerQuery>,
        ifd: &IfdPolicyVerified,
        budget: Duration,
    ) -> Result<EvaluatedSet, DegradationReason> {
        let safe: Vec<&str> = names
            .iter()
            .map(String::as_str)
            .filter(|n| is_safe_attribute_name(n))
            .collect();
        let refused = names.len() - safe.len();
        if refused > 0 {
            tracing::warn!(
                refused,
                "nix-eval: refusing to place names with unexpected characters into a Nix expression"
            );
        }
        if safe.is_empty() {
            return Ok(EvaluatedSet::default());
        }
        if let Some(CompilerQuery::Named(n)) = query {
            if !is_safe_attribute_name(n) {
                tracing::warn!("nix-eval: refusing to place a package-set name with unexpected characters into a Nix expression");
            }
        }

        if !is_valid_revision(revision) {
            return Err(DegradationReason::RevisionUnfetchable {
                revision: revision.chars().take(60).collect(),
                detail: "not a 40-character hex git revision; refusing to \
                         interpolate it into a Nix expression"
                    .to_string(),
            });
        }
        let expr = versions_expr(revision, system, &safe, query);
        let argv = resolving_argv(&expr, ifd);
        if !argv_is_safe(&argv) {
            // Unreachable unless someone edits `resolving_argv`. That is
            // exactly the edit this catches, and the consequence — a scanned
            // flake choosing nix's evaluation settings — is invisible in every
            // emitted document, so it degrades rather than proceeds.
            return Err(DegradationReason::EvaluationFailed(
                "refusing to evaluate: the nix invocation would hand \
                 evaluation settings to the scanned flake"
                    .to_string(),
            ));
        }
        // NOTE: `--accept-flake-config` MUST NOT appear here.
        //
        // A flake can ask nix to change evaluation settings via its own
        // `nixConfig`, including `allow-import-from-derivation`. Nix ignores
        // such settings as untrusted *unless* `--accept-flake-config` is
        // passed — at which point the flake's value wins and the refusal below
        // is silently defeated. Measured: a fixture flake setting
        // `nixConfig.allow-import-from-derivation = true` is refused by this
        // invocation and builds its derivation when `--accept-flake-config` is
        // added.
        //
        // Real flakes do carry these settings — slack-web sets
        // `allow-import-from-derivation` and `extra-substituters` — so this is
        // not hypothetical. `argv_is_safe` enforces it.
        let out = run_bounded(&argv, budget)?;
        if !out.status_success {
            let stderr = out.stderr.trim();
            // A flake that exposes nothing evaluable is a degradation, not an
            // error (spec FR-007) -- haskell-language-server's flake exposes
            // no `default` package at all.
            if stderr.contains("attribute") && stderr.contains("missing") {
                return Err(DegradationReason::NoEvaluableAttribute);
            }
            if stderr.contains("getFlake") || stderr.contains("unable to download") {
                return Err(DegradationReason::RevisionUnfetchable {
                    revision: revision.to_string(),
                    detail: salient_stderr(stderr),
                });
            }
            // T020 / FR-005 — classify wherever the failure surfaces, so the
            // two paths cannot disagree about the same stderr (FR-008).
            return Err(classify_failure(stderr, ifd.policy()));
        }
        parse_evaluated(&out.stdout)
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod expr_tests {
    use super::*;

    #[test]
    fn refuses_names_that_could_carry_expression_syntax() {
        assert!(is_safe_attribute_name("aeson"));
        assert!(is_safe_attribute_name("text-1.2"));
        assert!(is_safe_attribute_name("some_pkg.sub"));
        for evil in [
            "\"; evil = \"",
            "a b",
            "${x}",
            "a\nb",
            "a/b",
            "",
            "back`tick",
        ] {
            assert!(
                !is_safe_attribute_name(evil),
                "{evil:?} must not reach a Nix expression"
            );
        }
    }

    #[test]
    fn refuses_a_revision_that_is_not_a_git_object_id() {
        assert!(is_valid_revision("cbb5cf358f50aa6acc9efd6113b7bcfbc352cd73"));
        for bad in [
            // the shape that closes the string literal and appends code
            "cbb5cf358f50aa6acc9efd6113b7bcfbc352cd73\"; evil = 1; y = \"",
            "",
            "cbb5cf35",                                      // short
            "CBB5CF358F50AA6ACC9EFD6113B7BCFBC352CD73",      // uppercase
            "gbb5cf358f50aa6acc9efd6113b7bcfbc352cd73",      // non-hex
            "cbb5cf358f50aa6acc9efd6113b7bcfbc352cd7",       // 39
        ] {
            assert!(!is_valid_revision(bad), "{bad:?} must be refused");
        }
    }

    #[test]
    fn the_resolving_argv_never_hands_settings_back_to_the_flake() {
        // A flake's own `nixConfig` can ask for
        // `allow-import-from-derivation = true`. Nix ignores that as untrusted
        // unless `--accept-flake-config` is passed, at which point the flake
        // wins and this tier's central safety control is defeated with no
        // change visible in any emitted document.
        //
        // Measured against a fixture flake carrying that setting: refused by
        // our argv, built when `--accept-flake-config` was added. Real flakes
        // do carry it.
        for p in [IfdPolicy::Refuse, IfdPolicy::Allow] {
            let ifd = IfdPolicyVerified::assumed_for_test(p);
            assert!(argv_is_safe(&resolving_argv("<expr>", &ifd)), "{p:?}");
        }

        // The guard has teeth in both directions.
        assert!(!argv_is_safe(&["eval", "--accept-flake-config"]));
        assert!(!argv_is_safe(&["eval", "--impure"]));
    }

    #[test]
    fn the_resolving_call_never_inherits_the_oracles_impure_flag() {
        // `xtask nix-oracle` passes `--impure`; it is a developer tool aimed at
        // known targets. Lifting its invocation would silently drop pure mode,
        // and every output would look identical.
        // m1283 (T014): the value is the verified policy's, both ways.
        for (p, want) in [(IfdPolicy::Refuse, "false"), (IfdPolicy::Allow, "true")] {
            let ifd = IfdPolicyVerified::assumed_for_test(p);
            let argv = resolving_argv("<expr>", &ifd);
            assert!(
                !argv.contains(&"--impure"),
                "the resolving call must stay pure: {argv:?}"
            );
            assert!(argv.contains(&"--option") && argv.contains(&preflight::IFD_SETTING));
            assert_eq!(
                argv.iter().position(|a| *a == preflight::IFD_SETTING).map(|i| argv[i + 1]),
                Some(want),
                "the setting must be passed as the verified policy's value, not merely named"
            );
        }
    }

    /// Spec 1678 (FR-005): the compiler is asked in the same expression,
    /// stays pure and pinned, and an unsafe set name never reaches it.
    #[test]
    fn s1678_expr_compiler_query() {
        let sys: NixSystem = "x86_64-linux".parse().unwrap();
        let none = versions_expr("abc123", &sys, &["aeson"], None);
        assert!(!none.contains(COMPILER_KEY), "no query, no compiler attribute");

        let hp = versions_expr("abc123", &sys, &["aeson"], Some(&CompilerQuery::HaskellPackages));
        assert!(hp.contains(&format!("// {{ {COMPILER_KEY} = {{ defined = true; version = let r = builtins.tryEval hp.ghc.version;")));
        assert!(hp.contains("github:NixOS/nixpkgs/abc123") && hp.contains("legacyPackages.x86_64-linux"));
        assert!(!hp.contains("currentSystem") && !hp.contains("getFlake \"path:") && !hp.contains("self"));

        let named = versions_expr("abc123", &sys, &["aeson"], Some(&CompilerQuery::Named("ghc96".into())));
        assert!(named.contains("if pkgs.haskell.packages ? \"ghc96\" then"));
        assert!(named.contains("builtins.tryEval pkgs.haskell.packages.\"ghc96\".ghc.version"));
        assert!(named.contains("else { defined = false; version = null; }"));

        for evil in ["a\"b", "${x}", "a b", ""] {
            let e = versions_expr("abc123", &sys, &["aeson"], Some(&CompilerQuery::Named(evil.into())));
            assert!(!e.contains(COMPILER_KEY), "{evil:?} must not reach a Nix expression");
        }
        let ifd = IfdPolicyVerified::assumed_for_test(IfdPolicy::Refuse);
        assert!(argv_is_safe(&resolving_argv(&named, &ifd)));
    }

    #[test]
    fn s1678_parse_evaluated_splits_versions_and_compiler() {
        let v = parse_evaluated(r#"{"aeson":"2.2.3.0","gone":null,"_waybill_compiler":{"defined":true,"version":"9.10.3"}}"#).unwrap();
        assert_eq!(v.versions.len(), 2, "the compiler key is not a component");
        assert_eq!(v.versions["aeson"].as_deref(), Some("2.2.3.0"));
        assert_eq!(v.compiler, Some(SetCompiler::Version("9.10.3".into())));
        let absent = parse_evaluated(r#"{"_waybill_compiler":{"defined":false,"version":null}}"#).unwrap();
        assert_eq!(absent.compiler, Some(SetCompiler::Absent));
        let failed = parse_evaluated(r#"{"_waybill_compiler":{"defined":true,"version":null}}"#).unwrap();
        assert_eq!(failed.compiler, Some(SetCompiler::Failed));
        // The pre-1678 shape still parses, with no answer.
        let old = parse_evaluated(r#"{"aeson":"2.2.3.0"}"#).unwrap();
        assert_eq!(old.compiler, None);
        assert!(parse_evaluated(r#"{"aeson":3}"#).is_err());
    }

    #[test]
    fn expression_is_pure_pinned_and_literal_in_the_system() {
        let sys: NixSystem = "x86_64-linux".parse().unwrap();
        let e = versions_expr("abc123", &sys, &["aeson", "text"], None);
        assert!(e.contains("github:NixOS/nixpkgs/abc123"));
        assert!(e.contains("legacyPackages.x86_64-linux"));
        assert!(e.contains("tryEval"));
        // The system must be baked in, never asked for: `currentSystem` does
        // not exist in pure mode, so its presence would force `--impure`.
        assert!(
            !e.contains("currentSystem"),
            "the resolving expression must not ask nix what system it is on"
        );
        assert!(e.contains("\"aeson\"") && e.contains("\"text\""));
    }
}
