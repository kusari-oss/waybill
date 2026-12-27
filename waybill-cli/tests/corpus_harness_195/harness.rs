//! Corpus harness — data-model.md Entities 2, 3, 5 + research §R2.
//!
//! Spawns the released `waybill` binary against each pinned corpus
//! target, captures the emitted CDX + SPDX 2.3 + SPDX 3 SBOMs, and
//! surfaces structured `AssertionFailure` vs `CorpusInfraError`
//! diagnostics per FR-009 / FR-012.

use std::path::PathBuf;

use super::cache::{CorpusCacheDir, CorpusCacheKey};
use super::manifest::{CorpusTarget, PinnedRef, Prepare, ScanMode, SourceKind};

// -----------------------------------------------------------------------
// Data-model Entity 2 — EmittedSboms
// -----------------------------------------------------------------------

pub struct EmittedSboms {
    pub cdx: serde_json::Value,
    pub spdx_2_3: serde_json::Value,
    pub spdx_3: serde_json::Value,
    /// Spec 2018 — the OpenVEX sidecar, when the scan made VEX statements.
    pub openvex: Option<serde_json::Value>,
    pub paths: EmittedPaths,
}

pub struct EmittedPaths {
    pub cdx: PathBuf,
    pub spdx_2_3: PathBuf,
    pub spdx_3: PathBuf,
    pub openvex: Option<PathBuf>,
}

// -----------------------------------------------------------------------
// Data-model Entity 3 — AssertionFailure
// -----------------------------------------------------------------------

#[derive(Debug)]
pub struct AssertionFailure {
    pub check_name: &'static str,
    pub format: FailureFormat,
    pub observed: String,
    pub expected: String,
    pub suggested_action: &'static str,
}

#[derive(Debug)]
pub enum FailureFormat {
    Cdx,
    Spdx23,
    Spdx3,
    /// Spec 2018 — the OpenVEX sidecar, a golden only for targets that write one.
    OpenVex,
    All,
}

impl std::fmt::Display for FailureFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FailureFormat::Cdx => "cdx",
            FailureFormat::Spdx23 => "spdx-2.3",
            FailureFormat::Spdx3 => "spdx-3",
            FailureFormat::OpenVex => "openvex",
            FailureFormat::All => "all",
        })
    }
}

impl std::fmt::Display for AssertionFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "================================================================================")?;
        writeln!(f, "✗ corpus target FAILED")?;
        writeln!(f, "--------------------------------------------------------------------------------")?;
        writeln!(f, "class:     waybill-regression")?;
        writeln!(f, "invariant: {}", self.check_name)?;
        writeln!(f, "format:    {}", self.format)?;
        writeln!(f, "observed:  {}", self.observed)?;
        writeln!(f, "expected:  {}", self.expected)?;
        writeln!(f, "next:      {}", self.suggested_action)?;
        write!(f,   "================================================================================")
    }
}

// -----------------------------------------------------------------------
// Data-model Entity 5 — CorpusInfraError (with Display per m195 T009 fix)
// -----------------------------------------------------------------------

