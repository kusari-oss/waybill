//! Spec 1976 (#2021): an operator's per-crate build configuration
//! (`--cargo-build-args`), applied with cargo's own resolution.
//!
//! A crate built for one target with chosen features links a subset of what
//! its lockfile pins. Nothing in the tree records which target and features
//! a build uses (caliptra-sw's builder passes them on the command line), so
//! the operator says, per crate, with cargo's own arguments.
//!
//! **How it is applied** (research R1, R2). `cargo metadata` resolves every
//! workspace member together, with unified features: for caliptra-rom it
//! reaches 51 crates where `cargo tree -p caliptra-rom` reaches 39. So the
//! configuration runs `cargo tree -p <crate>` four times, with edge sets
//! `normal,no-proc-macro`, `normal`, `normal,build` and `normal,build,dev`:
//! - with `--locked --offline`, so cargo neither writes the lockfile nor
//!   reaches the network;
//! - with `RUSTUP_AUTO_INSTALL=0`, so rustup does not download a toolchain
//!   or component the tree pins (measured: without it, a pinned toolchain
//!   or component that is not installed makes rustup reach the network
//!   even when cargo is offline).
//!
//! The four sets, by difference, are the image (runtime), proc-macros and
//! what only they use (build), build-only crates (build) and dev-only
//! crates (development). A configuration that cannot run is recorded as not
//! applied, with the reason, and changes nothing else (FR-010).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use crate::resolve::cargo_scope::ConfiguredRoot;
use crate::scan_fs::package_db::PackageDbEntry;

/// One `--cargo-build-args` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CargoBuildConfig {
    pub(crate) package: String,
    pub(crate) target: Option<String>,
    pub(crate) features: BTreeSet<String>,
    pub(crate) no_default_features: bool,
    pub(crate) all_features: bool,
    /// The value as given, for the record.
    pub(crate) args: String,
}

fn valid_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.+/:-".contains(c))
}

/// Parses one `--cargo-build-args` value (contract `cargo-build-args.md`).
pub(crate) fn parse_cargo_build_args(value: &str) -> Result<CargoBuildConfig, String> {
    let mut words = value.split_whitespace().peekable();
    let mut package: Option<String> = None;
    let mut target: Option<String> = None;
    let mut features: BTreeSet<String> = BTreeSet::new();
    let mut no_default_features = false;
    let mut all_features = false;
    let take_value = |flag: &str, inline: Option<&str>, words: &mut std::iter::Peekable<std::str::SplitWhitespace<'_>>| {
        inline.map(str::to_string).or_else(|| words.next().map(str::to_string)).ok_or_else(|| format!("`{flag}` needs a value"))
    };
    while let Some(word) = words.next() {
        let (flag, inline) = match word.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v)),
            _ => (word, None),
        };
        match flag {
            "-p" | "--package" => {
                let v = take_value(flag, inline, &mut words)?;
                if package.is_some() {
                    return Err("give one package (`-p`) per `--cargo-build-args`".to_string());
                }
                if !valid_word(&v) {
                    return Err(format!("`{v}` is not a package name"));
                }
                package = Some(v);
            }
            "--target" => {
                let v = take_value(flag, inline, &mut words)?;
                if target.is_some() {
                    return Err("give one `--target`: a crate built for two targets is two artifacts, two scans".to_string());
                }
                if v == "all" {
                    return Err("`--target all` is not a build target".to_string());
                }
                if !valid_word(&v) {
                    return Err(format!("`{v}` is not a target triple"));
                }
                target = Some(v);
            }
            "-F" | "--features" => {
                let v = take_value(flag, inline, &mut words)?;
                for f in v.split(',') {
                    if !valid_word(f) {
                        return Err(format!("`{f}` is not a feature name"));
                    }
                    features.insert(f.to_string());
                }
            }
            "--no-default-features" if inline.is_none() => {
                if no_default_features {
                    return Err("`--no-default-features` is given twice".to_string());
                }
                no_default_features = true;
            }
            "--all-features" if inline.is_none() => {
                if all_features {
                    return Err("`--all-features` is given twice".to_string());
                }
                all_features = true;
            }
            other => {
                return Err(format!(
                    "`{other}` is not accepted; give `-p <crate>` with `--target`, `--features`, `--no-default-features` or `--all-features`"
                ))
            }
        }
    }
    let package = package.ok_or_else(|| "name the crate with `-p <crate>`".to_string())?;
    Ok(CargoBuildConfig { package, target, features, no_default_features, all_features, args: value.split_whitespace().collect::<Vec<_>>().join(" ") })
}

