//! Spec 1975 (#2035): keeping Go's writes out of the scanned tree.
//!
//! The `go` commands a scan runs can write beside the files they read:
//! `go.work.sum` in a workspace, and `go.sum` in a module when `-mod=mod` is
//! in effect (research R0). Each child therefore runs against a scratch copy
//! of the file Go would write beside:
//!
//! - **Workspace mode** (the `go.work` Go would use): `GOWORK` names a copy
//!   whose local `use` paths and `replace` targets are made absolute, with
//!   any `go.work.sum` copied beside it.
//! - **Module mode:** a `-modfile=<scratch>/go.mod` argument, with copies of
//!   `go.mod` and `go.sum`.
//!
//! Go reads sources from the real directories, so its output is unchanged
//! (measured byte-identical, research R1).
//!
//! Every child also gets `-buildvcs=false` (appended to `GOFLAGS`): with VCS
//! stamping on, Go runs `git status`, which rewrites a racy `.git/index`
//! (one whose files are as new as the index). The test-suite check found it
//! on a freshly committed workspace (spec 1975, T011). Go applies a
//! `GOFLAGS` entry only to commands that accept it. Every scratch is a subdirectory
//! of one per-scan directory, `<temp>/waybill-scratch-<pid>-<nonce>/`,
//! which [`ScratchRootGuard`] removes when the scan ends: a child a caller
//! stopped waiting for may still be running, and its late write then lands
//! in a removed directory and fails harmlessly.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

static SCRATCH_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// The per-scan scratch directory, named on first use.
fn scratch_root() -> &'static Path {
    SCRATCH_ROOT.get_or_init(|| {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("waybill-scratch-{}-{nonce:08x}", std::process::id()))
    })
}

/// Spec 1990 (#2129, research R3): the scan's own module cache and `GOPATH`,
/// one of each per scan, shared by every `go` child, so `--warm-go-cache`
/// fills the cache `go mod graph` then reads. They live in the per-scan
/// scratch directory and go with it.
fn scan_go_dirs() -> Option<&'static ScanGoDirs> {
    static DIRS: OnceLock<Option<ScanGoDirs>> = OnceLock::new();
    DIRS.get_or_init(|| {
        let root = scratch_root();
        let dirs = ScanGoDirs {
            modcache: root.join("gomodcache"),
            gopath: root.join("gopath"),
            gocache: root.join("gocache"),
            home: root.join("home"),
        };
        for d in [&dirs.modcache, &dirs.gopath, &dirs.gocache, &dirs.home] {
            std::fs::create_dir_all(d).ok()?;
        }
        telemetry_off(&dirs.home);
        Some(dirs)
    })
    .as_ref()
}

/// Spec 1991 (#2141): Go telemetry off in the scan's own home, as `go
/// telemetry off` would write it, for each place `os.UserConfigDir()` can
/// point (macOS, the `XDG_CONFIG_HOME` `isolate_home` sets, Windows).
/// Measured with go 1.27.5: with this file a `go` child writes nothing under
/// that home. Without it Go writes counters, and its uploader, a process that
/// outlives the command, can recreate them after the scan has removed its
/// scratch root (found by T015: two roots left in a full test run).
fn telemetry_off(home: &Path) {
    for config in [home.join("Library").join("Application Support"), home.join(".config"), home.join("AppData").join("Roaming")] {
        let dir = config.join("go").join("telemetry");
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join("mode"), "off");
        }
    }
}

/// The scan's own Go directories (specs 1990, 1991), under the scratch root.
struct ScanGoDirs {
    modcache: PathBuf,
    gopath: PathBuf,
    /// Spec 1991 (#2141): the build cache.
    gocache: PathBuf,
    /// Spec 1991 (#2141): `HOME` for a child that cannot reach the network,
    /// so Go's telemetry, which follows the user's configuration directory
    /// and ignores `GOTELEMETRY`, is written here (research R5).
    home: PathBuf,
}

