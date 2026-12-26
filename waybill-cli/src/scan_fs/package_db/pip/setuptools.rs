//! Spec 2012 (#2076): setuptools metadata, read without running anything.
//! `setup.cfg`'s `[metadata]` and `[options]` (D3), and the literal values of
//! `setup.py`'s `setup(...)` call (D2), merged as setuptools merges them, and
//! given to the pip reader as the PEP 621 `[project]` table it reads from
//! `pyproject.toml` (D1).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::scan_fs::catalog::losses;
use crate::scan_fs::walk_registry::ReaderId;

/// One field of setuptools metadata.
#[derive(Clone, Debug, PartialEq)]
enum Field<T> {
    Absent,
    Read(T),
    /// Present in a form not read (D2, D3).
    NotRead,
}

impl<T> Field<T> {
    fn or(self, base: Field<T>) -> Field<T> {
        match self {
            Field::Absent => base,
            other => other,
        }
    }
}

#[derive(Clone, Debug)]
struct Meta {
    name: Field<String>,
    version: Field<String>,
    install_requires: Field<Vec<String>>,
    extras_require: Field<BTreeMap<String, Vec<String>>>,
}

impl Default for Meta {
    fn default() -> Self {
        Meta { name: Field::Absent, version: Field::Absent, install_requires: Field::Absent, extras_require: Field::Absent }
    }
}

/// Spec 1979 (`passed_over.rs`): a packaging `setup.py` imports setuptools or
/// distutils; a module that happens to be named `setup.py` does not.
pub(crate) fn imports_setuptools(text: &str) -> bool {
    text.lines().map(str::trim_start).any(|l| {
        ["import setuptools", "from setuptools", "import distutils", "from distutils"]
            .iter()
            .any(|p| l.strip_prefix(p).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '.', ','])))
    })
}

fn read_text(path: &Path) -> Option<String> {
    std::fs::symlink_metadata(path).ok().filter(|m| m.is_file())?;
    std::fs::read_to_string(path).ok()
}

/// The `setup.py` in `dir`, when it is a packaging file.
fn setup_py(dir: &Path) -> Option<(PathBuf, String)> {
    let path = dir.join("setup.py");
    let text = read_text(&path)?;
    imports_setuptools(&text).then_some((path, text))
}

/// The `setup.cfg` in `dir`, when it holds `[metadata]` or `[options]` (D3).
fn setup_cfg(dir: &Path) -> Option<(PathBuf, String)> {
    let path = dir.join("setup.cfg");
    let text = read_text(&path)?;
    is_setup_cfg_manifest(&text).then_some((path, text))
}

pub(crate) fn is_setup_cfg_manifest(text: &str) -> bool {
    text.lines().map(str::trim).any(|l| {
        let l = l.to_ascii_lowercase();
        l == "[metadata]" || l == "[options]" || l == "[options.extras_require]"
    })
}

/// Whether `dir` holds a setuptools manifest this module reads.
pub(crate) fn has_manifest(dir: &Path) -> bool {
    setup_py(dir).is_some() || setup_cfg(dir).is_some()
}

// --- setup.cfg (D3) ---------------------------------------------------------

/// `section -> key -> value`, keys lowercased, continuation lines joined
/// with `\n`, full-line `#`/`;` comments removed.
fn parse_ini(text: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut section = String::new();
    let mut key: Option<String> = None;
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        let indented = raw.starts_with([' ', '\t']);
        if indented {
            if let Some(k) = &key {
                if let Some(v) = out.get_mut(&section).and_then(|s| s.get_mut(k)) {
                    v.push('\n');
                    v.push_str(trimmed);
                }
            }
            continue;
        }
        if let Some(name) = trimmed.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            section = name.trim().to_ascii_lowercase();
            key = None;
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(['=', ':']) {
            let k = k.trim().to_ascii_lowercase();
            out.entry(section.clone()).or_default().insert(k.clone(), v.trim().to_string());
            key = Some(k);
        }
    }
    out
}

/// `attr:` and `file:` say where setuptools looks; this reader does not look.
fn cfg_directive(v: &str) -> bool {
    let v = v.trim_start();
    v.starts_with("attr:") || v.starts_with("file:")
}