/// The scan's cargo options: the configurations given, in command-line order,
/// and whether the host's cargo home may be read (spec 1988,
/// `--cargo-host-cache`).
#[derive(Debug, Default)]
pub(crate) struct CargoOptions {
    pub(crate) configurations: Vec<CargoBuildConfig>,
    pub(crate) host_cache: bool,
}

/// No configuration, and no host read (archive members, tests, other commands).
pub(crate) static CARGO_OPTIONS_OFF: CargoOptions = CargoOptions { configurations: Vec::new(), host_cache: false };

/// Why a configuration was not applied (data model).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum NotAppliedReason {
    CargoNotFound,
    ToolchainNotInstalled,
    CacheIncomplete,
    PackageNotFound,
    TimedOut,
    CargoFailed,
}

impl NotAppliedReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            NotAppliedReason::CargoNotFound => "cargo-not-found",
            NotAppliedReason::ToolchainNotInstalled => "toolchain-not-installed",
            NotAppliedReason::CacheIncomplete => "cache-incomplete",
            NotAppliedReason::PackageNotFound => "package-not-found",
            NotAppliedReason::TimedOut => "timed-out",
            NotAppliedReason::CargoFailed => "cargo-failed",
        }
    }

    /// The reason a failed `cargo tree` gives, from its standard error.
    fn of_stderr(stderr: &str) -> NotAppliedReason {
        if stderr.contains("is not installed") {
            NotAppliedReason::ToolchainNotInstalled
        } else if stderr.contains("--offline was specified") || stderr.contains("failed to download") {
            NotAppliedReason::CacheIncomplete
        } else if stderr.contains("did not match any packages") || stderr.contains("package ID specification") {
            NotAppliedReason::PackageNotFound
        } else {
            NotAppliedReason::CargoFailed
        }
    }
}

/// Where a crate on a `cargo tree` line comes from (research R3).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum LineSource {
    Registry,
    Path,
    Git(String),
}

/// One crate on a `cargo tree --prefix none --format '{p}'` line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TreeLine {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) source: LineSource,
}

/// Parses `name vX.Y.Z[ (proc-macro)][ (<source>)][ (*)]`. Returns the crate
/// and whether cargo labelled it a proc-macro.
pub(crate) fn parse_tree_line(line: &str) -> Option<(TreeLine, bool)> {
    let mut rest = line.trim().strip_suffix(" (*)").unwrap_or(line.trim());
    let (name, after) = rest.split_once(' ')?;
    let (version, after) = match after.split_once(' ') {
        Some((v, a)) => (v, a),
        None => (after, ""),
    };
    let version = version.strip_prefix('v')?;
    rest = after;
    let proc_macro = rest.starts_with("(proc-macro)");
    if proc_macro {
        rest = rest["(proc-macro)".len()..].trim_start();
    }
    let source = match rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        None => LineSource::Registry,
        Some(s) if s.starts_with("https://") || s.starts_with("http://") || s.starts_with("ssh://") || s.starts_with("git") => {
            LineSource::Git(s.split(['?', '#']).next().unwrap_or(s).to_string())
        }
        Some(s) if s.starts_with("registry ") => LineSource::Registry,
        Some(_) => LineSource::Path,
    };
    Some((TreeLine { name: name.to_string(), version: version.to_string(), source }, proc_macro))
}

