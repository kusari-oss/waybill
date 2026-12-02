//! Spec 1678 (#1789, #1790) — the project's GHC without the closure.
//!
//! Under `--nix-closure` the project compiler is `ClosureCompilers`, read
//! from the derivation closure, and nothing here applies (FR-010). Without
//! the closure two sources can establish it:
//! - the `--nix-eval` evaluation of the package set the flake names
//!   (FR-005);
//! - the locked Stack snapshot, or a `compiler:` override (FR-007).
//!
//! Each source either establishes a release or gives a closed-enum reason
//! why it did not. This module holds those outcomes and renders C219 for a
//! non-closure document (`contracts/c219-project-compiler.md`).

use std::collections::BTreeSet;

use super::closure_compilers::GhcRelease;

/// Where a project compiler came from. C219 `source`.
///
/// There is no closure variant: a closure document keeps
/// `ClosureCompilers` and its unchanged C219, whose absent `source` means
/// the closure (research R9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CompilerSource {
    /// `<set>.ghc.version` from the `--nix-eval` evaluation.
    NixEval,
    /// The locked remote snapshot's `resolver.compiler`, sha256-verified.
    StackSnapshot,
    /// A `compiler:` key: in `stack.yaml`, or in a local custom snapshot.
    StackCompilerKey,
    /// A compiler-only `snapshot:`/`resolver:` (`ghc-9.10.3`).
    StackCompilerResolver,
}

impl CompilerSource {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::NixEval => "nix-eval",
            Self::StackSnapshot => "stack-snapshot",
            Self::StackCompilerKey => "stack-compiler-key",
            Self::StackCompilerResolver => "stack-compiler-resolver",
        }
    }

    /// FR-002: a Stack lock outranks evaluation for the packages it governs.
    fn is_stack(self) -> bool {
        !matches!(self, Self::NixEval)
    }
}

/// Why a source established no compiler. C219 `reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoCompilerReason {
    /// The nixpkgs-Haskell pass ran without `--nix-eval`.
    NotRequested,
    /// `--offline`. For Stack, also no cached snapshot.
    Offline,
    /// The evaluation tier degraded, or `ghc.version` failed to evaluate.
    EvaluationFailed,
    /// `--nix-eval` was requested, and the pinned package set could not be
    /// obtained, so the pass stopped before evaluating. The tier records the
    /// same value (C181).
    PackageSetUnavailable,
    /// `flake.nix` names neither `haskellPackages` nor `haskell.packages.<n>`.
    PackageSetNotNamed,
    /// `haskell.packages.${…}`.
    PackageSetNotLiteral,
    /// More than one literal `haskell.packages.<n>`.
    SeveralPackageSets,
    /// The pinned nixpkgs defines no such set (FR-006).
    NonStockPackageSet,
    /// The compiler string is not `X.Y.Z`.
    ReleaseUnparseable,
    /// Not https, an HTTP or transport failure, a timeout, or a body over
    /// the cap.
    SnapshotUnreachable,
    /// The body's sha256 or length differs from the lock's.
    SnapshotSha256Mismatch,
    /// A verified snapshot names no compiler.
    SnapshotNamesNoCompiler,
}

impl NoCompilerReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::NotRequested => "not-requested",
            Self::Offline => "offline",
            Self::EvaluationFailed => "evaluation-failed",
            Self::PackageSetUnavailable => "package-set-unavailable",
            Self::PackageSetNotNamed => "package-set-not-named",
            Self::PackageSetNotLiteral => "package-set-not-literal",
            Self::SeveralPackageSets => "several-package-sets",
            Self::NonStockPackageSet => "non-stock-package-set",
            Self::ReleaseUnparseable => "release-unparseable",
            Self::SnapshotUnreachable => "snapshot-unreachable",
            Self::SnapshotSha256Mismatch => "snapshot-sha256-mismatch",
            Self::SnapshotNamesNoCompiler => "snapshot-names-no-compiler",
        }
    }
}

/// A compiler one source established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectCompiler {
    pub(crate) release: GhcRelease,
    pub(crate) source: CompilerSource,
    /// Selects platform rows: the evaluation's system, or the host's for
    /// Stack (research R7).
    pub(crate) system: String,
    /// The Stack file that named it, relative to the scan root and
    /// `/`-separated. `None` for evaluation.
    pub(crate) evidence: Option<String>,
    /// The package-set reference evaluation used (`haskellPackages`, or the
    /// literal name). Empty for Stack.
    pub(crate) sets: Vec<String>,
}

/// A source that established nothing, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NoCompiler {
    pub(crate) reason: NoCompilerReason,
    /// The sets named, for the package-set reasons.
    pub(crate) sets: Vec<String>,
}

impl NoCompiler {
    pub(crate) fn new(reason: NoCompilerReason) -> Self {
        Self { reason, sets: Vec::new() }
    }
}

pub(crate) type CompilerOutcome = Result<ProjectCompiler, NoCompiler>;