/// Spec 1991 (#2141, research R5): gives a `go` child that cannot reach the
/// network a scan-scoped home, unless the gate holds. Go writes telemetry
/// under `os.UserConfigDir()`, so on Unix that is `HOME` and
/// `XDG_CONFIG_HOME`, on Windows `APPDATA`. The online fetchers (`go mod
/// graph`, `go mod download`, and online `go list` and `go mod why`, which
/// can fetch modules) keep the user's, for their credentials.
pub(crate) fn isolate_home(cmd: &mut Command) {
    if super::host_cache::allowed() {
        return;
    }
    let Some(dirs) = scan_go_dirs() else { return };
    if cfg!(windows) {
        cmd.env("USERPROFILE", &dirs.home)
            .env("APPDATA", dirs.home.join("AppData").join("Roaming"))
            .env("LOCALAPPDATA", dirs.home.join("AppData").join("Local"));
    } else {
        cmd.env("HOME", &dirs.home).env("XDG_CONFIG_HOME", dirs.home.join(".config"));
    }
    cmd.env("GOCACHE", &dirs.gocache);
}

/// Spec 1991 (#2141): `go version`, with [`isolate_home`]: it never reaches
/// the network, and Go writes telemetry even for it (measured).
pub(crate) fn go_version() -> std::io::Result<std::process::Output> {
    let mut cmd = Command::new("go");
    cmd.arg("version");
    isolate_home(&mut cmd);
    cmd.output()
}

/// The per-scan scratch directory itself, created: a neutral working
/// directory for a `go` child that has no tree of its own (spec 1990's `go
/// env GOMODCACHE`). Removed with the scan, like everything under it.
pub(crate) fn scratch_dir() -> Option<&'static Path> {
    let root = scratch_root();
    std::fs::create_dir_all(root).ok()?;
    Some(root)
}

/// A subdirectory of the per-scan scratch directory, removed when dropped.
/// Gradle's `--project-cache-dir` uses one too (spec 1975).
pub(crate) fn scratch_subdir(prefix: &str) -> std::io::Result<tempfile::TempDir> {
    let root = scratch_root();
    std::fs::create_dir_all(root)?;
    tempfile::Builder::new().prefix(prefix).tempdir_in(root)
}

/// Removes the per-scan scratch directory when dropped. `scan_cmd::execute`
/// holds one for the whole scan.
#[must_use = "the scratch directory is removed when the guard is dropped"]
pub(crate) struct ScratchRootGuard(());

impl ScratchRootGuard {
    pub(crate) fn new() -> ScratchRootGuard {
        ScratchRootGuard(())
    }
}

impl Drop for ScratchRootGuard {
    fn drop(&mut self) {
        if let Some(root) = SCRATCH_ROOT.get() {
            let _ = std::fs::remove_dir_all(root);
        }
    }
}

/// Which file the child is pointed at.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Mode {
    /// `GOWORK=<scratch>/go.work`.
    Workspace(PathBuf),
    /// `-modfile=<scratch>/go.mod`.
    Module(PathBuf),
    /// Nothing to redirect: no `go.mod` at or above the working directory,
    /// or an explicit `GOWORK` naming a file that does not exist. Go fails
    /// or matches nothing there, and writes nothing.
    Nothing,
}

/// One scratch copy, for one `go` child. Removed when dropped.
#[derive(Debug)]
pub(crate) struct GoScratch {
    _dir: Option<tempfile::TempDir>,
    mode: Mode,
}

impl GoScratch {
    /// Prepares the scratch for a `go` child that will run in `cwd`.
    pub(crate) fn prepare(cwd: &Path) -> std::io::Result<GoScratch> {
        let gowork = std::env::var("GOWORK").ok();
        match go_work_in_use(cwd, gowork.as_deref()) {
            WorkFile::Off => Self::module(cwd),
            WorkFile::Missing => Ok(GoScratch { _dir: None, mode: Mode::Nothing }),
            WorkFile::At(go_work) => Self::workspace(&go_work),
        }
    }

    /// A scratch that redirects nothing, for tests of how a command is built.
    #[cfg(test)]
    pub(crate) fn nothing() -> GoScratch {
        GoScratch { _dir: None, mode: Mode::Nothing }
    }

    fn new_dir() -> std::io::Result<tempfile::TempDir> {
        scratch_subdir("go-")
    }

