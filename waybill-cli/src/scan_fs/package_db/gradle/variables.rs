//! Spec 1978 (#2036): a Gradle coordinate's `$x` / `${x}` resolved against
//! literal definitions, read statically (contracts/gradle-variables.md).
//!
//! Measured: an Android repository's 13 versions written as variables were
//! emitted as `@$lifecycle_version` and the like, in the purl and the CPE.
//! 12 came from Groovy locals (`def x = "…"`), one from the root's
//! `buildscript { ext.x = "…" }`. Only literal right-hand sides are read;
//! nothing is evaluated, and only files under the scan root (never the
//! host's `~/.gradle/gradle.properties`), so a document depends on the tree
//! alone. Lookup, nearest first, as Gradle 8.10.2 resolves it: the declaring
//! build file (last literal assignment), its project's `gradle.properties`,
//! the root's `gradle.properties`, the root project's build files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

/// A quoted literal with no interpolation, or a bare version-like number.
const VALUE: &str = r#"(?:"(?P<dq>[^"$\n]*)"|'(?P<sq>[^'\n]*)'|(?P<num>[0-9][A-Za-z0-9._+-]*))"#;

static DEF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r#"(?m)(?:^|[\s;{{])(?:def|val|var)\s+(?P<name>[A-Za-z_]\w*)\s*(?::\s*String\s*)?=\s*{VALUE}"#))
        .expect("def regex")
});
static EXT_DOT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r#"(?:^|[^\w.])(?:(?:rootProject|project)\.)?ext\.(?P<name>[A-Za-z_]\w*)\s*=\s*{VALUE}"#)).expect("ext regex")
});
static EXT_INDEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r#"(?:ext|extra)\s*\[\s*["'](?P<name>[A-Za-z_][\w.]*)["']\s*\]\s*=\s*{VALUE}"#)).expect("ext index regex")
});
static BY_EXTRA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"val\s+(?P<name>[A-Za-z_]\w*)\s+by\s+extra\s*\(\s*"(?P<dq>[^"$\n]*)"\s*\)"#).expect("by extra regex")
});
static EXT_BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^\w.])ext\s*\{").expect("ext block regex"));
static BLOCK_ASSIGN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r#"(?m)^\s*(?:set\s*\(\s*["'])?(?P<name>[A-Za-z_]\w*)["']?\s*[=,]\s*{VALUE}"#)).expect("block assign regex")
});
/// Spec 1981 (#2072): `name = [` opening a Groovy map literal in an `ext`
/// block.
static MAP_OPEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*(?P<name>[A-Za-z_]\w*)\s*=\s*\[").expect("map open regex"));
/// One map entry, `key: "value"` or `'key': 'value'`; the value may hold
/// `$name` references, expanded where the entry is used.
static MAP_ENTRY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:^|[\s,\[])(?:(?P<key>[A-Za-z_]\w*)|["'](?P<qkey>[A-Za-z_][\w.-]*)["'])\s*:\s*(?:"(?P<dq>[^"\n]*)"|'(?P<sq>[^'\n]*)')"#)
        .expect("map entry regex")
});
/// `$name`, `$a.b.c`, `${…}` inside a coordinate string.
static REFERENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\$\{(?P<braced>[^}]*)\}|\$(?P<bare>[A-Za-z_][\w]*(?:\.[A-Za-z_]\w*)*)").expect("reference regex"));
/// `property("x")`, `findProperty("x")`, `project.property("x")`, `extra["x"]`.
static CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^(?:(?:project|rootProject)\.)?(?:property|findProperty)\s*\(\s*["'](?P<a>[^"']+)["']\s*\)$|^(?:(?:project|rootProject)\.)?(?:extra|ext)\s*\[\s*["'](?P<b>[^"']+)["']\s*\]$"#)
        .expect("call regex")
});

fn value_of(c: &regex::Captures<'_>) -> Option<String> {
    c.name("dq").or_else(|| c.name("sq")).or_else(|| c.name("num")).map(|m| m.as_str().to_string())
}