fn cfg_list(v: &str) -> Vec<String> {
    v.split(['\n', ';'])
        .map(|l| l.split(" #").next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

fn meta_from_cfg(text: &str) -> Meta {
    let ini = parse_ini(text);
    let get = |s: &str, k: &str| ini.get(s).and_then(|m| m.get(k)).cloned();
    let scalar = |v: Option<String>| match v {
        None => Field::Absent,
        Some(v) if cfg_directive(&v) || v.is_empty() => Field::NotRead,
        Some(v) => Field::Read(v),
    };
    let install_requires = match get("options", "install_requires") {
        None => Field::Absent,
        Some(v) if cfg_directive(&v) => Field::NotRead,
        Some(v) => Field::Read(cfg_list(&v)),
    };
    let extras_require = match ini.get("options.extras_require") {
        None => Field::Absent,
        Some(m) if m.values().any(|v| cfg_directive(v)) => Field::NotRead,
        Some(m) => Field::Read(m.iter().map(|(k, v)| (k.clone(), cfg_list(v))).collect()),
    };
    Meta { name: scalar(get("metadata", "name")), version: scalar(get("metadata", "version")), install_requires, extras_require }
}

// --- setup.py (D2) ----------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Name(String),
    /// A string literal's value; `None` for an f-string.
    Str(Option<String>),
    Op(char),
    /// Anything else (numbers, multi-character operators): never a literal.
    Other,
    Newline,
}

/// Python tokens, enough to find literals: strings (prefixes, triple quotes,
/// escapes), names, brackets, `=`, `,` and logical newlines (none inside
/// brackets). Comments are dropped.
fn tokenize(src: &str) -> Vec<Tok> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut depth = 0i32;
    while i < c.len() {
        let ch = c[i];
        if ch == '#' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '\\' && c.get(i + 1) == Some(&'\n') {
            i += 2;
            continue;
        }
        if ch == '\n' {
            if depth == 0 && out.last() != Some(&Tok::Newline) {
                out.push(Tok::Newline);
            }
            i += 1;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let start = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let word: String = c[start..i].iter().collect();
            if i < c.len() && (c[i] == '"' || c[i] == '\'') && word.len() <= 2 && word.chars().all(|p| "rRbBuUfF".contains(p)) {
                let fstring = word.contains(['f', 'F']);
                let raw = word.contains(['r', 'R']);
                let (value, next) = read_string(&c, i, raw);
                out.push(Tok::Str(if fstring { None } else { value }));
                i = next;
                continue;
            }
            out.push(Tok::Name(word));
            continue;
        }
        if ch == '"' || ch == '\'' {
            let (value, next) = read_string(&c, i, false);
            out.push(Tok::Str(value));
            i = next;
            continue;
        }
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if "()[]{},=:.".contains(ch) {
            // `==`, `+=` and friends are not `=`.
            if ch == '=' && c.get(i + 1) == Some(&'=') {
                out.push(Tok::Other);
                i += 2;
                continue;
            }
            out.push(Tok::Op(ch));
        } else if ch == '*' && c.get(i + 1) == Some(&'*') {
            out.push(Tok::Op('*'));
            i += 2;
            continue;
        } else {
            // An augmented assignment (`+=`) rebinds its name.
            if c.get(i + 1) == Some(&'=') && "+-*/|&%".contains(ch) {
                out.push(Tok::Op('+'));
                i += 2;
                continue;
            }
            out.push(Tok::Other);
        }
        i += 1;
    }
    out
}

/// The string starting at `c[i]` (a quote): its value (`None` when an escape
/// is not one of the plain ones) and the index after it.
fn read_string(c: &[char], i: usize, raw: bool) -> (Option<String>, usize) {
    let q = c[i];
    let triple = c.get(i + 1) == Some(&q) && c.get(i + 2) == Some(&q);
    let mut j = if triple { i + 3 } else { i + 1 };
    let mut s = String::new();
    let mut ok = true;
    while j < c.len() {
        if c[j] == '\\' && j + 1 < c.len() {
            if raw {
                s.push(c[j]);
                s.push(c[j + 1]);
            } else {
                match c[j + 1] {
                    'n' => s.push('\n'),
                    't' => s.push('\t'),
                    '\\' => s.push('\\'),
                    '\'' => s.push('\''),
                    '"' => s.push('"'),
                    '\n' => {}
                    _ => ok = false,
                }
            }
            j += 2;
            continue;
        }
        if triple {
            if c[j] == q && c.get(j + 1) == Some(&q) && c.get(j + 2) == Some(&q) {
                return (ok.then_some(s), j + 3);
            }
        } else if c[j] == q {
            return (ok.then_some(s), j + 1);
        } else if c[j] == '\n' {
            return (None, j);
        }
        s.push(c[j]);
        j += 1;
    }
    (None, j)
}