/// Every non-closure source's outcome in one scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NonClosureCompilers {
    /// `None`: the nixpkgs-Haskell pass did not run, so evaluation was not
    /// applicable.
    pub(crate) eval: Option<CompilerOutcome>,
    /// One per locked Stack project.
    pub(crate) stack: Vec<CompilerOutcome>,
}

impl NonClosureCompilers {
    /// The C219 value for a non-closure document, or `None` when no source
    /// was applicable.
    ///
    /// Exactly one of `project`, `projects` or `reason` carries the outcome:
    /// - one established release gives `project`;
    /// - several distinct releases give `projects`;
    /// - none gives the highest-precedence source's `reason`.
    pub(crate) fn document_value(&self, table_date: &str) -> Option<serde_json::Value> {
        let outcomes: Vec<&CompilerOutcome> = self.stack.iter().chain(self.eval.iter()).collect();
        if outcomes.is_empty() {
            return None;
        }
        let table = super::boot_table::table();
        let mut established: Vec<&ProjectCompiler> = outcomes.iter().filter_map(|o| o.as_ref().ok()).collect();
        // Stack first (FR-002), then by evidence, so the choice is stable.
        established.sort_by(|a, b| {
            (!a.source.is_stack(), a.source, &a.evidence).cmp(&(!b.source.is_stack(), b.source, &b.evidence))
        });
        let releases: BTreeSet<&str> = established.iter().map(|c| c.release.label.as_str()).collect();
        let compilers: serde_json::Map<String, serde_json::Value> = established
            .iter()
            .map(|c| {
                let state = if table.has_release(&c.release.version) { "in-table" } else { "absent-from-table" };
                (c.release.label.clone(), serde_json::Value::from(state))
            })
            .collect();
        let mut v = serde_json::json!({
            "compilers": compilers,
            "project": null,
            "schema": 1,
            "source": null,
            "system": null,
            "table": table_date,
        });
        let obj = v.as_object_mut()?;
        match (established.first(), releases.len()) {
            (Some(c), 1) => {
                obj.insert("project".into(), c.release.label.clone().into());
                obj.insert("source".into(), c.source.as_str().into());
                obj.insert("system".into(), c.system.clone().into());
                if let Some(e) = &c.evidence {
                    obj.insert("evidence".into(), e.clone().into());
                }
                if !c.sets.is_empty() {
                    obj.insert("sets".into(), c.sets.clone().into());
                }
            }
            (Some(_), _) => {
                let mut projects: Vec<serde_json::Value> = Vec::new();
                let mut seen: BTreeSet<(&str, &str, Option<&str>)> = BTreeSet::new();
                for c in &established {
                    if !seen.insert((c.source.as_str(), c.release.label.as_str(), c.evidence.as_deref())) {
                        continue;
                    }
                    let mut p = serde_json::json!({
                        "release": c.release.label,
                        "source": c.source.as_str(),
                        "system": c.system,
                    });
                    if let (Some(e), Some(m)) = (&c.evidence, p.as_object_mut()) {
                        m.insert("evidence".into(), e.clone().into());
                    }
                    projects.push(p);
                }
                obj.insert("projects".into(), projects.into());
            }
            (None, _) => {
                // Highest precedence first: Stack, then evaluation.
                let first = outcomes.iter().find_map(|o| o.as_ref().err());
                if let Some(n) = first {
                    obj.insert("reason".into(), n.reason.as_str().into());
                    if !n.sets.is_empty() {
                        obj.insert("sets".into(), n.sets.clone().into());
                    }
                }
            }
        }
        Some(v)
    }

    /// The C249 value for a non-closure document (#1707): every release a
    /// source established, or `None` when none did.
    pub(crate) fn advisory_identity_value(&self) -> Option<serde_json::Value> {
        let releases: BTreeSet<&str> = self
            .stack
            .iter()
            .chain(self.eval.iter())
            .filter_map(|o| o.as_ref().ok())
            .map(|c| c.release.label.as_str())
            .collect();
        super::closure_compilers::advisory_identity(releases)
    }
}

