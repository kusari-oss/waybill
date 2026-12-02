//! Spec 1653 US3 (T028, T029): include directories from a compilation
//! database, and which component each one is.
//!
//! `compile_commands.json` lists one entry per translation unit, with a
//! `command` string or an `arguments` array, and a working `directory`
//! (research R6: every include path the probe saw was absolute). Only
//! include flags are read. A 0-byte file is *absent*, not unreadable:
//! TheRock touches an empty one when CMake writes none
//! (measurements/therock.md).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

/// One translation unit: its source file and include directories, both
/// absolute and lexically normalised. Never emitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unit {
    pub(crate) file: PathBuf,
    pub(crate) includes: Vec<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

/// The units of a compilation database. An empty text is no units.
pub(crate) fn units(json: &str) -> Result<Vec<Unit>, Malformed> {
    if json.trim().is_empty() {
        return Ok(Vec::new());
    }
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| Malformed)?;
    let entries = v.as_array().ok_or(Malformed)?;
    let mut out = Vec::new();
    for e in entries {
        let Some(dir) = e["directory"].as_str() else { continue };
        let dir = Path::new(dir);
        let args: Vec<String> = match (e["arguments"].as_array(), e["command"].as_str()) {
            (Some(a), _) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
            (None, Some(c)) if is_windows_dir(dir) => split_command_windows(c),
            (None, Some(c)) => split_command(c),
            (None, None) => continue,
        };
        let file = e["file"].as_str().map(|f| absolute(dir, f)).unwrap_or_default();
        let includes = include_dirs(&args).into_iter().map(|i| absolute(dir, &i)).collect();
        out.push(Unit { file, includes });
    }
    Ok(out)
}

/// Every include directory in `units`, deduplicated.
#[cfg(test)]
pub(crate) fn include_dirs_of(units: &[Unit]) -> std::collections::BTreeSet<PathBuf> {
    units.iter().flat_map(|u| u.includes.iter().cloned()).collect()
}

/// `-I`, `-isystem`, `-iquote`, `-idirafter`, joined or separate; `/I` and
/// `-I` for `cl` and `clang-cl`.
fn include_dirs(args: &[String]) -> Vec<String> {
    let msvc = args.first().is_some_and(|c| {
        let stem = Path::new(&c.replace('\\', "/")).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        stem == "cl" || stem == "clang-cl"
    });
    include_flags(args.iter().skip(1), msvc)
}

/// #1735 review: the include directories in command-line fragments with no
/// compiler in front of them, as a file-API reply's
/// `compileCommandFragments` are. Flags-passed includes
/// (`add_compile_options(-I…)`, `CMAKE_<LANG>_FLAGS`, a toolchain's
/// `-isystem`) appear there and NOT in `compileGroups[].includes[]`
/// (measured, CMake 4.4.5). Split by Windows rules, accepting `/I`, when the
/// reply's source directory is a Windows path.
pub(crate) fn fragment_include_dirs<'a>(fragments: impl Iterator<Item = &'a str>, windows: bool) -> Vec<String> {
    let args: Vec<String> = fragments.flat_map(|f| if windows { split_command_windows(f) } else { split_command(f) }).collect();
    include_flags(args.iter(), windows)
}

fn include_flags<'a>(args: impl Iterator<Item = &'a String>, msvc: bool) -> Vec<String> {
    let mut flags: Vec<&str> = vec!["-isystem", "-iquote", "-idirafter", "-I"];
    if msvc {
        // Spec 1673 US5 (#1734): CMake 4.4.5 writes a SYSTEM include as
        // `-external:I<dir>` for `cl` and `-imsvc<dir>` for clang-cl, with
        // Ninja and NMake Makefiles alike (msvc-probe run 46471122942). Only
        // the spellings it was seen to write are read; `-external:W0`, which
        // follows, is a warning level and matches none of these.
        flags.extend(["/I", "-external:I", "-imsvc"]);
    }
    let mut out = Vec::new();
    let mut it = args;
    while let Some(a) = it.next() {
        for f in &flags {
            if let Some(rest) = a.strip_prefix(f) {
                if rest.is_empty() {
                    if let Some(next) = it.next() {
                        out.push(next.clone());
                    }
                } else {
                    out.push(rest.to_string());
                }
                break;
            }
        }
    }
    out
}