/// Cargo's four sets for one crate, and the crates cargo labelled proc-macros.
#[derive(Debug, Default, Clone)]
pub(crate) struct CargoReach {
    pub(crate) image: BTreeSet<TreeLine>,
    pub(crate) normal: BTreeSet<TreeLine>,
    pub(crate) build: BTreeSet<TreeLine>,
    pub(crate) dev: BTreeSet<TreeLine>,
    pub(crate) proc_macros: BTreeSet<TreeLine>,
}

/// Environment variables that would change how cargo resolves a build the
/// operator did not describe: ambient compile flags and a default target.
const AMBIENT_BUILD_VARS: &[&str] = &["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_BUILD_TARGET"];

const EDGE_SETS: [&str; 4] = ["normal,no-proc-macro", "normal", "normal,build", "normal,build,dev"];

fn tree_args(config: &CargoBuildConfig, edges: &str) -> Vec<String> {
    let mut args: Vec<String> = ["tree", "--locked", "--offline", "-p", config.package.as_str(), "-e", edges, "--prefix", "none", "--format", "{p}"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if let Some(t) = &config.target {
        args.extend(["--target".to_string(), t.clone()]);
    }
    if !config.features.is_empty() {
        args.extend(["--features".to_string(), config.features.iter().cloned().collect::<Vec<_>>().join(",")]);
    }
    if config.no_default_features {
        args.push("--no-default-features".to_string());
    }
    if config.all_features {
        args.push("--all-features".to_string());
    }
    args
}

/// Runs the four `cargo tree` commands in `workspace_dir`.
pub(crate) fn run(workspace_dir: &Path, config: &CargoBuildConfig, timeout: Duration) -> Result<CargoReach, NotAppliedReason> {
    let mut reach = CargoReach::default();
    for edges in EDGE_SETS {
        let args = tree_args(config, edges);
        let dir = workspace_dir.to_path_buf();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut cmd = std::process::Command::new("cargo");
            cmd.args(&args).current_dir(&dir).env("RUSTUP_AUTO_INSTALL", "0");
            // The configuration is what the operator states plus the
            // project's own `.cargo/config.toml`. Compile flags and a default
            // target in the scanner's own environment are not the project's
            // build: macOS CI's `RUSTFLAGS=-C split-debuginfo=unpacked` made
            // rustc refuse the RISC-V target, and the configuration came back
            // `cargo-failed`.
            for (key, _) in std::env::vars_os() {
                let key = key.to_string_lossy();
                if AMBIENT_BUILD_VARS.contains(&key.as_ref())
                    || (key.starts_with("CARGO_TARGET_") && key.ends_with("_RUSTFLAGS"))
                {
                    cmd.env_remove(key.as_ref());
                }
            }
            let _ = tx.send(cmd.output());
        });
        let output = match rx.recv_timeout(timeout) {
            Ok(Ok(o)) => o,
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => return Err(NotAppliedReason::CargoNotFound),
            Ok(Err(_)) => return Err(NotAppliedReason::CargoFailed),
            Err(_) => return Err(NotAppliedReason::TimedOut),
        };
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let reason = NotAppliedReason::of_stderr(&stderr);
            tracing::warn!(
                package = %config.package,
                workspace = %workspace_dir.display(),
                reason = reason.as_str(),
                stderr = %stderr.lines().take(5).collect::<Vec<_>>().join(" | "),
                "cargo build configuration not applied (spec 1976)"
            );
            return Err(reason);
        }
        let mut set = BTreeSet::new();
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            if let Some((parsed, proc_macro)) = parse_tree_line(line) {
                if proc_macro {
                    reach.proc_macros.insert(parsed.clone());
                }
                set.insert(parsed);
            }
        }
        match edges {
            "normal,no-proc-macro" => reach.image = set,
            "normal" => reach.normal = set,
            "normal,build" => reach.build = set,
            _ => reach.dev = set,
        }
    }
    Ok(reach)
}