/// The scanning host as a Nix system double, for a Stack compiler's
/// platform rows (research R7): the platform Stack would build for.
pub(crate) fn host_system() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{}-{os}", std::env::consts::ARCH)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn pc(label: &str, source: CompilerSource, evidence: Option<&str>) -> ProjectCompiler {
        ProjectCompiler {
            release: GhcRelease::from_label(label).unwrap(),
            source,
            system: "x86_64-linux".to_string(),
            evidence: evidence.map(str::to_string),
            sets: if source == CompilerSource::NixEval { vec!["haskellPackages".to_string()] } else { Vec::new() },
        }
    }

    fn render(n: &NonClosureCompilers) -> String {
        n.document_value("2026-11-12").unwrap().to_string()
    }

    #[test]
    fn s1678_c219_nothing_applicable() {
        assert_eq!(NonClosureCompilers::default().document_value("t"), None);
    }

    #[test]
    fn s1678_c219_established_by_evaluation() {
        let n = NonClosureCompilers { eval: Some(Ok(pc("ghc-9.10.3", CompilerSource::NixEval, None))), stack: vec![] };
        assert_eq!(
            render(&n),
            r#"{"compilers":{"ghc-9.10.3":"in-table"},"project":"ghc-9.10.3","schema":1,"sets":["haskellPackages"],"source":"nix-eval","system":"x86_64-linux","table":"2026-11-12"}"#
        );
    }

    #[test]
    fn s1678_c219_established_by_stack_outranks_a_failed_evaluation() {
        let n = NonClosureCompilers {
            eval: Some(Err(NoCompiler::new(NoCompilerReason::NotRequested))),
            stack: vec![Ok(pc("ghc-9.0.2", CompilerSource::StackSnapshot, Some("stack.yaml.lock")))],
        };
        assert_eq!(
            render(&n),
            r#"{"compilers":{"ghc-9.0.2":"in-table"},"evidence":"stack.yaml.lock","project":"ghc-9.0.2","schema":1,"source":"stack-snapshot","system":"x86_64-linux","table":"2026-11-12"}"#
        );
    }

    #[test]
    fn s1678_c219_agreeing_sources_report_the_stack_one() {
        let n = NonClosureCompilers {
            eval: Some(Ok(pc("ghc-9.10.3", CompilerSource::NixEval, None))),
            stack: vec![Ok(pc("ghc-9.10.3", CompilerSource::StackSnapshot, Some("stack.yaml.lock")))],
        };
        let v = n.document_value("t").unwrap();
        assert_eq!(v["source"], "stack-snapshot");
        assert_eq!(v["project"], "ghc-9.10.3");
        assert!(v.get("projects").is_none() && v.get("reason").is_none());
    }

    #[test]
    fn s1678_c219_not_established_gives_the_reason() {
        let n = NonClosureCompilers { eval: Some(Err(NoCompiler::new(NoCompilerReason::NotRequested))), stack: vec![] };
        assert_eq!(
            render(&n),
            r#"{"compilers":{},"project":null,"reason":"not-requested","schema":1,"source":null,"system":null,"table":"2026-11-12"}"#
        );
        let n = NonClosureCompilers {
            eval: Some(Err(NoCompiler { reason: NoCompilerReason::NonStockPackageSet, sets: vec!["ghc9122-patched".into()] })),
            stack: vec![],
        };
        let v = n.document_value("t").unwrap();
        assert_eq!(v["reason"], "non-stock-package-set");
        assert_eq!(v["sets"], serde_json::json!(["ghc9122-patched"]));
        // Stack's failure outranks evaluation's.
        let n = NonClosureCompilers {
            eval: Some(Err(NoCompiler::new(NoCompilerReason::NotRequested))),
            stack: vec![Err(NoCompiler::new(NoCompilerReason::Offline))],
        };
        assert_eq!(n.document_value("t").unwrap()["reason"], "offline");
    }

    #[test]
    fn s1678_c219_several_releases_are_listed_not_a_reason() {
        let n = NonClosureCompilers {
            eval: Some(Ok(pc("ghc-9.10.3", CompilerSource::NixEval, None))),
            stack: vec![Ok(pc("ghc-9.6.6", CompilerSource::StackSnapshot, Some("stack.yaml.lock")))],
        };
        assert_eq!(
            render(&n),
            r#"{"compilers":{"ghc-9.10.3":"in-table","ghc-9.6.6":"in-table"},"project":null,"projects":[{"evidence":"stack.yaml.lock","release":"ghc-9.6.6","source":"stack-snapshot","system":"x86_64-linux"},{"release":"ghc-9.10.3","source":"nix-eval","system":"x86_64-linux"}],"schema":1,"source":null,"system":null,"table":"2026-11-12"}"#
        );
    }

    #[test]
    fn s1678_c219_absent_from_table_is_established_not_a_reason() {
        let n = NonClosureCompilers {
            eval: Some(Ok(ProjectCompiler {
                release: GhcRelease::from_version("9.99.1").unwrap(),
                ..pc("ghc-9.10.3", CompilerSource::NixEval, None)
            })),
            stack: vec![],
        };
        let v = n.document_value("t").unwrap();
        assert_eq!(v["compilers"], serde_json::json!({"ghc-9.99.1": "absent-from-table"}));
        assert_eq!(v["project"], "ghc-9.99.1");
        assert!(v.get("reason").is_none());
    }

    #[test]
    fn s1678_every_reason_has_a_distinct_wire_value() {
        use NoCompilerReason::*;
        let all = [
            NotRequested, Offline, EvaluationFailed, PackageSetUnavailable, PackageSetNotNamed, PackageSetNotLiteral, SeveralPackageSets,
            NonStockPackageSet, ReleaseUnparseable, SnapshotUnreachable, SnapshotSha256Mismatch,
            SnapshotNamesNoCompiler,
        ];
        let wire: BTreeSet<&str> = all.iter().map(|r| r.as_str()).collect();
        assert_eq!(wire.len(), all.len());
    }

    #[test]
    fn s1678_host_system_is_a_nix_double() {
        let s = host_system();
        let (arch, os) = s.split_once('-').unwrap();
        assert!(!arch.is_empty() && matches!(os, "linux" | "darwin" | "windows" | "freebsd"), "{s}");
    }
}