    fn workspace(go_work: &Path) -> std::io::Result<GoScratch> {
        let dir = Self::new_dir()?;
        let base = go_work.parent().unwrap_or(Path::new("."));
        let text = std::fs::read_to_string(go_work)?;
        let copy = dir.path().join("go.work");
        std::fs::write(&copy, absolutize_go_work(&text, base))?;
        let sum = base.join("go.work.sum");
        if sum.is_file() {
            std::fs::copy(&sum, dir.path().join("go.work.sum"))?;
        }
        Ok(GoScratch { _dir: Some(dir), mode: Mode::Workspace(copy) })
    }

    fn module(cwd: &Path) -> std::io::Result<GoScratch> {
        let Some(module_dir) = cwd.ancestors().find(|d| d.join("go.mod").is_file()) else {
            return Ok(GoScratch { _dir: None, mode: Mode::Nothing });
        };
        let dir = Self::new_dir()?;
        let copy = dir.path().join("go.mod");
        std::fs::copy(module_dir.join("go.mod"), &copy)?;
        let sum = module_dir.join("go.sum");
        if sum.is_file() {
            std::fs::copy(&sum, dir.path().join("go.sum"))?;
        }
        Ok(GoScratch { _dir: Some(dir), mode: Mode::Module(copy) })
    }

    /// Points `cmd` at the scratch. `args` are the `go` arguments; a
    /// module-mode `-modfile=` is inserted after the subcommand words
    /// (`list`, or `mod <verb>`), so it is never read as a package.
    pub(crate) fn apply(&self, cmd: &mut Command, args: &[String]) {
        add_goflag(cmd, "-buildvcs=false");
        // Spec 1990 (#2129, research R3): without `--go-host-cache` on a
        // directory scan, the child reads and writes neither the host's
        // module cache nor Go's configuration file. `-modcacherw` leaves the
        // scan's cache removable.
        if !super::host_cache::allowed() {
            // Spec 1991 (#2141): the build cache too.
            if let Some(dirs) = scan_go_dirs() {
                cmd.env("GOMODCACHE", &dirs.modcache).env("GOPATH", &dirs.gopath).env("GOCACHE", &dirs.gocache);
            }
            cmd.env("GOENV", "off");
            add_goflag(cmd, "-modcacherw");
        }
        let mut args = args.to_vec();
        match &self.mode {
            Mode::Workspace(go_work) => {
                cmd.env("GOWORK", go_work);
            }
            Mode::Module(mod_file) => {
                let at = if args.first().map(String::as_str) == Some("mod") { 2 } else { 1 };
                let at = at.min(args.len());
                args.insert(at, format!("-modfile={}", mod_file.display()));
            }
            Mode::Nothing => {}
        }
        cmd.args(args);
    }
}

/// Appends `flag` to the `GOFLAGS` the child gets: the value already set on
/// `cmd` (the offline `-mod=mod`), else the inherited one.
fn add_goflag(cmd: &mut Command, flag: &str) {
    let set = cmd.get_envs().find(|(k, _)| *k == "GOFLAGS").map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()));
    let current = match set {
        Some(v) => v.unwrap_or_default(),
        None => std::env::var("GOFLAGS").unwrap_or_default(),
    };
    let value = if current.trim().is_empty() { flag.to_string() } else { format!("{} {flag}", current.trim()) };
    cmd.env("GOFLAGS", value);
}

enum WorkFile {
    /// Module mode.
    Off,
    /// An explicit `GOWORK` naming a file that does not exist.
    Missing,
    At(PathBuf),
}

/// The `go.work` Go would use for a command run in `cwd`: `GOWORK` when set
/// (`off` means module mode; empty or `auto` means search), else the nearest
/// `go.work` at or above `cwd`. Go's search is not limited to a scan root.
fn go_work_in_use(cwd: &Path, gowork: Option<&str>) -> WorkFile {
    match gowork.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("off") => return WorkFile::Off,
        Some(v) if !v.is_empty() && !v.eq_ignore_ascii_case("auto") => {
            let p = PathBuf::from(v);
            return if p.is_file() { WorkFile::At(p) } else { WorkFile::Missing };
        }
        _ => {}
    }
    match cwd.ancestors().map(|d| d.join("go.work")).find(|p| p.is_file()) {
        Some(p) => WorkFile::At(p),
        None => WorkFile::Off,
    }
}