/// A literal value of D2's subset.
#[derive(Clone, Debug, PartialEq)]
enum Lit {
    Str(String),
    List(Vec<String>),
    Dict(BTreeMap<String, Vec<String>>),
}

/// The expression at `toks[i..]` up to a `,` or closing bracket at its own
/// depth: its literal value, if it is one, and the index after it.
fn expr(toks: &[Tok], i: usize, names: &BTreeMap<String, Option<Lit>>) -> (Option<Lit>, usize) {
    // Find the expression's extent first.
    let mut j = i;
    let mut depth = 0i32;
    while j < toks.len() {
        match &toks[j] {
            Tok::Op('(' | '[' | '{') => depth += 1,
            Tok::Op(')' | ']' | '}') if depth == 0 => break,
            Tok::Op(')' | ']' | '}') => depth -= 1,
            Tok::Op(',') if depth == 0 => break,
            Tok::Newline if depth == 0 => break,
            _ => {}
        }
        j += 1;
    }
    (literal(&toks[i..j], names), j)
}

fn strings(toks: &[Tok]) -> Option<String> {
    // Adjacent string literals concatenate.
    if toks.is_empty() {
        return None;
    }
    let mut s = String::new();
    for t in toks {
        match t {
            Tok::Str(Some(v)) => s.push_str(v),
            _ => return None,
        }
    }
    Some(s)
}

/// Split `toks` (the inside of a bracket) on its top-level commas.
fn items(toks: &[Tok]) -> Vec<&[Tok]> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (k, t) in toks.iter().enumerate() {
        match t {
            Tok::Op('(' | '[' | '{') => depth += 1,
            Tok::Op(')' | ']' | '}') => depth -= 1,
            Tok::Op(',') if depth == 0 => {
                out.push(&toks[start..k]);
                start = k + 1;
            }
            _ => {}
        }
    }
    if start < toks.len() {
        out.push(&toks[start..]);
    }
    out
}

fn literal(toks: &[Tok], names: &BTreeMap<String, Option<Lit>>) -> Option<Lit> {
    if let Some(s) = strings(toks) {
        return Some(Lit::Str(s));
    }
    match toks {
        [Tok::Name(n)] => names.get(n).cloned().flatten(),
        [Tok::Op(open), inner @ .., Tok::Op(close)] if matches!((open, close), ('[', ']') | ('(', ')')) => {
            let parts = items(inner);
            let mut v = Vec::new();
            for p in parts {
                v.push(strings(p)?);
            }
            Some(Lit::List(v))
        }
        [Tok::Op('{'), inner @ .., Tok::Op('}')] => {
            let mut m = BTreeMap::new();
            for p in items(inner) {
                let colon = p.iter().position(|t| *t == Tok::Op(':'))?;
                let key = strings(&p[..colon])?;
                let value = match literal(&p[colon + 1..], names)? {
                    Lit::Str(s) => vec![s],
                    Lit::List(l) => l,
                    Lit::Dict(_) => return None,
                };
                m.insert(key, value);
            }
            Some(Lit::Dict(m))
        }
        _ => None,
    }
}

/// Module-level names bound exactly once to a literal; a name bound more
/// than once, or by an augmented assignment, is `None`.
fn bindings(toks: &[Tok]) -> BTreeMap<String, Option<Lit>> {
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut at_line_start = true;
    let mut first: BTreeMap<String, usize> = BTreeMap::new();
    for (k, t) in toks.iter().enumerate() {
        if at_line_start {
            if let (Tok::Name(n), Some(Tok::Op('=' | '+'))) = (t, toks.get(k + 1)) {
                *count.entry(n.clone()).or_default() += 1;
                first.entry(n.clone()).or_insert(k + 2);
            }
        }
        at_line_start = *t == Tok::Newline;
    }
    let empty = BTreeMap::new();
    count
        .into_iter()
        .map(|(n, c)| {
            let v = if c == 1 { expr(toks, first[&n], &empty).0 } else { None };
            (n, v)
        })
        .collect()
}