/// Literal definitions in one build file, the last assignment winning.
pub(crate) fn definitions(content: &str) -> HashMap<String, String> {
    let stripped = strip_comments(content);
    let content = stripped.as_str();
    // Every assignment, with its byte offset, so the last one wins.
    let mut found: Vec<(usize, String, String)> = Vec::new();
    for re in [&*DEF, &*EXT_DOT, &*EXT_INDEX, &*BY_EXTRA] {
        for c in re.captures_iter(content) {
            if let (Some(name), Some(v)) = (c.name("name"), value_of(&c)) {
                found.push((name.start(), name.as_str().to_string(), v));
            }
        }
    }
    for m in EXT_BLOCK.find_iter(content) {
        let body = balanced_body(&content[m.end()..]);
        for c in BLOCK_ASSIGN.captures_iter(body) {
            if let (Some(name), Some(v)) = (c.name("name"), value_of(&c)) {
                found.push((m.end() + name.start(), name.as_str().to_string(), v));
            }
        }
        // Spec 1981 (#2072): a map literal, `boot = [starterWeb: "g:a:$v"]`,
        // gives one definition per entry, `boot.starterWeb`.
        for open in MAP_OPEN.captures_iter(body) {
            let (Some(name), Some(whole)) = (open.name("name"), open.get(0)) else { continue };
            let entries = balanced_brackets(&body[whole.end()..]);
            for e in MAP_ENTRY.captures_iter(entries) {
                let key = e.name("key").or_else(|| e.name("qkey"));
                let value = e.name("dq").or_else(|| e.name("sq"));
                if let (Some(key), Some(value)) = (key, value) {
                    found.push((
                        m.end() + whole.end() + key.start(),
                        format!("{}.{}", name.as_str(), key.as_str()),
                        value.as_str().to_string(),
                    ));
                }
            }
        }
    }
    found.sort_by_key(|(at, _, _)| *at);
    found.into_iter().map(|(_, n, v)| (n, v)).collect()
}

/// `content` without `//` and `/* */` comments, quotes respected (a URL's
/// `//` inside a string is kept).
fn strip_comments(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut chars = content.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"' | '\'', _) => {
                quote = Some(c);
                out.push(c);
            }
            ('/', Some('/')) => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                    }
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Spec 1981: the text up to the `]` closing a map literal whose `[` was
/// just read, quotes respected.
fn balanced_brackets(after: &str) -> &str {
    let mut depth = 1usize;
    let mut quote: Option<char> = None;
    for (i, ch) in after.char_indices() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, '[') => depth += 1,
            (None, ']') => {
                depth -= 1;
                if depth == 0 {
                    return &after[..i];
                }
            }
            _ => {}
        }
    }
    after
}

/// The text up to the `}` closing a block whose `{` was just read.
pub(crate) fn balanced_body(after_brace: &str) -> &str {
    let mut depth = 1usize;
    for (i, ch) in after_brace.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &after_brace[..i];
                }
            }
            _ => {}
        }
    }
    after_brace
}

/// `key=value`, `key: value` and `key value` lines of a properties file.
pub(crate) fn properties(content: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let split = line.find(['=', ':']).or_else(|| line.find(char::is_whitespace));
        if let Some(at) = split {
            let (k, v) = (line[..at].trim(), line[at + 1..].trim());
            if !k.is_empty() {
                out.insert(k.to_string(), v.to_string());
            }
        }
    }
    out
}

/// What one build file's coordinates may refer to, nearest first.
#[derive(Debug, Default)]
pub(crate) struct Scope {
    layers: Vec<HashMap<String, String>>,
}

impl Scope {
    /// The scope of `build_file`: its own definitions, its project's
    /// `gradle.properties`, then the root project's `gradle.properties` and
    /// build files (the root is the nearest directory at or above holding
    /// `settings.gradle[.kts]`, within `scan_root`).
    pub(crate) fn for_build_file(build_file: &Path, scan_root: &Path) -> Scope {
        let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
        let project = build_file.parent().unwrap_or(scan_root);
        let mut layers = vec![definitions(&read(build_file)), properties(&read(&project.join("gradle.properties")))];
        if let Some(root) = root_project(project, scan_root) {
            if root != project {
                // Gradle sets the root's `gradle.properties` on every
                // project, so in a subproject it comes before the root build
                // file's `ext` (measured on Gradle 8.10.2,
                // `measurements/gradle_order_probe.sh`). In the root project
                // itself its own `ext` wins, as the first layer gives.
                layers.push(properties(&read(&root.join("gradle.properties"))));
                let mut root_defs = HashMap::new();
                for f in ["build.gradle", "build.gradle.kts"] {
                    root_defs.extend(definitions(&read(&root.join(f))));
                }
                layers.push(root_defs);
            }
        }
        Scope { layers }
    }