/// One crate's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CrateOutcome {
    Applied { root: ConfiguredRoot, unmatched: usize },
    NotApplied { purl: String, reason: NotAppliedReason },
}

/// One configuration's outcome (C338's array entries).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConfigurationOutcome {
    pub(crate) config: CargoBuildConfig,
    pub(crate) results: Vec<CrateOutcome>,
    /// Set when no crate of that name was found.
    pub(crate) reason: Option<NotAppliedReason>,
}

/// Every configuration's outcome, in command-line order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CargoBuildConfigurations(pub(crate) Vec<ConfigurationOutcome>);

impl CargoBuildConfigurations {
    /// The applied configurations' crates and sets, for the scope derivation.
    pub(crate) fn configured_roots(&self) -> Vec<ConfiguredRoot> {
        self.0
            .iter()
            .flat_map(|o| o.results.iter())
            .filter_map(|r| match r {
                CrateOutcome::Applied { root, .. } => Some(root.clone()),
                CrateOutcome::NotApplied { .. } => None,
            })
            .collect()
    }

    fn to_json(&self) -> serde_json::Value {
        let entries: Vec<serde_json::Value> = self
            .0
            .iter()
            .map(|o| {
                let mut m = serde_json::Map::new();
                m.insert("args".into(), o.config.args.clone().into());
                m.insert("package".into(), o.config.package.clone().into());
                if let Some(t) = &o.config.target {
                    m.insert("target".into(), t.clone().into());
                }
                m.insert("features".into(), o.config.features.iter().cloned().collect::<Vec<_>>().into());
                m.insert("no-default-features".into(), o.config.no_default_features.into());
                m.insert("all-features".into(), o.config.all_features.into());
                let mut results: Vec<(String, serde_json::Value)> = o
                    .results
                    .iter()
                    .map(|r| match r {
                        CrateOutcome::Applied { root, unmatched } => (
                            root.purl.clone(),
                            serde_json::json!({
                                "crate": root.purl,
                                "status": "applied",
                                "runtime": root.image.len(),
                                "build": root.proc_macro.len() + root.build.len(),
                                "development": root.dev.len(),
                                "unmatched": unmatched,
                            }),
                        ),
                        CrateOutcome::NotApplied { purl, reason } => (
                            purl.clone(),
                            serde_json::json!({"crate": purl, "status": "not-applied", "reason": reason.as_str()}),
                        ),
                    })
                    .collect();
                results.sort_by(|a, b| a.0.cmp(&b.0));
                m.insert("results".into(), results.into_iter().map(|(_, v)| v).collect::<Vec<_>>().into());
                if let Some(r) = o.reason {
                    m.insert("reason".into(), r.as_str().into());
                }
                serde_json::Value::Object(m)
            })
            .collect();
        serde_json::Value::Array(entries)
    }
}

/// C338 (spec 1976): `waybill:cargo-build-configurations`.
pub(crate) const CARGO_BUILD_CONFIGURATIONS_KEY: &str = "waybill:cargo-build-configurations";

/// C338 as the cargo reader's fact.
pub(crate) static CONFIGURATIONS: crate::scan_fs::catalog::facts::FactDecl<CargoBuildConfigurations> =
    crate::scan_fs::catalog::facts::FactDecl {
        id: "cargo-build-configurations",
        rule: crate::scan_fs::catalog::facts::Rule::KeepFirst,
        to_json: Some(|v| v.to_json()),
    };