fn meta_from_py(text: &str) -> Meta {
    let toks = tokenize(text);
    let names = bindings(&toks);
    let mut meta = Meta::default();
    // The first `setup(` or `setuptools.setup(` call.
    let Some(open) = toks.iter().enumerate().position(|(k, t)| {
        *t == Tok::Name("setup".into())
            && toks.get(k + 1) == Some(&Tok::Op('('))
            && !matches!(k.checked_sub(1).and_then(|p| toks.get(p)), Some(Tok::Name(n)) if n == "def")
    }) else {
        return meta;
    };
    let mut k = open + 2;
    let mut splat = false;
    while k < toks.len() && toks[k] != Tok::Op(')') {
        match (&toks[k], toks.get(k + 1)) {
            (Tok::Op('*'), _) => {
                splat = true;
                let (_, next) = expr(&toks, k + 1, &names);
                k = next;
            }
            (Tok::Name(kw), Some(Tok::Op('='))) => {
                let (value, next) = expr(&toks, k + 2, &names);
                match kw.as_str() {
                    "name" => meta.name = str_field(value),
                    "version" => meta.version = str_field(value),
                    "install_requires" => {
                        meta.install_requires = match value {
                            Some(Lit::List(l)) => Field::Read(l),
                            Some(Lit::Str(s)) => Field::Read(cfg_list(&s)),
                            _ => Field::NotRead,
                        }
                    }
                    "extras_require" => {
                        meta.extras_require = match value {
                            Some(Lit::Dict(d)) => Field::Read(d),
                            _ => Field::NotRead,
                        }
                    }
                    _ => {}
                }
                k = next;
            }
            _ => {
                let (_, next) = expr(&toks, k, &names);
                k = next;
            }
        }
        if toks.get(k) == Some(&Tok::Op(',')) {
            k += 1;
        }
    }
    // `**kwargs` may set any field this call does not.
    if splat {
        for f in [&mut meta.name, &mut meta.version] {
            if *f == Field::Absent {
                *f = Field::NotRead;
            }
        }
        if meta.install_requires == Field::Absent {
            meta.install_requires = Field::NotRead;
        }
        if meta.extras_require == Field::Absent {
            meta.extras_require = Field::NotRead;
        }
    }
    meta
}

fn str_field(v: Option<Lit>) -> Field<String> {
    match v {
        Some(Lit::Str(s)) if !s.is_empty() => Field::Read(s),
        _ => Field::NotRead,
    }
}

// --- the manifest (D1) ------------------------------------------------------

/// The setuptools metadata of `dir`, merged (setup.py over setup.cfg), with
/// the file each field came from; `None` when `dir` has neither file.
fn meta(dir: &Path) -> Option<(Meta, BTreeMap<&'static str, PathBuf>)> {
    let cfg = setup_cfg(dir);
    let py = setup_py(dir);
    if cfg.is_none() && py.is_none() {
        return None;
    }
    let from_cfg = cfg.as_ref().map(|(_, t)| meta_from_cfg(t)).unwrap_or_default();
    let from_py = py.as_ref().map(|(_, t)| meta_from_py(t)).unwrap_or_default();
    let mut files: BTreeMap<&'static str, PathBuf> = BTreeMap::new();
    let mut which = |field: &'static str, py_has: bool| {
        let f = if py_has { py.as_ref() } else { cfg.as_ref() };
        if let Some((p, _)) = f.or(py.as_ref()).or(cfg.as_ref()) {
            files.insert(field, p.clone());
        }
    };
    which("name", from_py.name != Field::Absent);
    which("version", from_py.version != Field::Absent);
    which("install_requires", from_py.install_requires != Field::Absent);
    which("extras_require", from_py.extras_require != Field::Absent);
    let merged = Meta {
        name: from_py.name.or(from_cfg.name),
        version: from_py.version.or(from_cfg.version),
        install_requires: from_py.install_requires.or(from_cfg.install_requires),
        extras_require: from_py.extras_require.or(from_cfg.extras_require),
    };
    Some((merged, files))
}