    #[cfg(test)]
    fn of(layers: Vec<HashMap<String, String>>) -> Scope {
        Scope { layers }
    }

    fn lookup(&self, name: &str) -> Option<&str> {
        self.layers.iter().find_map(|l| l.get(name)).map(String::as_str)
    }

    /// Spec 1981 (#2072): the string a map reference names, `boot.web`,
    /// `boot['web']`, `boot["web"]` or `rootProject.ext.boot.web`, through
    /// the same layers as a variable. `None` when `r` is no map reference or
    /// no map defines that entry.
    pub(crate) fn map_entry(&self, r: &str) -> Option<&str> {
        let r = ["rootProject.ext.", "project.ext.", "rootProject.", "project.", "ext."]
            .iter()
            .find_map(|p| r.strip_prefix(p))
            .unwrap_or(r);
        let (map, key) = match r.split_once('[') {
            Some((map, rest)) => {
                let key = rest.strip_suffix(']')?.trim();
                let key = key.strip_prefix(['"', '\'']).and_then(|k| k.strip_suffix(['"', '\''])).unwrap_or(key);
                (map, key)
            }
            None => r.split_once('.')?,
        };
        let ident = |s: &str| {
            s.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
        };
        if !ident(map) || !ident(key) || map.contains('.') {
            return None;
        }
        self.lookup(&format!("{map}.{key}"))
    }

    /// `s` with every reference replaced, or the first variable no literal
    /// defines.
    pub(crate) fn expand(&self, s: &str) -> Result<String, String> {
        if !s.contains('$') {
            return Ok(s.to_string());
        }
        let mut out = String::new();
        let mut last = 0;
        for c in REFERENCE.captures_iter(s) {
            let whole = c.get(0).map(|m| m.range()).unwrap_or(0..0);
            out.push_str(&s[last..whole.start]);
            let name = match (c.name("braced"), c.name("bare")) {
                (Some(b), _) => referenced_name(b.as_str().trim()),
                (_, Some(b)) => referenced_name(b.as_str()),
                _ => None,
            };
            let Some(name) = name else {
                return Err(s[whole.clone()].to_string());
            };
            match self.lookup(&name) {
                Some(v) => out.push_str(v),
                None => return Err(name),
            }
            last = whole.end;
        }
        out.push_str(&s[last..]);
        Ok(out)
    }
}

/// The variable a reference names: `x`, `rootProject.x`, `rootProject.ext.x`,
/// `project.x`, `property("x")`, `extra["x"]`. `None` for anything else (an
/// expression).
fn referenced_name(r: &str) -> Option<String> {
    if let Some(c) = CALL.captures(r) {
        return c.name("a").or_else(|| c.name("b")).map(|m| m.as_str().to_string());
    }
    let r = ["rootProject.ext.", "project.ext.", "rootProject.", "project.", "ext."]
        .iter()
        .find_map(|p| r.strip_prefix(p))
        .unwrap_or(r);
    let is_ident = r.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && r.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    is_ident.then(|| r.to_string())
}