/// Whether a `go.work` path token is a local path Go resolves against the
/// `go.work`'s directory (measured with Go 1.27.3, research R1).
fn is_local(token: &str) -> bool {
    token == "." || token == ".." || token.starts_with("./") || token.starts_with("../")
}

/// `token`, unquoted, and whether it was quoted. Go accepts `"…"` and
/// backquoted strings in `go.work`.
fn unquote(token: &str) -> (String, bool) {
    let t = token.trim();
    if t.len() >= 2 && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('`') && t.ends_with('`'))) {
        let inner = &t[1..t.len() - 1];
        let unescaped = if t.starts_with('"') { inner.replace("\\\"", "\"").replace("\\\\", "\\") } else { inner.to_string() };
        (unescaped, true)
    } else {
        (t.to_string(), false)
    }
}

/// `path` as a `go.work` token: bare when it holds no space, quote or
/// comment marker, else double-quoted with `\` and `"` escaped.
fn requote(path: &str, was_quoted: bool) -> String {
    let needs = was_quoted || path.chars().any(|c| c.is_whitespace() || c == '"' || c == '`') || path.contains("//");
    if needs {
        format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        path.to_string()
    }
}

/// Splits a line into its code and its trailing `//` comment (outside a
/// quoted string).
fn split_comment(line: &str) -> (&str, &str) {
    let mut quote: Option<char> = None;
    let bytes: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut byte = 0;
    while i < bytes.len() {
        let c = bytes[i];
        match quote {
            Some(q) if c == q => quote = None,
            Some('"') if c == '\\' => {
                byte += c.len_utf8();
                i += 1;
                if i < bytes.len() {
                    byte += bytes[i].len_utf8();
                }
                i += 1;
                continue;
            }
            Some(_) => {}
            None if c == '"' || c == '`' => quote = Some(c),
            None if c == '/' && bytes.get(i + 1) == Some(&'/') => return (&line[..byte], &line[byte..]),
            None => {}
        }
        byte += c.len_utf8();
        i += 1;
    }
    (line, "")
}

/// Rewrites the first local-path token of `code` (a `use` entry).
fn rewrite_use_entry(code: &str, base: &Path) -> String {
    let lead = &code[..code.len() - code.trim_start().len()];
    let body = code.trim();
    if body.is_empty() {
        return code.to_string();
    }
    let (path, quoted) = unquote(body);
    if !is_local(&path) {
        return code.to_string();
    }
    let abs = base.join(&path);
    let trail = &code[code.trim_end().len()..];
    format!("{lead}{}{trail}", requote(&abs.to_string_lossy(), quoted))
}

/// Rewrites the target of a `replace` entry (`<mod> [ver] => <target> [ver]`).
fn rewrite_replace_entry(code: &str, base: &Path) -> String {
    let Some(arrow) = code.find("=>") else {
        return code.to_string();
    };
    let (left, right) = code.split_at(arrow + 2);
    let lead = &right[..right.len() - right.trim_start().len()];
    let rest = right.trim_start();
    // The target is the first token; quoted paths may hold spaces.
    let end = if rest.starts_with('"') || rest.starts_with('`') {
        let q = rest.chars().next().unwrap_or('"');
        rest[1..].find(q).map(|i| i + 2).unwrap_or(rest.len())
    } else {
        rest.find(char::is_whitespace).unwrap_or(rest.len())
    };
    let (target, after) = rest.split_at(end);
    let (path, quoted) = unquote(target);
    if !is_local(&path) {
        return code.to_string();
    }
    let abs = base.join(&path);
    format!("{left}{lead}{}{after}", requote(&abs.to_string_lossy(), quoted))
}