/// C338 as a document fact: the record's row; the sets stay internal.
/// `ParentOnly`: an archive member's scan applies no configuration.
pub(crate) static CONFIGURATIONS_DOC: crate::scan_fs::catalog::facts::DocumentFact<CargoBuildConfigurations> =
    crate::scan_fs::catalog::facts::DocumentFact {
        id: "cargo-build-configurations",
        keys: &[CARGO_BUILD_CONFIGURATIONS_KEY],
        rows: |v| vec![crate::scan_fs::catalog::facts::Row::new(CARGO_BUILD_CONFIGURATIONS_KEY, v.to_json())],
        across: crate::scan_fs::catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// The source kind of an entry, for matching `cargo tree` lines (R3).
fn entry_source(entry: &PackageDbEntry) -> LineSource {
    if let Ok(purl) = waybill_common::types::purl::Purl::new(entry.purl.as_str()) {
        if let Some(vcs) = purl.qualifier("vcs_url") {
            let url = vcs.strip_prefix("git+").unwrap_or(&vcs);
            return LineSource::Git(url.split('@').next().unwrap_or(url).to_string());
        }
    }
    match entry.source_type.as_deref() {
        Some("workspace") | Some("path") => LineSource::Path,
        _ => LineSource::Registry,
    }
}

/// Applies every configuration to the reader's entries: finds each crate of
/// that name among the cargo main modules, runs cargo in its workspace, and
/// maps cargo's lines to the entries' package URLs. Marks the crates cargo
/// labels proc-macros.
pub(crate) fn apply(entries: &mut [PackageDbEntry], configurations: &[CargoBuildConfig], timeout: Duration) -> CargoBuildConfigurations {
    const COMPONENT_ROLE_KEY: &str = "waybill:component-role";
    let mut index: BTreeMap<(String, String), Vec<(String, LineSource)>> = BTreeMap::new();
    for e in entries.iter() {
        index.entry((e.name.clone(), e.version.clone())).or_default().push((e.purl.as_str().to_string(), entry_source(e)));
    }
    let mut outcomes = Vec::new();
    let mut proc_macro_purls: BTreeSet<String> = BTreeSet::new();
    for config in configurations {
        let members: Vec<(String, std::path::PathBuf)> = entries
            .iter()
            .filter(|e| e.name == config.package)
            .filter(|e| e.extra_annotations.get(COMPONENT_ROLE_KEY).and_then(|v| v.as_str()) == Some("main-module"))
            .filter_map(|e| {
                let dir = match e.source_path.strip_prefix("path+file://") {
                    Some(d) => std::path::PathBuf::from(d),
                    None => Path::new(&e.source_path).parent()?.to_path_buf(),
                };
                Some((e.purl.as_str().to_string(), dir))
            })
            .collect::<BTreeMap<_, _>>()
            .into_iter()
            .collect();
        if members.is_empty() {
            outcomes.push(ConfigurationOutcome { config: config.clone(), results: Vec::new(), reason: Some(NotAppliedReason::PackageNotFound) });
            continue;
        }
        let mut results = Vec::new();
        for (purl, dir) in members {
            match run(&dir, config, timeout) {
                Err(reason) => results.push(CrateOutcome::NotApplied { purl, reason }),
                Ok(reach) => {
                    let map = |set: &BTreeSet<TreeLine>| -> (BTreeSet<String>, usize) {
                        let mut out = BTreeSet::new();
                        let mut misses = 0usize;
                        for line in set {
                            let candidates = index.get(&(line.name.clone(), line.version.clone()));
                            let hit = candidates.and_then(|c| c.iter().find(|(_, s)| *s == line.source).or_else(|| c.first()));
                            match hit {
                                Some((p, _)) => {
                                    out.insert(p.clone());
                                }
                                None => misses += 1,
                            }
                        }
                        (out, misses)
                    };
                    let (image, _) = map(&reach.image);
                    let (normal, _) = map(&reach.normal);
                    let (build, _) = map(&reach.build);
                    // The dev set holds every crate of the other three, so
                    // its misses are the configuration's unmatched lines.
                    let (dev, unmatched) = map(&reach.dev);
                    proc_macro_purls.extend(map(&reach.proc_macros).0);
                    let proc_macro: BTreeSet<String> = normal.difference(&image).cloned().collect();
                    let build_only: BTreeSet<String> = build.difference(&normal).cloned().collect();
                    let dev_only: BTreeSet<String> = dev.difference(&build).cloned().collect();
                    let root = ConfiguredRoot { purl: purl.clone(), image, proc_macro, build: build_only, dev: dev_only };
                    results.push(CrateOutcome::Applied { root, unmatched });
                }
            }
        }
        outcomes.push(ConfigurationOutcome { config: config.clone(), results, reason: None });
    }
    for e in entries.iter_mut() {
        if proc_macro_purls.contains(e.purl.as_str()) {
            e.extra_annotations.insert(super::sections::PROC_MACRO_KEY.to_string(), serde_json::Value::Bool(true));
        }
    }
    CargoBuildConfigurations(outcomes)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn the_builder_s_arguments_parse() {
        let c = parse_cargo_build_args("-p caliptra-rom --target riscv32imc-unknown-none-elf --no-default-features --features riscv,cfi").unwrap();
        assert_eq!(c.package, "caliptra-rom");
        assert_eq!(c.target.as_deref(), Some("riscv32imc-unknown-none-elf"));
        assert_eq!(c.features, ["cfi".to_string(), "riscv".to_string()].into());
        assert!(c.no_default_features && !c.all_features);
        let c2 = parse_cargo_build_args("--package=x --target=t -F a -F b,c --all-features").unwrap();
        assert_eq!((c2.package.as_str(), c2.target.as_deref()), ("x", Some("t")));
        assert_eq!(c2.features.len(), 3);
        assert!(c2.all_features);
    }

    #[test]
    fn every_refusal_names_its_problem() {
        for (value, needle) in [
            ("--target t", "name the crate"),
            ("-p a -p b", "one package"),
            ("-p a --target t --target u", "one `--target`"),
            ("-p a --target all", "not a build target"),
            ("-p a --release", "`--release` is not accepted"),
            ("-p a --features ,x", "not a feature name"),
            ("-p a;rm", "not a package name"),
            ("-p", "needs a value"),
            ("-p a --no-default-features --no-default-features", "given twice"),
        ] {
            let err = parse_cargo_build_args(value).unwrap_err();
            assert!(err.contains(needle), "{value}: {err}");
        }
    }

    #[test]
    fn cargo_tree_lines_parse() {
        let (l, pm) = parse_tree_line("serde v1.0.196").unwrap();
        assert_eq!((l.name.as_str(), l.version.as_str(), &l.source, pm), ("serde", "1.0.196", &LineSource::Registry, false));
        let (l, pm) = parse_tree_line("waybill-fixture-macros v0.1.0 (proc-macro) (/tmp/x/deps/macros)").unwrap();
        assert_eq!((&l.source, pm), (&LineSource::Path, true));
        let (l, _) = parse_tree_line("caliptra-cfi-derive v0.1.0 (proc-macro) (https://github.com/chipsalliance/caliptra-cfi.git?rev=72c7#72c75dc7) (*)").unwrap();
        assert_eq!(l.source, LineSource::Git("https://github.com/chipsalliance/caliptra-cfi.git".into()));
        let (l, _) = parse_tree_line("openssl-src v300.6.0+3.6.2").unwrap();
        assert_eq!(l.version, "300.6.0+3.6.2");
        assert!(parse_tree_line("").is_none());
    }

    #[test]
    fn cargo_s_errors_give_reasons() {
        assert_eq!(NotAppliedReason::of_stderr("error: toolchain '1.94.1-aarch64-apple-darwin' is not installed"), NotAppliedReason::ToolchainNotInstalled);
        assert_eq!(NotAppliedReason::of_stderr("error: failed to download `cfg-if v0.1.10`\n attempting to make an HTTP request, but --offline was specified"), NotAppliedReason::CacheIncomplete);
        assert_eq!(NotAppliedReason::of_stderr("error: package ID specification `x` did not match any packages"), NotAppliedReason::PackageNotFound);
        assert_eq!(NotAppliedReason::of_stderr("error: something else"), NotAppliedReason::CargoFailed);
    }
}