/// The root project: the nearest directory at or above `project` holding a
/// settings file, without leaving `scan_root`.
pub(crate) fn root_project(project: &Path, scan_root: &Path) -> Option<PathBuf> {
    let root = scan_root.canonicalize().ok()?;
    let mut d = project.canonicalize().ok()?;
    loop {
        if !d.starts_with(&root) {
            return None;
        }
        if d.join("settings.gradle").is_file() || d.join("settings.gradle.kts").is_file() {
            return Some(d);
        }
        if d == root {
            return None;
        }
        d = d.parent()?.to_path_buf();
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn m(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn s1978_every_definition_form() {
        let groovy = "def a = \"1.0\"\next.b = '2.0'\next { c = \"3.0\"\n  d = '4.0' }\nbuildscript { ext.e = \"5.0\" }\next[\"f\"] = \"6.0\"\nproject.ext.g = \"7.0\"\n";
        let d = definitions(groovy);
        for (k, v) in [("a", "1.0"), ("b", "2.0"), ("c", "3.0"), ("d", "4.0"), ("e", "5.0"), ("f", "6.0"), ("g", "7.0")] {
            assert_eq!(d.get(k).map(String::as_str), Some(v), "{k}: {d:?}");
        }
        let kotlin = "val h = \"8.0\"\nextra[\"i\"] = \"9.0\"\nval j by extra(\"10.0\")\n";
        let d = definitions(kotlin);
        for (k, v) in [("h", "8.0"), ("i", "9.0"), ("j", "10.0")] {
            assert_eq!(d.get(k).map(String::as_str), Some(v), "{k}: {d:?}");
        }
    }

    #[test]
    fn s1978_expressions_and_comments_are_not_definitions() {
        let d = definitions("def a = \"${other}-x\"\ndef b = computeIt()\n// def c = \"1.0\"\n");
        assert!(!d.contains_key("a") && !d.contains_key("b"), "{d:?}");
    }

    #[test]
    fn s1978_the_last_assignment_wins() {
        let d = definitions("ext.v = \"1.0\"\next.v = \"2.0\"\n");
        assert_eq!(d.get("v").map(String::as_str), Some("2.0"));
    }

    #[test]
    fn s1978_every_reference_form() {
        let s = Scope::of(vec![m(&[("x", "1.2.3")])]);
        for r in ["$x", "${x}", "${rootProject.x}", "${rootProject.ext.x}", "${project.x}", "$rootProject.ext.x", "${property(\"x\")}", "${findProperty('x')}", "${project.property(\"x\")}", "${extra[\"x\"]}"] {
            assert_eq!(s.expand(&format!("g:a:{r}")), Ok("g:a:1.2.3".to_string()), "{r}");
        }
        assert_eq!(s.expand("g:a:${y}"), Err("y".into()));
        assert_eq!(s.expand("g:a:1.0"), Ok("g:a:1.0".into()));
    }

    #[test]
    fn s1978_nearest_layer_first() {
        let s = Scope::of(vec![m(&[]), m(&[("v", "project")]), m(&[("v", "root")])]);
        assert_eq!(s.expand("$v"), Ok("project".into()));
    }

    #[test]
    fn s1978_properties_file_forms() {
        let p = properties("# c\na=1\nb: 2\nc 3\n! d=4\n");
        assert_eq!(p, m(&[("a", "1"), ("b", "2"), ("c", "3")]));
    }

    /// Spec 1981 (#2072): a map literal in `ext` defines one entry per key;
    /// references read it with a dot or an index, through the layers.
    #[test]
    fn spec1981_map_literals_define_entries() {
        let defs = definitions(
            "ext {\n  boot = [\n    starterWeb : \"g:web:$v\",\n    'starterTest': 'g:test:1.0',\n  ]\n  v2 = '9'\n}\n",
        );
        assert_eq!(defs.get("boot.starterWeb").map(String::as_str), Some("g:web:$v"));
        assert_eq!(defs.get("boot.starterTest").map(String::as_str), Some("g:test:1.0"));
        assert_eq!(defs.get("v2").map(String::as_str), Some("9"));
        let scope = Scope::of(vec![defs]);
        assert_eq!(scope.map_entry("boot.starterWeb"), Some("g:web:$v"));
        assert_eq!(scope.map_entry("boot['starterTest']"), Some("g:test:1.0"));
        assert_eq!(scope.map_entry("rootProject.ext.boot.starterWeb"), Some("g:web:$v"));
        assert_eq!(scope.map_entry("boot.missing"), None);
        assert_eq!(scope.map_entry("'g:a:1'"), None);
    }

    #[test]
    fn spec1981_a_nearer_map_entry_shadows_the_roots() {
        let own = definitions("ext { boot = [web: 'g:web:2.0'] }\n");
        let root = definitions("ext { boot = [web: 'g:web:1.0', test: 'g:test:1.0'] }\n");
        let scope = Scope::of(vec![own, root]);
        assert_eq!(scope.map_entry("boot.web"), Some("g:web:2.0"));
        assert_eq!(scope.map_entry("boot.test"), Some("g:test:1.0"));
    }

}