#[derive(Debug)]
pub enum CorpusInfraError {
    GitClone { target: &'static str, stderr: String },
    OciPull { target: &'static str, stderr: String },
    SbomEmission { target: &'static str, stderr: String, missing_files: Vec<PathBuf> },
    CacheIo { path: PathBuf, kind: std::io::ErrorKind },
    OciToolMissing,
    /// #969 — a target whose `flake.lock` pins nixpkgs could not have its
    /// Haskell package set hydrated, so the offline scan would resolve
    /// nothing and the assertions would be vacuous rather than failing.
    NixpkgsHydration { target: &'static str, stderr: String },
    /// Spec 1678 — a locked Stack snapshot could not be fetched and verified
    /// before the offline scan, which would then report an offline reason
    /// instead of the boot-library versions an online scan gives.
    StackSnapshotHydration { target: &'static str, stderr: String },
    /// A `ScanMode::NixClosure` target's flake inputs could not be put in
    /// the nix store before the scan, so the scan would fetch them itself —
    /// the network activity the pre-warm exists to keep out of the scan.
    NixFlakeArchive { target: &'static str, stderr: String },
    /// An `allow_ifd` `ScanMode::NixClosure` target's output could not be
    /// built before the scan, so waybill would have no runtime closure to read
    /// and the recall floor would score the reachability walk instead.
    NixRealise { target: &'static str, stderr: String },
    /// #1677 — a target's `Prepare` step could not produce its tree, or
    /// produced one it did not change (removing nothing would silently scan
    /// the committed tree under the prepared target's name).
    Prepare { target: &'static str, detail: String },
}

impl std::fmt::Display for CorpusInfraError {
    /// Renders the corpus-infra failure block per contracts/
    /// corpus-harness.md "Diagnostic Output Format", including the
    /// `underlying error: <stderr excerpt, capped at 500 chars>` line.
    /// The `class:` value is `corpus-infra` (distinct from
    /// `AssertionFailure`'s `waybill-regression`) per FR-012.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "================================================================================")?;
        writeln!(f, "✗ corpus target FAILED")?;
        writeln!(f, "--------------------------------------------------------------------------------")?;
        writeln!(f, "class:     corpus-infra")?;
        match self {
            CorpusInfraError::GitClone { target, stderr } => {
                writeln!(f, "invariant: git-clone")?;
                writeln!(f, "target:    {target}")?;
                writeln!(f, "next:      check network / verify pinned URL still resolves publicly")?;
                writeln!(f, "underlying error: {}", truncate_stderr(stderr))?;
            }
            CorpusInfraError::NixpkgsHydration { target, stderr } => {
                writeln!(f, "invariant: nixpkgs-hydration")?;
                writeln!(f, "target:    {target}")?;
                writeln!(f, "next:      check network / verify the nixpkgs revision pinned by the target's flake.lock is still fetchable")?;
                writeln!(f, "underlying error: {}", truncate_stderr(stderr))?;
            }
            CorpusInfraError::StackSnapshotHydration { target, stderr } => {
                writeln!(f, "invariant: stack-snapshot-hydration")?;
                writeln!(f, "target:    {target}")?;
                writeln!(f, "next:      check network / verify the snapshot URL the target's stack.yaml.lock records is still fetchable and unchanged")?;
                writeln!(f, "underlying error: {}", truncate_stderr(stderr))?;
            }
            CorpusInfraError::NixFlakeArchive { target, stderr } => {
                writeln!(f, "invariant: nix-flake-archive")?;
                writeln!(f, "target:    {target}")?;
                writeln!(f, "next:      check `nix` is on PATH and the target's flake inputs are still fetchable")?;
                writeln!(f, "underlying error: {}", truncate_stderr(stderr))?;
            }
            CorpusInfraError::NixRealise { target, stderr } => {
                writeln!(f, "invariant: nix-realise")?;
                writeln!(f, "target:    {target}")?;
                writeln!(f, "next:      build the pinned output by hand (`nix build --no-link .#<attr>` in the cached repo) and read nix's error")?;
                // The prewarm reports the TAIL of nix's output (#1704): with
                // build logs on, the error is at the end, and the head-keeping
                // `truncate_stderr` would show only the start of the build.
                writeln!(f, "underlying error: {stderr}")?;
            }
            CorpusInfraError::OciPull { target, stderr } => {
                writeln!(f, "invariant: oci-pull")?;
                writeln!(f, "target:    {target}")?;
                writeln!(f, "next:      check network / verify pinned image digest still exists in registry")?;
                writeln!(f, "underlying error: {}", truncate_stderr(stderr))?;
            }
            CorpusInfraError::SbomEmission { target, stderr, missing_files } => {
                writeln!(f, "invariant: sbom-emission")?;
                writeln!(f, "target:    {target}")?;
                writeln!(f, "missing:   {missing_files:?}")?;
                writeln!(f, "next:      investigate waybill regression in the emission path for {target}")?;
                writeln!(f, "underlying error: {}", truncate_stderr(stderr))?;
            }
            CorpusInfraError::CacheIo { path, kind } => {
                writeln!(f, "invariant: cache-io")?;
                writeln!(f, "path:      {path:?}")?;
                writeln!(f, "kind:      {kind:?}")?;
                writeln!(f, "next:      check disk space / permissions on {path:?}")?;
            }
            CorpusInfraError::Prepare { target, detail } => {
                writeln!(f, "invariant: prepare")?;
                writeln!(f, "target:    {target}")?;
                writeln!(f, "next:      check the pinned tree still has the files the target's `Prepare` step removes")?;
                writeln!(f, "underlying error: {}", truncate_stderr(detail))?;
            }
            CorpusInfraError::OciToolMissing => {
                writeln!(f, "invariant: oci-tool-missing")?;
                writeln!(f, "next:      install `docker` (or set WAYBILL_CORPUS_SKIP_OCI=1 to skip image targets on this host)")?;
            }
        }
        write!(f, "================================================================================")
    }
}

fn truncate_stderr(s: &str) -> String {
    if s.len() <= 500 {
        s.to_string()
    } else {
        format!("{}... [truncated, {} total bytes]", &s[..497], s.len())
    }
}

// -----------------------------------------------------------------------
// Env gates (FR-006, contracts/corpus-harness.md env-var table)
// -----------------------------------------------------------------------

/// FR-006 opt-in gate. `#[test]` functions early-return when this
/// returns false — matches the milestone-101 windows-smoke pattern.
pub fn env_gate() -> bool {
    std::env::var("WAYBILL_RUN_PUBLIC_CORPUS").as_deref() == Ok("1")
}

pub fn skip_oci_gate() -> bool {
    std::env::var("WAYBILL_CORPUS_SKIP_OCI").as_deref() == Ok("1")
}

pub fn update_goldens_gate() -> bool {
    std::env::var("WAYBILL_UPDATE_PUBLIC_CORPUS_GOLDENS").as_deref() == Ok("1")
}

// -----------------------------------------------------------------------
// scan_target — invoke released waybill binary, capture emitted SBOMs
// -----------------------------------------------------------------------

/// Ensures the pinned artifact is hydrated (clone or pull), invokes
/// the released `waybill` binary via `env!("CARGO_BIN_EXE_waybill")`
/// (matches milestone-101 windows-smoke pattern), reads back the
/// emitted CDX + SPDX 2.3 + SPDX 3 files, and returns them parsed.
pub fn scan_target(target: &CorpusTarget) -> Result<EmittedSboms, CorpusInfraError> {
    let cache = CorpusCacheDir::default()?;
    // #1677: targets sharing a pin share the cache directory; take it alone
    // while cloning and preparing, then release it for the scan.
    let lock = cache.lock(target)?;
    let cache_dir = cache.ensure_hydrated(target)?;
    let cache_dir = prepared_dir(target, &cache_dir)?;
    drop(lock);

    let out = tempfile::tempdir().map_err(|e| CorpusInfraError::CacheIo {
        path: PathBuf::from("<tmpdir>"),
        kind: e.kind(),
    })?;
    let cdx_path = out.path().join(format!("{}.cdx.json", target.name));
    let spdx23_path = out.path().join(format!("{}.spdx.json", target.name));
    let spdx3_path = out.path().join(format!("{}.spdx3.json", target.name));

    let bin = env!("CARGO_BIN_EXE_waybill");
    let mut cmd = std::process::Command::new(bin);
    // #969: point waybill at the corpus-owned nixpkgs cache, hydrated above.
    // Never the developer's `~/.cache/waybill/nixpkgs` -- a stale local copy
    // there could make a red run look green, and a corpus run must not write
    // to the machine's own cache.
    cmd.env("WAYBILL_NIXPKGS_CACHE", cache.nixpkgs_cache_dir());
    // Spec 1678 — the corpus-owned Stack snapshot cache, hydrated above.
    cmd.env("WAYBILL_STACK_SNAPSHOT_CACHE", cache.stack_snapshot_cache_dir());
    // Corpus scans MUST NOT hit the network from the waybill side —
    // network activity is confined to the cache-hydration step. The one
    // exception is `ScanMode::NixClosure`, whose tier `--offline` refuses;
    // see that variant for how it is kept as close to offline as the tier
    // allows.
    if matches!(target.scan_mode, ScanMode::Offline) {
        cmd.arg("--offline");
    }
    cmd.arg("sbom").arg("scan");
    if let ScanMode::NixClosure { attr, allow_ifd } = target.scan_mode {
        cmd.arg("--nix-closure").arg("--nix-closure-attr").arg(attr);
        if allow_ifd {
            cmd.arg("--nix-allow-ifd");
        }
        cmd.arg("--no-deps-dev").arg("--no-clearly-defined");
    }
    match &target.source {
        SourceKind::Git { .. } => {
            cmd.arg("--path").arg(&cache_dir);
        }
        SourceKind::OciImage { image_ref } => {
            // Reference by digest so the pull is deterministic even
            // if the tag has moved since cache-hydration.
            let PinnedRef::Digest { algo_hex } = &target.pinned else {
                return Err(CorpusInfraError::SbomEmission {
                    target: target.name,
                    stderr: "OciImage target must use PinnedRef::Digest".to_string(),
                    missing_files: vec![],
                });
            };
            // image_ref is `docker.io/library/postgres:16` — for
            // digest-pinned pulls, strip the tag and append `@<digest>`.
            let base = image_ref.rsplit_once(':').map(|(b, _)| b).unwrap_or(image_ref);
            cmd.arg("--image").arg(format!("{base}@{algo_hex}"));
        }
    }
    cmd.arg("--format").arg("cyclonedx-json,spdx-2.3-json,spdx-3-json");
    cmd.arg("--output").arg(format!("cyclonedx-json={}", cdx_path.display()));
    cmd.arg("--output").arg(format!("spdx-2.3-json={}", spdx23_path.display()));
    cmd.arg("--output").arg(format!("spdx-3-json={}", spdx3_path.display()));
    // Operator override — treat the target's `name` as the SBOM
    // subject so goldens don't hard-code the tempdir path.
    cmd.arg("--root-name").arg(target.name);
    cmd.arg("--root-version").arg(pinned_ref_short(&target.pinned));
    // #1704: per-target scan time in the job log, so a slow or hung run says
    // which phase it was in.
    let scan_started = std::time::Instant::now();
    eprintln!("corpus: {}: scan started", target.name);
    let output = cmd.output();
    eprintln!("corpus: {}: scan finished after {}s", target.name, scan_started.elapsed().as_secs());
    let output = output
        .map_err(|e| CorpusInfraError::SbomEmission {
            target: target.name,
            stderr: format!("spawn failed: {e}"),
            missing_files: vec![],
        })?;
    if !output.status.success() {
        return Err(CorpusInfraError::SbomEmission {
            target: target.name,
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            missing_files: [&cdx_path, &spdx23_path, &spdx3_path]
                .iter()
                .filter(|p| !p.exists())
                .map(|p| (*p).clone())
                .collect(),
        });
    }
    let cdx = parse_file(&cdx_path, target.name)?;
    let spdx_2_3 = parse_file(&spdx23_path, target.name)?;
    let spdx_3 = parse_file(&spdx3_path, target.name)?;

    // Persist the tempdir beyond the enclosing `out` scope by
    // renaming the emitted files under the target's cache dir; the
    // Layer 2 golden diff step needs the paths after `scan_target`
    // returns.
    let persist_dir = cache_dir.join("emitted");
    std::fs::create_dir_all(&persist_dir).ok();
    let final_cdx = persist_dir.join(format!("{}.cdx.json", target.name));
    let final_spdx23 = persist_dir.join(format!("{}.spdx.json", target.name));
    let final_spdx3 = persist_dir.join(format!("{}.spdx3.json", target.name));
    std::fs::copy(&cdx_path, &final_cdx).map_err(|e| CorpusInfraError::CacheIo {
        path: final_cdx.clone(),
        kind: e.kind(),
    })?;
    std::fs::copy(&spdx23_path, &final_spdx23).map_err(|e| CorpusInfraError::CacheIo {
        path: final_spdx23.clone(),
        kind: e.kind(),
    })?;
    std::fs::copy(&spdx3_path, &final_spdx3).map_err(|e| CorpusInfraError::CacheIo {
        path: final_spdx3.clone(),
        kind: e.kind(),
    })?;
    // Spec 2018 — the sidecar lands beside the SPDX 2.3 document, named after
    // it (`<target>.spdx.json` → `<target>.openvex.json`), when the scan made
    // VEX statements. A copy left by an earlier run must not stand in for it.
    let openvex_path = out.path().join(format!("{}.openvex.json", target.name));
    let final_openvex = persist_dir.join(format!("{}.openvex.json", target.name));
    let _ = std::fs::remove_file(&final_openvex);
    let (openvex, final_openvex) = if openvex_path.exists() {
        let doc = parse_file(&openvex_path, target.name)?;
        std::fs::copy(&openvex_path, &final_openvex).map_err(|e| CorpusInfraError::CacheIo {
            path: final_openvex.clone(),
            kind: e.kind(),
        })?;
        (Some(doc), Some(final_openvex))
    } else {
        (None, None)
    };

    Ok(EmittedSboms {
        cdx,
        spdx_2_3,
        spdx_3,
        openvex,
        paths: EmittedPaths {
            cdx: final_cdx,
            spdx_2_3: final_spdx23,
            spdx_3: final_spdx3,
            openvex: final_openvex,
        },
    })
}

fn parse_file(path: &std::path::Path, target: &'static str) -> Result<serde_json::Value, CorpusInfraError> {
    let text = std::fs::read_to_string(path).map_err(|e| CorpusInfraError::SbomEmission {
        target,
        stderr: format!("read failed for {}: {e}", path.display()),
        missing_files: vec![path.to_path_buf()],
    })?;
    serde_json::from_str(&text).map_err(|e| CorpusInfraError::SbomEmission {
        target,
        stderr: format!("json parse failed for {}: {e}", path.display()),
        missing_files: vec![],
    })
}

/// #1677: the tree to scan. The clone itself for `Prepare::None`; otherwise a
/// git worktree of the pinned commit at a fixed path beside the clone,
/// recreated on every run so no earlier run's change carries over, with the
/// target's change applied. See `manifest::Prepare`.
fn prepared_dir(target: &CorpusTarget, repo: &std::path::Path) -> Result<PathBuf, CorpusInfraError> {
    let Some(name) = target.prepare.dir_name() else {
        return Ok(repo.to_path_buf());
    };
    let fail = |detail: String| CorpusInfraError::Prepare { target: target.name, detail };
    let PinnedRef::Sha { hex } = &target.pinned else {
        return Err(fail("a prepared target must be a git target pinned by SHA".to_string()));
    };
    let parent = repo.parent().ok_or_else(|| fail(format!("{} has no parent", repo.display())))?;
    let dest = parent.join(name);
    let git = |args: &[&std::ffi::OsStr]| -> Result<(), CorpusInfraError> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .map_err(|e| fail(format!("spawn git: {e}")))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(fail(format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr))))
        }
    };
    if dest.exists() {
        std::fs::remove_dir_all(&dest).map_err(|e| CorpusInfraError::CacheIo { path: dest.clone(), kind: e.kind() })?;
    }
    git(&["worktree".as_ref(), "prune".as_ref()])?;
    git(&["worktree".as_ref(), "add".as_ref(), "--detach".as_ref(), dest.as_os_str(), (*hex).as_ref()])?;
    match target.prepare {
        Prepare::None => {}
        Prepare::RemoveHpackGeneratedCabal => {
            let removed = remove_hpack_generated_cabal(&dest).map_err(|e| fail(format!("walking {}: {e}", dest.display())))?;
            if removed == 0 {
                return Err(fail("no hpack-generated .cabal found to remove".to_string()));
            }
        }
    }
    Ok(dest)
}

/// Delete every `*.cabal` under `root` (`.git` excluded) whose first four
/// lines contain `hpack`, the header hpack writes into a file it generates.
/// Returns how many were removed.
fn remove_hpack_generated_cabal(root: &std::path::Path) -> std::io::Result<usize> {
    let mut removed = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if entry.file_name() != ".git" {
                    stack.push(path);
                }
            } else if kind.is_file() && path.extension().is_some_and(|e| e == "cabal") {
                let bytes = std::fs::read(&path)?;
                if bytes.split(|b| *b == b'\n').take(4).any(|l| l.windows(5).any(|w| w == b"hpack")) {
                    std::fs::remove_file(&path)?;
                    removed += 1;
                }
            }
        }
    }
    Ok(removed)
}

fn pinned_ref_short(p: &PinnedRef) -> String {
    match p {
        PinnedRef::Sha { hex } => hex[..hex.len().min(7)].to_string(),
        PinnedRef::Digest { algo_hex } => {
            algo_hex
                .rsplit_once(':')
                .map(|(_, h)| h[..h.len().min(12)].to_string())
                .unwrap_or_else(|| algo_hex.to_string())
        }
    }
}