/// `go.work` text with local `use` paths and `replace` targets made
/// absolute against `base`; every other byte kept.
pub(crate) fn absolutize_go_work(text: &str, base: &Path) -> String {
    #[derive(PartialEq)]
    enum Block {
        None,
        Use,
        Replace,
    }
    let mut block = Block::None;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (body, newline) = match line.strip_suffix('\n') {
            Some(b) => (b, "\n"),
            None => (line, ""),
        };
        let (code, comment) = split_comment(body);
        let trimmed = code.trim();
        let rewritten = if block != Block::None {
            if trimmed == ")" {
                block = Block::None;
                code.to_string()
            } else if block == Block::Use {
                rewrite_use_entry(code, base)
            } else {
                rewrite_replace_entry(code, base)
            }
        } else if let Some(rest) = trimmed.strip_prefix("use") {
            if rest.trim() == "(" {
                block = Block::Use;
                code.to_string()
            } else if rest.starts_with(char::is_whitespace) {
                let at = code.find("use").unwrap_or(0) + 3;
                format!("{}{}", &code[..at], rewrite_use_entry(&code[at..], base))
            } else {
                code.to_string()
            }
        } else if let Some(rest) = trimmed.strip_prefix("replace") {
            if rest.trim() == "(" {
                block = Block::Replace;
                code.to_string()
            } else if rest.starts_with(char::is_whitespace) {
                rewrite_replace_entry(code, base)
            } else {
                code.to_string()
            }
        } else {
            code.to_string()
        };
        out.push_str(&rewritten);
        out.push_str(comment);
        out.push_str(newline);
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    const BASE: &str = "/w";

    fn abs(text: &str) -> String {
        absolutize_go_work(text, Path::new(BASE))
    }

    #[test]
    fn use_paths_single_line_and_block() {
        assert_eq!(abs("go 1.22\n\nuse ./a\n"), "go 1.22\n\nuse /w/./a\n");
        assert_eq!(
            abs("use (\n\t./a // the app\n\t../b\n\t.\n\t/abs/c\n)\n"),
            "use (\n\t/w/./a // the app\n\t/w/../b\n\t/w/.\n\t/abs/c\n)\n"
        );
    }

    #[test]
    fn replace_targets_local_only() {
        assert_eq!(
            abs("replace example.com/x => ./x\nreplace example.com/y v1.0.0 => example.com/z v2.0.0\n"),
            "replace example.com/x => /w/./x\nreplace example.com/y v1.0.0 => example.com/z v2.0.0\n"
        );
        assert_eq!(
            abs("replace (\n\texample.com/x v1.0.0 => ../x // local\n\texample.com/q => example.com/r v1.2.3\n)\n"),
            "replace (\n\texample.com/x v1.0.0 => /w/../x // local\n\texample.com/q => example.com/r v1.2.3\n)\n"
        );
    }

    #[test]
    fn quoted_paths_stay_quoted_and_other_lines_are_kept() {
        assert_eq!(abs("use \"./my dir\"\n"), "use \"/w/./my dir\"\n");
        let other = "go 1.22\ntoolchain go1.27.3\ngodebug (\n\tdefault=go1.21\n)\n// a comment with ./x\n";
        assert_eq!(abs(other), other);
        assert_eq!(abs("use ./a"), "use /w/./a", "no trailing newline");
    }

    #[test]
    fn the_go_work_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("ws");
        std::fs::create_dir_all(ws.join("a/b")).unwrap();
        std::fs::write(ws.join("go.work"), "go 1.22\n").unwrap();
        assert!(matches!(go_work_in_use(&ws.join("a/b"), None), WorkFile::At(p) if p == ws.join("go.work")));
        assert!(matches!(go_work_in_use(&ws.join("a/b"), Some("auto")), WorkFile::At(_)));
        assert!(matches!(go_work_in_use(&ws.join("a/b"), Some("off")), WorkFile::Off));
        assert!(matches!(go_work_in_use(&ws, Some(dir.path().join("none").to_str().unwrap())), WorkFile::Missing));
        let other = dir.path().join("other.work");
        std::fs::write(&other, "go 1.22\n").unwrap();
        assert!(matches!(go_work_in_use(&ws, Some(other.to_str().unwrap())), WorkFile::At(p) if p == other));
        assert!(matches!(go_work_in_use(dir.path(), None), WorkFile::Off), "no go.work at or above");
    }

    #[test]
    fn module_mode_inserts_modfile_after_the_subcommand_and_copies_go_sum() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = tempfile::tempdir().unwrap();
        let m = dir.path().join("m");
        std::fs::create_dir_all(m.join("pkg")).unwrap();
        std::fs::write(m.join("go.mod"), "module example.com/m\n").unwrap();
        std::fs::write(m.join("go.sum"), "x\n").unwrap();
        let s = GoScratch::module(&m.join("pkg")).unwrap();
        let Mode::Module(mod_file) = &s.mode else { panic!("{:?}", s.mode) };
        assert_eq!(std::fs::read_to_string(mod_file).unwrap(), "module example.com/m\n");
        assert!(mod_file.with_file_name("go.sum").is_file());
        for (args, at) in [(vec!["list", "all"], 1), (vec!["mod", "why", "-m", "x"], 2), (vec!["mod", "graph"], 2)] {
            let args: Vec<String> = args.into_iter().map(String::from).collect();
            let mut cmd = Command::new("go");
            s.apply(&mut cmd, &args);
            let got: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
            assert_eq!(got[at], format!("-modfile={}", mod_file.display()), "{got:?}");
            assert_eq!(got.len(), args.len() + 1);
        }
        let none = GoScratch::module(dir.path()).unwrap();
        assert_eq!(none.mode, Mode::Nothing, "no go.mod at or above");
    }

    #[test]
    fn workspace_mode_sets_gowork_and_copies_go_work_sum() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(ws.join("go.work"), "go 1.22\n\nuse ./a\n").unwrap();
        std::fs::write(ws.join("go.work.sum"), "s\n").unwrap();
        let s = GoScratch::workspace(&ws.join("go.work")).unwrap();
        let Mode::Workspace(copy) = &s.mode else { panic!("{:?}", s.mode) };
        assert_eq!(std::fs::read_to_string(copy).unwrap(), format!("go 1.22\n\nuse {}\n", ws.join("./a").display()));
        assert_eq!(std::fs::read_to_string(copy.with_file_name("go.work.sum")).unwrap(), "s\n");
        let mut cmd = Command::new("go");
        s.apply(&mut cmd, &["list".into(), "all".into()]);
        let env: Vec<_> = cmd.get_envs().filter(|(k, _)| *k == "GOWORK").map(|(_, v)| v.unwrap().to_owned()).collect();
        assert_eq!(env, [copy.as_os_str().to_owned()]);
    }

    #[test]
    fn buildvcs_is_off_and_goflags_already_set_are_kept() {
        // With `--go-host-cache` (spec 1990), so `apply` adds only spec
        // 1975's flag; `s1990_a_go_childs_environment_follows_the_gate` covers
        // the rest.
        let mut env = crate::testing::EnvGuard::acquire();
        env.set(super::super::host_cache::ENV, "1");
        let goflags = |cmd: &Command| cmd.get_envs().find(|(k, _)| *k == "GOFLAGS").and_then(|(_, v)| v).map(|v| v.to_string_lossy().into_owned());
        let mut offline = Command::new("go");
        offline.env("GOFLAGS", "-mod=mod");
        GoScratch::nothing().apply(&mut offline, &["list".into(), "all".into()]);
        assert_eq!(goflags(&offline).as_deref(), Some("-mod=mod -buildvcs=false"));
        let mut plain = Command::new("go");
        GoScratch::nothing().apply(&mut plain, &["mod".into(), "graph".into()]);
        let inherited = std::env::var("GOFLAGS").unwrap_or_default();
        let want = if inherited.trim().is_empty() { "-buildvcs=false".to_string() } else { format!("{} -buildvcs=false", inherited.trim()) };
        assert_eq!(goflags(&plain), Some(want));
    }

    #[test]
    fn a_scratch_is_removed_on_drop_and_the_guard_removes_the_root() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module example.com/m\n").unwrap();
        let s = GoScratch::module(dir.path()).unwrap();
        let Mode::Module(mod_file) = s.mode.clone() else { panic!() };
        let held = GoScratch::module(dir.path()).unwrap();
        drop(s);
        assert!(!mod_file.exists(), "a child's scratch goes when it is dropped");
        let root = scratch_root().to_path_buf();
        assert!(root.is_dir());
        drop(ScratchRootGuard::new());
        assert!(!root.exists(), "the guard removes the per-scan directory, with a scratch still held");
        drop(held);
    }

    /// Spec 1990 (research R3): without the gate, a child gets the scan's
    /// own module cache and `GOPATH`, `GOENV=off` and `-modcacherw`; with
    /// it, none of them.
    #[test]
    fn s1991_the_build_cache_and_home_follow_the_gate() {
        let mut env = crate::testing::EnvGuard::acquire();
        let _root = ScratchRootGuard::new();
        let get = |cmd: &Command, k: &str| {
            cmd.get_envs().find(|(n, _)| *n == k).and_then(|(_, v)| v).map(|v| v.to_string_lossy().into_owned())
        };
        env.set(super::super::host_cache::ENV, "0");
        let mut cmd = Command::new("go");
        GoScratch::nothing().apply(&mut cmd, &["mod".into(), "graph".into()]);
        assert!(get(&cmd, "GOCACHE").unwrap().ends_with("gocache"), "every child gets the scan's build cache");
        assert_eq!(get(&cmd, "HOME"), None, "apply alone leaves HOME: an online fetcher keeps the user's");
        let mut cmd = Command::new("go");
        isolate_home(&mut cmd);
        if cfg!(windows) {
            assert!(get(&cmd, "APPDATA").unwrap().contains("waybill-scratch-"));
        } else {
            let home = get(&cmd, "HOME").unwrap();
            assert!(home.contains("waybill-scratch-") && home.ends_with("home"), "{home}");
            assert!(get(&cmd, "XDG_CONFIG_HOME").unwrap().starts_with(&home));
        }
        assert!(get(&cmd, "GOCACHE").unwrap().ends_with("gocache"));
        // Telemetry off in that home, wherever Go looks for its config.
        let home = PathBuf::from(get(&cmd, if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap());
        for config in ["Library/Application Support", ".config", "AppData/Roaming"] {
            assert_eq!(std::fs::read_to_string(home.join(config).join("go/telemetry/mode")).unwrap(), "off", "{config}");
        }
        env.set(super::super::host_cache::ENV, "1");
        let mut cmd = Command::new("go");
        GoScratch::nothing().apply(&mut cmd, &["mod".into(), "graph".into()]);
        isolate_home(&mut cmd);
        for k in ["GOCACHE", "HOME", "XDG_CONFIG_HOME", "APPDATA"] {
            assert_eq!(get(&cmd, k), None, "{k} under the gate");
        }
    }

    #[test]
    fn s1990_a_go_childs_environment_follows_the_gate() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let mut env = crate::testing::EnvGuard::acquire();
        let get = |cmd: &Command, k: &str| {
            cmd.get_envs().find(|(n, _)| *n == k).and_then(|(_, v)| v).map(|v| v.to_string_lossy().into_owned())
        };
        env.set(super::super::host_cache::ENV, "0");
        env.remove("GOFLAGS");
        let mut cmd = Command::new("go");
        GoScratch::nothing().apply(&mut cmd, &["list".into(), "all".into()]);
        let cache = get(&cmd, "GOMODCACHE").unwrap();
        assert!(cache.ends_with("gomodcache") && cache.contains("waybill-scratch-"), "{cache}");
        assert!(get(&cmd, "GOPATH").unwrap().ends_with("gopath"));
        assert_eq!(get(&cmd, "GOENV").as_deref(), Some("off"));
        assert_eq!(get(&cmd, "GOFLAGS").as_deref(), Some("-buildvcs=false -modcacherw"));
        env.set(super::super::host_cache::ENV, "1");
        let mut cmd = Command::new("go");
        GoScratch::nothing().apply(&mut cmd, &["list".into(), "all".into()]);
        assert_eq!(get(&cmd, "GOMODCACHE"), None);
        assert_eq!(get(&cmd, "GOPATH"), None);
        assert_eq!(get(&cmd, "GOENV"), None);
        assert_eq!(get(&cmd, "GOFLAGS").as_deref(), Some("-buildvcs=false"));
    }
}