/// What the pip reader reads as `dir`'s manifest: the parsed table, its
/// path, and its file name for reason strings (D5). `pyproject.toml`'s own
/// bytes where it has `[project]` or `[tool.poetry]` and no setuptools file
/// fills a dynamic field; otherwise a `[project]` table built from
/// setuptools' metadata over whatever `pyproject.toml` holds.
pub(crate) fn manifest_doc(dir: &Path) -> Option<(toml::Value, PathBuf, &'static str)> {
    let pyproject_path = dir.join("pyproject.toml");
    let pyproject = std::fs::read_to_string(&pyproject_path).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok());
    let Some((meta, files)) = meta(dir) else {
        return pyproject.map(|p| (p, pyproject_path, "pyproject.toml"));
    };
    let mut doc = pyproject.clone().unwrap_or_else(|| toml::Value::Table(Default::default()));
    let has_table = doc.get("project").is_some() || doc.get("tool").and_then(|t| t.get("poetry")).is_some();
    let file_name = |p: &PathBuf| if p.file_name().is_some_and(|n| n == "setup.cfg") { "setup.cfg" } else { "setup.py" };
    let deps_file = files.get("install_requires").or(files.get("extras_require")).or(files.get("name"));
    if has_table {
        // D1: setuptools fills what `[project].dynamic` leaves to it.
        let Some(project) = doc.get_mut("project").and_then(|p| p.as_table_mut()) else {
            return pyproject.map(|p| (p, pyproject_path, "pyproject.toml"));
        };
        let dynamic: Vec<String> = project
            .get("dynamic")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let tool_dynamic = pyproject
            .as_ref()
            .and_then(|p| p.get("tool"))
            .and_then(|t| t.get("setuptools"))
            .and_then(|s| s.get("dynamic"))
            .and_then(|d| d.as_table())
            .cloned()
            .unwrap_or_default();
        let open = |field: &str| dynamic.iter().any(|d| d == field) && !tool_dynamic.contains_key(field);
        let mut filled_deps = false;
        if open("version") {
            if let Field::Read(v) = &meta.version {
                project.insert("version".into(), toml::Value::String(v.clone()));
            }
        }
        if open("dependencies") {
            if let Field::Read(l) = &meta.install_requires {
                project.insert("dependencies".into(), toml::Value::Array(l.iter().cloned().map(toml::Value::String).collect()));
                filled_deps = true;
            }
        }
        if open("optional-dependencies") {
            if let Field::Read(m) = &meta.extras_require {
                project.insert("optional-dependencies".into(), extras_value(m));
                filled_deps = true;
            }
        }
        let name = match (filled_deps, deps_file) {
            (true, Some(p)) => file_name(p),
            _ => "pyproject.toml",
        };
        let path = if name == "pyproject.toml" { pyproject_path } else { deps_file.cloned().unwrap_or(pyproject_path) };
        return Some((doc, path, name));
    }
    let mut project = toml::value::Table::new();
    if let Field::Read(n) = &meta.name {
        project.insert("name".into(), toml::Value::String(n.clone()));
    }
    match &meta.version {
        Field::Read(v) => {
            project.insert("version".into(), toml::Value::String(v.clone()));
        }
        // Spec 2010's rule: a version left to the build is `0.0.0-unknown`.
        _ => {
            project.insert("dynamic".into(), toml::Value::Array(vec![toml::Value::String("version".into())]));
        }
    }
    if let Field::Read(l) = &meta.install_requires {
        project.insert("dependencies".into(), toml::Value::Array(l.iter().cloned().map(toml::Value::String).collect()));
    }
    if let Field::Read(m) = &meta.extras_require {
        project.insert("optional-dependencies".into(), extras_value(m));
    }
    if let Some(t) = doc.as_table_mut() {
        t.insert("project".into(), toml::Value::Table(project));
    }
    let path = deps_file.cloned().or_else(|| files.values().next().cloned()).unwrap_or(pyproject_path);
    let name = file_name(&path);
    Some((doc, path, name))
}