/// A POSIX-shell-style split: whitespace separates, single and double
/// quotes group, a backslash escapes the next character outside single
/// quotes. Enough for the strings CMake writes.
fn split_command(c: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = c.chars();
    let (mut single, mut double) = (false, false);
    while let Some(ch) = chars.next() {
        match ch {
            '\'' if !double => {
                single = !single;
                in_word = true;
            }
            '"' if !single => {
                double = !double;
                in_word = true;
            }
            '\\' if !single => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
                in_word = true;
            }
            c if c.is_whitespace() && !single && !double => {
                if in_word {
                    out.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            c => {
                cur.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        out.push(cur);
    }
    out
}

/// A `directory` that starts with a drive letter: the database was written
/// on Windows, where CMake quotes `command` by Windows rules (#1717 review).
pub(crate) fn is_windows_dir(dir: &Path) -> bool {
    let b = dir.as_os_str().as_encoded_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// A `command` split by Windows rules (`CommandLineToArgvW`): a backslash
/// is literal unless a run of them precedes `"`, where `2n` backslashes give
/// `n` and the quote toggles quoting, and `2n+1` give `n` and a literal `"`.
/// POSIX rules removed every backslash of `C:\src\include` (#1717 review).
fn split_command_windows(c: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut in_word, mut quoted) = (false, false);
    let mut chars = c.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                let mut n = 1;
                while chars.peek() == Some(&'\\') {
                    chars.next();
                    n += 1;
                }
                if chars.peek() == Some(&'"') {
                    cur.extend(std::iter::repeat_n('\\', n / 2));
                    if n % 2 == 1 {
                        chars.next();
                        cur.push('"');
                    }
                } else {
                    cur.extend(std::iter::repeat_n('\\', n));
                }
                in_word = true;
            }
            '"' => {
                quoted = !quoted;
                in_word = true;
            }
            c if c.is_whitespace() && !quoted => {
                if in_word {
                    out.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            c => {
                cur.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        out.push(cur);
    }
    out
}

pub(crate) fn absolute(dir: &Path, p: &str) -> PathBuf {
    let p = Path::new(p);
    normalise(&if p.is_absolute() { p.to_path_buf() } else { dir.join(p) })
}

/// Drop `.` and resolve `..` lexically.
fn normalise(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// The canonical form of `p`'s longest existing ancestor, with the rest
/// appended: a symlinked root (`/var` → `/private/var`) resolves even for a
/// directory not on disk.
pub(crate) fn canonical_lenient(p: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut cur = p;
    loop {
        if let Ok(c) = std::fs::canonicalize(cur) {
            return rest.iter().rev().fold(c, |acc, r| acc.join(r));
        }
        match (cur.parent(), cur.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                cur = parent;
            }
            _ => return p.to_path_buf(),
        }
    }
}

/// Which kind of declaration a resolver rule identifies (spec 1680, #1757):
/// rules 1–2 look at a fetch's own source tree, rule 3 at a package search's
/// install prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum RuleKind {
    /// Rule 1 (`_deps/<lc>-src`) or rule 2 (an ExternalProject source directory).
    Fetch,
    /// Rule 3 (`<prefix>/include` of a `<name>_DIR`).
    Search,
}

/// What a path inside a build was resolved to (T029).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// A declaration's name (rules 1–3): `_deps/<lc>-src`, an
    /// ExternalProject source directory, or a `<name>_DIR` install prefix,
    /// with the kind of declaration the matching rule identifies.
    Name(String, RuleKind),
    /// A component the scan already has (rule 4): a git submodule.
    Purl(String),
}

/// Where a build's dependencies live, for [`Resolver::resolve`].
pub(crate) struct Resolver<'a> {
    /// `<build>/_deps`, canonical.
    pub(crate) deps: PathBuf,
    /// ExternalProject source directory (sibling of its stamp directory) → name.
    pub(crate) ep_sources: &'a BTreeMap<PathBuf, String>,
    /// Git submodule directories, canonical → PURL.
    pub(crate) submodules: &'a BTreeMap<PathBuf, String>,
    /// Spec 1673 US2: every configured build directory (each directory whose
    /// `CMakeCache.txt` was read), canonical. Never an install prefix.
    pub(crate) build_roots: &'a BTreeSet<PathBuf>,
    /// Rule 3, indexed once (spec 1673 US4, #1734): each candidate
    /// `<prefix>/include` → (package index in `package_dirs` order, its name,
    /// walk position, prefix). Looking up a path's ancestors here costs its depth,
    /// where comparing it with every package cost the package count: 52 s of a
    /// 52.5 s scan at 4,100 units and 1,000 packages (measured).
    prefixes: HashMap<PathBuf, Vec<PrefixCandidate<'a>>>,
}

/// One rule-3 candidate: (package index in `<name>_DIR` order, its name, walk
/// position, prefix).
type PrefixCandidate<'a> = (usize, &'a String, usize, PathBuf);

/// Per package, its name and the candidates enclosing a path: (walk position, prefix).
type Enclosing<'r> = BTreeMap<usize, (&'r String, Vec<(usize, &'r Path)>)>;

/// How far above a `<name>_DIR` its install prefix may be:
/// `<prefix>/lib/cmake/<name>`, `<prefix>/share/<name>/cmake`.
const PREFIX_LEVELS: usize = 3;

impl<'a> Resolver<'a> {
    /// `package_dirs`: `<name>_DIR` → its value, canonical; indexed here for rule 3.
    pub(crate) fn new(
        deps: PathBuf,
        ep_sources: &'a BTreeMap<PathBuf, String>,
        package_dirs: &'a BTreeMap<String, PathBuf>,
        submodules: &'a BTreeMap<PathBuf, String>,
        build_roots: &'a BTreeSet<PathBuf>,
    ) -> Self {
        let mut prefixes: HashMap<PathBuf, Vec<PrefixCandidate<'a>>> = HashMap::new();
        for (i, (name, dir)) in package_dirs.iter().enumerate() {
            for (pos, prefix) in dir.ancestors().skip(1).take(PREFIX_LEVELS).enumerate() {
                prefixes.entry(prefix.join("include")).or_default().push((i, name, pos, prefix.to_path_buf()));
            }
        }
        Resolver { deps, ep_sources, submodules, build_roots, prefixes }
    }

    /// T029: the component an include directory (or a unit's source file)
    /// lies in, trying the rules in order. `None`: unresolved.
    pub(crate) fn resolve(&self, p: &Path) -> Option<Target> {
        self.resolve_noting(p).0
    }

    /// [`Self::resolve`], and whether rule 3 skipped a prefix that is a
    /// build root (spec 1673 US2, #1734): `Sub_DIR=<build>/lib/cmake/Sub`
    /// walks up to `<build>`, whose `include/` holds the project's own
    /// generated headers, not `Sub`'s.
    pub(crate) fn resolve_noting(&self, p: &Path) -> (Option<Target>, bool) {
        // 1. A FetchContent population.
        if let Ok(rel) = p.strip_prefix(&self.deps) {
            if let Some(Component::Normal(first)) = rel.components().next() {
                if let Some(n) = first.to_str().and_then(|s| s.strip_suffix("-src")).filter(|n| !n.is_empty()) {
                    return (Some(Target::Name(n.to_string(), RuleKind::Fetch)), false);
                }
            }
        }
        // 2. An ExternalProject source directory (the deepest).
        if let Some((_, n)) = self.ep_sources.iter().filter(|(d, _)| p.starts_with(d)).max_by_key(|(d, _)| d.components().count()) {
            return (Some(Target::Name(n.clone(), RuleKind::Fetch)), false);
        }
        // 3. `<prefix>/include` of a `<name>_DIR`: the deepest prefix, and
        //    only when exactly one package names it.
        //    A candidate prefix that is a build root is skipped and the
        //    walk continues (spec 1673 US2, Clarifications option A).
        let mut skipped = false;
        // Per package, the candidates enclosing `p`, deepest prefix first (the
        // order the walk up from its `<name>_DIR` meets them).
        let mut per_package: Enclosing<'_> = BTreeMap::new();
        for a in p.ancestors() {
            for (i, name, pos, prefix) in self.prefixes.get(a).into_iter().flatten() {
                per_package.entry(*i).or_insert_with(|| (*name, Vec::new())).1.push((*pos, prefix.as_path()));
            }
        }
        let mut best: Option<(usize, Vec<&String>)> = None;
        for (_, (name, mut candidates)) in per_package {
            candidates.sort_unstable_by_key(|(pos, _)| *pos);
            for (_, prefix) in candidates {
                if self.build_roots.contains(prefix) {
                    skipped = true;
                    continue;
                }
                let depth = prefix.components().count();
                match &mut best {
                    Some((d, ns)) if *d == depth => ns.push(name),
                    Some((d, _)) if *d > depth => {}
                    _ => best = Some((depth, vec![name])),
                }
                break;
            }
        }
        if let Some((_, names)) = best {
            return match names.as_slice() {
                [one] => (Some(Target::Name((*one).clone(), RuleKind::Search)), false),
                _ => (None, false),
            };
        }
        // 4. A git submodule (the deepest).
        let submodule = self
            .submodules
            .iter()
            .filter(|(d, _)| p.starts_with(d))
            .max_by_key(|(d, _)| d.components().count())
            .map(|(_, purl)| Target::Purl(purl.clone()));
        (submodule, skipped)
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    /// #1717 review, finding 1: the shape CMake's Ninja generator writes for
    /// MSVC on Windows. POSIX splitting removed every backslash, so `cl` was
    /// not recognised and `/I` was skipped.
    #[test]
    fn a_windows_command_keeps_its_backslashes() {
        let args = split_command_windows(r#"C:\PROGRA~1\MICROS~1\cl.exe  /nologo /TP -IC:\src\include /I"C:\dep dir\include" /Fo x.obj /c C:\src\a.cpp"#);
        assert_eq!(args[0], r"C:\PROGRA~1\MICROS~1\cl.exe");
        assert_eq!(include_dirs(&args), [r"C:\src\include", r"C:\dep dir\include"]);
    }

    /// Spec 1673 US5 (#1734): what CMake 4.4.5 writes for a SYSTEM include on
    /// Windows (msvc-probe run 46471122942, `windows-latest`): `cl` spells it
    /// `-external:I<dir>` (followed by `-external:W0`, not an include) and
    /// clang-cl `-imsvc<dir>`, with both Ninja and NMake Makefiles. Each must
    /// give the same include directories as the plain capture.
    #[test]
    fn msvc_system_includes_read_as_the_plain_capture() {
        let dirs = captured_include_dirs;
        let plain = dirs(include_str!("testdata/msvc/cl-ninja-plain.json"));
        assert_eq!(plain.len(), 2, "{plain:?}");
        assert!(plain.iter().any(|d| d.ends_with("msvc-probe/prefix/include")), "{plain:?}");
        for (name, json) in [
            ("cl-ninja-system", include_str!("testdata/msvc/cl-ninja-system.json")),
            ("cl-nmakemakefiles-system", include_str!("testdata/msvc/cl-nmakemakefiles-system.json")),
            ("clang-cl-ninja-system", include_str!("testdata/msvc/clang-cl-ninja-system.json")),
            ("clang-cl-nmakemakefiles-system", include_str!("testdata/msvc/clang-cl-nmakemakefiles-system.json")),
        ] {
            assert_eq!(dirs(json), plain, "{name}");
        }
    }

    /// Spec 1673 US5: CMake writes no compiler launcher into the database
    /// (any generator, Windows and Linux), so `cl` is still the first argument
    /// when `CMAKE_C_COMPILER_LAUNCHER` is set.
    #[test]
    fn a_launcher_does_not_appear_in_the_captured_database() {
        let json = include_str!("testdata/msvc/cl-ninja-launcher.json");
        assert!(!json.contains("launch.cmd"), "the probe's launcher is absent");
        assert_eq!(captured_include_dirs(json), captured_include_dirs(include_str!("testdata/msvc/cl-ninja-plain.json")));
    }

    /// A captured database's include directories, from the repository-relative
    /// part on: each capture's unit directory differs, and on a POSIX host a
    /// `D:\` path is joined to it rather than taken as absolute.
    fn captured_include_dirs(json: &str) -> Vec<String> {
        let u = units(json).unwrap();
        u[0].includes
            .iter()
            .map(|i| i.to_string_lossy().replace('\\', "/").to_lowercase())
            .map(|i| i.rsplit_once("/waybill/waybill/").map(|(_, r)| r.to_string()).unwrap_or(i))
            .collect()
    }

    /// `CommandLineToArgvW`'s backslash-before-quote rules.
    #[test]
    fn windows_backslashes_before_a_quote() {
        assert_eq!(split_command_windows(r#"a\\"b c"\" d"#), [r#"a\b c""#, "d"]);
        assert_eq!(split_command_windows(r#"x\\\"y"#), [r#"x\"y"#]);
        assert_eq!(split_command_windows(r"\\server\share\x"), [r"\\server\share\x"]);
    }

    #[test]
    fn a_drive_letter_directory_selects_windows_rules() {
        assert!(is_windows_dir(Path::new(r"C:\b")));
        assert!(is_windows_dir(Path::new("d:/b")));
        assert!(!is_windows_dir(Path::new("/home/b")));
        assert!(!is_windows_dir(Path::new("C")));
        let json = r#"[{"directory":"C:\\b","command":"C:\\PROGRA~1\\cl.exe /IC:\\dep\\include /c a.cpp","file":"a.cpp"}]"#;
        let u = units(json).unwrap();
        assert!(u[0].includes.iter().any(|i| i.to_string_lossy().contains(r"C:\dep\include")), "{:?}", u[0].includes);
    }

    use super::*;

    /// The probe's `fetch` database (measurements/probe-results.md), at /b.
    const PROBE: &str = r#"[
{"directory": "/b", "command": "/usr/bin/c++ -I/b/_deps/hdronly-src/include -I/b/_deps/urldep-src -o CMakeFiles/app.dir/main.cpp.o -c /s/main.cpp", "file": "/s/main.cpp"},
{"directory": "/b", "command": "/usr/bin/c++ -I/b/_deps/urldep-src -o x.o -c /b/_deps/urldep-src/urldep.cpp", "file": "/b/_deps/urldep-src/urldep.cpp"}
]"#;

    #[test]
    fn the_probe_database() {
        let u = units(PROBE).unwrap();
        assert_eq!(u.len(), 2);
        assert_eq!(u[0].file, PathBuf::from("/s/main.cpp"));
        assert_eq!(
            include_dirs_of(&u).into_iter().collect::<Vec<_>>(),
            [PathBuf::from("/b/_deps/hdronly-src/include"), PathBuf::from("/b/_deps/urldep-src")]
        );
    }

    #[test]
    fn every_flag_form_and_both_entry_forms() {
        let json = r#"[
{"directory": "/b/sub", "arguments": ["c++", "-I", "rel/inc", "-isystem", "/sys", "-iquote/q", "-idirafter", "/late", "-Iquoted dir", "-c", "x.cpp"], "file": "x.cpp"},
{"directory": "/b", "command": "c++ \"-I/with space\" -I'/single q' -I/esc\\ aped -I../up -c y.cpp", "file": "y.cpp"},
{"directory": "C:/b", "command": "cl.exe /IC:/inc /I C:/inc2 -IC:/inc3 /c z.cpp", "file": "z.cpp"},
{"directory": "/b", "command": "c++ /Include/not/a/flag.cpp -c w.cpp", "file": "w.cpp"}
]"#;
        let u = units(json).unwrap();
        let s = |v: &Vec<PathBuf>| v.iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect::<Vec<_>>();
        assert_eq!(s(&u[0].includes), ["/b/sub/rel/inc", "/sys", "/q", "/late", "/b/sub/quoted dir"]);
        assert_eq!(u[0].file, PathBuf::from("/b/sub/x.cpp"));
        assert_eq!(s(&u[1].includes), ["/with space", "/single q", "/esc aped", "/up"]);
        assert_eq!(u[2].includes.len(), 3, "cl: /I, /I <dir>, -I: {:?}", u[2].includes);
        assert!(u[3].includes.is_empty(), "/I is a flag only for cl: {:?}", u[3].includes);
    }

    #[test]
    fn empty_is_absent_and_garbage_is_malformed() {
        assert_eq!(units("").unwrap(), Vec::new());
        assert_eq!(units("  \n").unwrap(), Vec::new());
        assert_eq!(units("[{\"directory\": ").unwrap_err(), Malformed);
        assert_eq!(units("{}").unwrap_err(), Malformed);
    }

    #[test]
    fn resolution_rules_in_order() {
        let ep = BTreeMap::from([(PathBuf::from("/b/ep-prefix/src/ep"), "ep".to_string())]);
        let pkgs = BTreeMap::from([
            ("hdronly".to_string(), PathBuf::from("/p/lib/cmake/hdronly")),
            ("a".to_string(), PathBuf::from("/shared/lib/cmake/a")),
            ("b".to_string(), PathBuf::from("/shared/lib/cmake/b")),
        ]);
        let subs = BTreeMap::from([(PathBuf::from("/s/vendor/x"), "pkg:github/o/x@1".to_string())]);
        let roots = BTreeSet::new();
        let r = Resolver::new(PathBuf::from("/b/_deps"), &ep, &pkgs, &subs, &roots);
        let fetch = |n: &str| Some(Target::Name(n.to_string(), RuleKind::Fetch));
        let search = |n: &str| Some(Target::Name(n.to_string(), RuleKind::Search));
        assert_eq!(r.resolve(Path::new("/b/_deps/hdronly-src/include")), fetch("hdronly"));
        assert_eq!(r.resolve(Path::new("/b/_deps/x-build")), None);
        assert_eq!(r.resolve(Path::new("/b/ep-prefix/src/ep/include")), fetch("ep"));
        assert_eq!(r.resolve(Path::new("/p/include")), search("hdronly"));
        assert_eq!(r.resolve(Path::new("/p/include/hdronly")), search("hdronly"));
        assert_eq!(r.resolve(Path::new("/shared/include")), None, "two packages share the prefix");
        assert_eq!(r.resolve(Path::new("/s/vendor/x/include")), Some(Target::Purl("pkg:github/o/x@1".into())));
        assert_eq!(r.resolve(Path::new("/usr/include")), None);
    }

    /// Spec 1673 US2 (#1734, Clarifications option A): a prefix that is a
    /// build root is skipped, a dedicated directory beneath one is not, and a
    /// sub-build's own build directory is a build root too.
    #[test]
    fn a_build_root_is_never_an_install_prefix() {
        let (ep, subs) = (BTreeMap::new(), BTreeMap::new());
        let pkgs = BTreeMap::from([
            ("sub".to_string(), PathBuf::from("/b/lib/cmake/Sub")),
            ("staged".to_string(), PathBuf::from("/b/stage/staged/lib/cmake/Staged")),
            ("inner".to_string(), PathBuf::from("/b/ext/sub-build/lib/cmake/Inner")),
        ]);
        let roots = BTreeSet::from([PathBuf::from("/b"), PathBuf::from("/b/ext/sub-build")]);
        let r = Resolver::new(PathBuf::from("/b/_deps"), &ep, &pkgs, &subs, &roots);
        // #1734: <build>/include is the project's own, and the skip is reported.
        assert_eq!(r.resolve_noting(Path::new("/b/include/gen")), (None, true));
        // TheRock's staging prefix still resolves, with nothing skipped.
        assert_eq!(r.resolve_noting(Path::new("/b/stage/staged/include")), (Some(Target::Name("staged".into(), RuleKind::Search)), false));
        // A sub-build's own build directory is a build root (scenario 4).
        assert_eq!(r.resolve_noting(Path::new("/b/ext/sub-build/include")), (None, true));
        // Without build roots, the old behaviour: rule 3 claims <build>/include.
        let none = BTreeSet::new();
        let old = Resolver::new(PathBuf::from("/b/_deps"), &ep, &pkgs, &subs, &none);
        assert_eq!(old.resolve(Path::new("/b/include/gen")), Some(Target::Name("sub".into(), RuleKind::Search)));
    }

    /// A skipped build-root candidate does not hide another package's real
    /// prefix, and is then not reported as skipped.
    #[test]
    fn a_skipped_build_root_leaves_other_prefixes_alone() {
        let (ep, subs) = (BTreeMap::new(), BTreeMap::new());
        let pkgs = BTreeMap::from([
            ("sub".to_string(), PathBuf::from("/b/lib/cmake/Sub")),
            ("deep".to_string(), PathBuf::from("/b/include/deep/lib/cmake/Deep")),
        ]);
        let roots = BTreeSet::from([PathBuf::from("/b")]);
        let r = Resolver::new(PathBuf::from("/b/_deps"), &ep, &pkgs, &subs, &roots);
        assert_eq!(r.resolve_noting(Path::new("/b/include/deep/include")), (Some(Target::Name("deep".into(), RuleKind::Search)), false));
    }

    #[test]
    fn a_missing_directory_canonicalises_through_its_ancestors() {
        let d = tempfile::tempdir().unwrap();
        let c = canonical_lenient(&d.path().join("no/such"));
        assert_eq!(c, std::fs::canonicalize(d.path()).unwrap().join("no/such"));
    }
}