fn extras_value(m: &BTreeMap<String, Vec<String>>) -> toml::Value {
    toml::Value::Table(
        m.iter()
            .map(|(k, v)| (k.clone(), toml::Value::Array(v.iter().cloned().map(toml::Value::String).collect())))
            .collect(),
    )
}

/// FR-004: each field of `dir`'s setuptools metadata in a form not read, as
/// C341 `form-not-read` naming the keyword, once per scan. Only the fields
/// the manifest would have used: with a `pyproject.toml` `[project]`, those
/// its `dynamic` leaves to setuptools.
pub(crate) fn record_unread(dir: &Path) {
    let Some((meta, files)) = meta(dir) else { return };
    let pyproject = std::fs::read_to_string(dir.join("pyproject.toml")).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok());
    let project = pyproject.as_ref().and_then(|p| p.get("project"));
    let poetry = pyproject.as_ref().and_then(|p| p.get("tool")).and_then(|t| t.get("poetry")).is_some();
    let used = |field: &str| match project {
        Some(p) => p.get("dynamic").and_then(|v| v.as_array()).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(field))),
        None => !poetry,
    };
    for (key, field, not_read) in [
        ("name", "name", meta.name == Field::NotRead),
        ("version", "version", meta.version == Field::NotRead),
        ("install_requires", "dependencies", meta.install_requires == Field::NotRead),
        ("extras_require", "optional-dependencies", meta.extras_require == Field::NotRead),
    ] {
        if not_read && used(field) {
            if let Some(file) = files.get(key) {
                losses::form_not_read(ReaderId::PIP, key, file);
            }
        }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn literals_and_names_bound_once() {
        let m = meta_from_py(
            "from setuptools import setup\nREQ = [\"a>=1\", 'b' \"c\"]  # note\nX = 1\nsetup(\n    name=\"pkg\",\n    version='1.0',\n    install_requires=REQ,\n    extras_require={'test': ['t'], \"docs\": \"d\"},\n)\n",
        );
        assert_eq!(m.name, Field::Read("pkg".into()));
        assert_eq!(m.version, Field::Read("1.0".into()));
        assert_eq!(m.install_requires, Field::Read(vec!["a>=1".into(), "bc".into()]));
        let Field::Read(e) = m.extras_require else { panic!() };
        assert_eq!(e["docs"], ["d"]);
    }

    #[test]
    fn computed_values_are_not_read() {
        for (src, what) in [
            ("setup(install_requires=open('r').read().split())", "a call"),
            ("R = ['a']\nR = R + ['b']\nsetup(install_requires=R)", "a name bound twice"),
            ("R = ['a']\nR += ['b']\nsetup(install_requires=R)", "an augmented assignment"),
            ("setup(install_requires=[x for x in y])", "a comprehension"),
            ("setup(install_requires=[f'a{v}'])", "an f-string"),
            ("setup(install_requires=UNBOUND)", "an unbound name"),
        ] {
            assert_eq!(meta_from_py(src).install_requires, Field::NotRead, "{what}");
        }
        let m = meta_from_py("kw = {}\nsetup(name='n', **kw)");
        assert_eq!(m.name, Field::Read("n".into()));
        assert_eq!(m.install_requires, Field::NotRead, "**kwargs may set it");
        assert_eq!(meta_from_py("def setup(x):\n    pass\n").install_requires, Field::Absent);
    }

    #[test]
    fn setup_cfg_values_and_directives() {
        let m = meta_from_cfg("[metadata]\nname = pkg\nversion = attr: pkg.__version__\n\n[options]\ninstall_requires =\n    a>=1  # why\n    # gone\n    b\n\n[options.extras_require]\ntest =\n    t\n");
        assert_eq!(m.name, Field::Read("pkg".into()));
        assert_eq!(m.version, Field::NotRead);
        assert_eq!(m.install_requires, Field::Read(vec!["a>=1".into(), "b".into()]));
        let Field::Read(e) = m.extras_require else { panic!() };
        assert_eq!(e["test"], ["t"]);
        assert!(!is_setup_cfg_manifest("[flake8]\nmax-line-length = 100\n"));
    }
}
