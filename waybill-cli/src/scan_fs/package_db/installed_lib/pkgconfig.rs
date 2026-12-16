//! The pkg-config `.pc` parser (spec 1531 FR-005, research R7).
//!
//! Follows pkg-config's own reading of a file:
//! - `#` starts a comment; `\#` is a literal `#`; `\` before a newline
//!   continues the line.
//! - `name=value` defines a variable; `Key: value` sets a field.
//! - `${var}` in either is expanded at the line where it appears, from the
//!   variables defined above it; `$$` is a literal `$`. An undefined
//!   variable is left as `${var}`, which makes a version unresolved — it is
//!   never guessed. Expanding at definition time cannot loop.
//! - `${pcfiledir}` is the directory holding the `.pc` file, defined before
//!   the file's own variables (spec 1714 FR-004), as pkg-config defines it.
//! - `Libs:` gives the link names (`-l`) and their directories (`-L`); see
//!   [`link_names`]. `Libs.private` is not read.

use std::collections::HashMap;
use std::path::PathBuf;

use super::SkipReason;

/// What a `.pc` file says, for this reader's purposes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PkgConfig {
    /// Spec 1969 (#2005): the `Name:` line, expanded and trimmed; `None` when
    /// absent or empty. The project's own name for the module: LibreSSL's
    /// `openssl.pc` says `LibreSSL`.
    pub(crate) name: Option<String>,
    pub(crate) version: Result<String, SkipReason>,
    pub(crate) requires: Vec<String>,
    pub(crate) requires_private: Vec<String>,
    /// Spec 1714 (FR-004): each `-l` on the `Libs:` line, with the `-L`
    /// directories before it on that line.
    pub(crate) libs: Vec<LinkName>,
}

/// One `-l<name>` and the `-L` directories that precede it on its line,
/// expanded. A directory still holding `${` (an undefined variable) is
/// dropped: it attributes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkName {
    pub(crate) dirs: Vec<PathBuf>,
    pub(crate) name: String,
}

#[cfg(test)]
pub(crate) fn parse(content: &str) -> PkgConfig {
    parse_in(content, None)
}

/// Parse a `.pc` file whose directory is `pcfiledir`.
pub(crate) fn parse_in(content: &str, pcfiledir: Option<&str>) -> PkgConfig {
    let mut vars: HashMap<String, String> = HashMap::new();
    if let Some(dir) = pcfiledir {
        vars.insert("pcfiledir".to_string(), dir.to_string());
    }
    let mut version: Option<String> = None;
    let mut name: Option<String> = None;
    let mut libs = Vec::new();
    let mut requires = Vec::new();
    let mut requires_private = Vec::new();
    for line in logical_lines(content) {
        let line = line.trim();
        let ident_len = line
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
            .unwrap_or(line.len());
        if ident_len == 0 {
            continue;
        }
        let (ident, rest) = line.split_at(ident_len);
        let rest = rest.trim_start();
        if let Some(value) = rest.strip_prefix(':') {
            let value = expand(value.trim(), &vars);
            match ident {
                "Version" => version = Some(value),
                "Name" => name = Some(value).filter(|v| !v.is_empty()),
                "Requires" => requires = module_names(&value),
                "Requires.private" => requires_private = module_names(&value),
                "Libs" => libs = link_names(&value),
                _ => {}
            }
        } else if let Some(value) = rest.strip_prefix('=') {
            let value = expand(value.trim(), &vars);
            vars.insert(ident.to_string(), value);
        }
    }
    let version = match version {
        None => Err(SkipReason::NoVersion),
        Some(v) if v.is_empty() || v.contains("${") || is_autoconf_placeholder(&v) => {
            Err(SkipReason::UnresolvedVersion)
        }
        Some(v) => Ok(v),
    };
    PkgConfig { name, version, requires, requires_private, libs }
}

/// The `-l` names of an expanded `Libs:` value, each with the `-L`
/// directories before it. Split as pkg-config splits it (`g_shell_parse_argv`):
/// whitespace separates, `'…'` and `"…"` quote, `\` escapes. `-L dir` and
/// `-l name` may be written separated; anything else is ignored.
pub(crate) fn link_names(value: &str) -> Vec<LinkName> {
    let words = shell_words(value);
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        let (flag, arg) = match w.as_str() {
            "-L" | "-l" => {
                i += 1;
                match words.get(i) {
                    Some(next) => (w.as_str(), next.clone()),
                    None => break,
                }
            }
            _ if w.starts_with("-L") => ("-L", w[2..].to_string()),
            _ if w.starts_with("-l") => ("-l", w[2..].to_string()),
            _ => {
                i += 1;
                continue;
            }
        };
        if flag == "-L" {
            if !arg.is_empty() && !arg.contains("${") {
                dirs.push(PathBuf::from(arg));
            }
        } else if !arg.is_empty() && !arg.contains("${") {
            out.push(LinkName { dirs: dirs.clone(), name: arg });
        }
        i += 1;
    }
    out
}

/// Split as a POSIX shell would, without expansion: whitespace separates
/// words, `'…'` is literal, `"…"` honours `\` before `"`, `\`, `$` and a
/// backquote, and a bare `\` escapes the next character. An unclosed quote
/// ends the value.
fn shell_words(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if in_word {
                    out.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            '\'' => {
                in_word = true;
                for q in chars.by_ref() {
                    if q == '\'' {
                        break;
                    }
                    cur.push(q);
                }
            }
            '"' => {
                in_word = true;
                while let Some(q) = chars.next() {
                    match q {
                        '"' => break,
                        '\\' => match chars.peek() {
                            Some(&n) if matches!(n, '"' | '\\' | '$' | '`') => {
                                cur.push(n);
                                chars.next();
                            }
                            _ => cur.push('\\'),
                        },
                        _ => cur.push(q),
                    }
                }
            }
            '\\' => {
                in_word = true;
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            _ => {
                in_word = true;
                cur.push(c);
            }
        }
    }
    if in_word {
        out.push(cur);
    }
    out
}

/// `@VERSION@` and similar: a configure-time placeholder that was never
/// substituted.
fn is_autoconf_placeholder(v: &str) -> bool {
    let mut parts = v.split('@');
    let _ = parts.next();
    parts.any(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        && v.matches('@').count() >= 2
}

/// Join `\`-continued lines, drop comments, and honour `\#`.
fn logical_lines(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = content.chars().peekable();
    let mut in_comment = false;
    while let Some(c) = chars.next() {
        match c {
            '\n' => {
                out.push(std::mem::take(&mut cur));
                in_comment = false;
            }
            _ if in_comment => {}
            '\r' if chars.peek() == Some(&'\n') => {}
            '\\' => match chars.peek() {
                Some('\n') => {
                    chars.next();
                }
                Some('\r') => {
                    chars.next();
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                }
                Some('#') => {
                    chars.next();
                    cur.push('#');
                }
                _ => cur.push('\\'),
            },
            '#' => in_comment = true,
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Expand `${var}` from `vars`, and `$$` to `$`. Undefined variables stay
/// as written.
fn expand(value: &str, vars: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(i) = rest.find('$') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(stripped) = after.strip_prefix('$') {
            out.push('$');
            rest = stripped;
        } else if let Some(body) = after.strip_prefix('{') {
            match body.find('}') {
                Some(end) => {
                    let name = &body[..end];
                    match vars.get(name) {
                        Some(v) => out.push_str(v),
                        None => {
                            out.push_str("${");
                            out.push_str(name);
                            out.push('}');
                        }
                    }
                    rest = &body[end + 1..];
                }
                None => {
                    out.push('$');
                    rest = after;
                }
            }
        } else {
            out.push('$');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Module names from a `Requires` value. Entries are separated by commas
/// or whitespace; a comparison operator (`=`, `!=`, `<`, `<=`, `>`, `>=`),
/// written with or without spaces, consumes the version after it.
pub(crate) fn module_names(value: &str) -> Vec<String> {
    #[derive(PartialEq)]
    enum Tok {
        Name(String),
        Op,
    }
    let is_sep = |c: char| c == ',' || c.is_whitespace();
    let is_op = |c: char| matches!(c, '<' | '>' | '=' | '!');
    let mut toks = Vec::new();
    let chars: Vec<char> = value.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if is_sep(c) {
            i += 1;
        } else if is_op(c) {
            while i < chars.len() && is_op(chars[i]) {
                i += 1;
            }
            toks.push(Tok::Op);
        } else {
            let start = i;
            while i < chars.len() && !is_sep(chars[i]) && !is_op(chars[i]) {
                i += 1;
            }
            toks.push(Tok::Name(chars[start..i].iter().collect()));
        }
    }
    let mut out = Vec::new();
    let mut skip_next = false;
    for t in toks {
        match t {
            Tok::Op => skip_next = true,
            Tok::Name(n) if skip_next => {
                let _ = n;
                skip_next = false;
            }
            Tok::Name(n) => out.push(n),
        }
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn libs_in(s: &str, dir: &str) -> Vec<(Vec<String>, String)> {
        parse_in(s, Some(dir))
            .libs
            .into_iter()
            .map(|l| (l.dirs.iter().map(|d| d.to_string_lossy().into_owned()).collect(), l.name))
            .collect()
    }

    /// Spec 1714 T014: libnl's shape, `libdir` through two variables.
    /// Spec 1969: `Name:`, expanded like the other fields, `None` when
    /// absent or empty.
    #[test]
    fn s1969_reads_the_name_line() {
        assert_eq!(parse("Name: LibreSSL-libcrypto\nVersion: 4.4.1\n").name.as_deref(), Some("LibreSSL-libcrypto"));
        assert_eq!(parse("x=LibreSSL\nName: ${x}\nVersion: 1\n").name.as_deref(), Some("LibreSSL"));
        assert_eq!(parse("Name:   OpenSSL  \nVersion: 1\n").name.as_deref(), Some("OpenSSL"));
        assert_eq!(parse("Version: 1\n").name, None);
        assert_eq!(parse("Name:\nVersion: 1\n").name, None);
    }

    #[test]
    fn s1714_libs_through_two_variables() {
        let pc = "prefix=/opt/x\nexec_prefix=${prefix}\nlibdir=${exec_prefix}/lib\nVersion: 3.12.0\nLibs: -L${libdir} -lnl-3\n";
        assert_eq!(libs_in(pc, "/r/lib/pkgconfig"), [(vec!["/opt/x/lib".to_string()], "nl-3".to_string())]);
    }

    #[test]
    fn s1714_pcfiledir_is_the_files_directory() {
        let pc = "prefix=${pcfiledir}/../..\nlibdir=${prefix}/lib\nLibs: -L${libdir} -lcap\n";
        assert_eq!(libs_in(pc, "/r/sdk/lib/pkgconfig"), [(vec!["/r/sdk/lib/pkgconfig/../../lib".to_string()], "cap".to_string())]);
        // Without a directory `${pcfiledir}` is undefined, and the directory
        // that still holds it is dropped.
        assert_eq!(parse(pc).libs, [LinkName { dirs: vec![], name: "cap".into() }]);
    }

    #[test]
    fn s1714_separated_flags_quotes_and_order() {
        let pc = "Libs: -L /a -lx -L\"/b c\" -l y -pthread -Wl,-rpath,/z\n";
        assert_eq!(
            libs_in(pc, "/r"),
            [(vec!["/a".to_string()], "x".to_string()), (vec!["/a".to_string(), "/b c".to_string()], "y".to_string())]
        );
    }

    #[test]
    fn s1714_an_undefined_variable_attributes_nothing() {
        let pc = "Libs: -L${nowhere}/lib -lx\n";
        assert_eq!(libs_in(pc, "/r"), [(Vec::<String>::new(), "x".to_string())]);
        assert!(libs_in("Libs: -l${name}\n", "/r").is_empty());
    }

    #[test]
    fn s1714_libs_private_is_not_read() {
        let pc = "Libs: -L/a -lx\nLibs.private: -L/a -lpriv\nRequires: req\n";
        assert_eq!(libs_in(pc, "/r"), [(vec!["/a".to_string()], "x".to_string())]);
    }

    #[test]
    fn s1714_shell_words() {
        assert_eq!(shell_words(r#"a 'b c' "d\"e" f\ g"#), ["a", "b c", "d\"e", "f g"]);
        assert!(shell_words("  ").is_empty());
    }

    fn version(s: &str) -> Result<String, SkipReason> {
        parse(s).version
    }

    #[test]
    fn plain_version() {
        assert_eq!(version("Name: a\nVersion: 1.2.3\n"), Ok("1.2.3".into()));
    }

    #[test]
    fn version_from_a_variable() {
        assert_eq!(version("version=2.0.1\nVersion: ${version}\n"), Ok("2.0.1".into()));
    }

    #[test]
    fn two_level_variable_chain() {
        assert_eq!(version("major=3\nfull=${major}.1\nVersion: ${full}\n"), Ok("3.1".into()));
    }

    #[test]
    fn undefined_variable_is_unresolved() {
        assert_eq!(version("Version: ${version}\n"), Err(SkipReason::UnresolvedVersion));
    }

    #[test]
    fn a_variable_used_before_its_definition_is_unresolved() {
        // pkg-config expands at the line; `version` is not yet defined.
        assert_eq!(version("Version: ${version}\nversion=1.0\n"), Err(SkipReason::UnresolvedVersion));
    }

    #[test]
    fn a_variable_cycle_is_unresolved_and_terminates() {
        assert_eq!(version("a=${b}\nb=${a}\nVersion: ${a}\n"), Err(SkipReason::UnresolvedVersion));
    }

    #[test]
    fn an_autoconf_placeholder_is_unresolved() {
        assert_eq!(version("Version: @VERSION@\n"), Err(SkipReason::UnresolvedVersion));
        assert_eq!(version("Version: @PACKAGE_VERSION@\n"), Err(SkipReason::UnresolvedVersion));
    }

    #[test]
    fn an_email_like_version_is_not_a_placeholder() {
        assert_eq!(version("Version: 1.0@a\n"), Ok("1.0@a".into()));
    }

    #[test]
    fn missing_version_is_no_version() {
        assert_eq!(version("Name: a\n"), Err(SkipReason::NoVersion));
        assert_eq!(version("Version:\n"), Err(SkipReason::UnresolvedVersion));
    }

    #[test]
    fn double_dollar_is_a_literal_dollar() {
        assert_eq!(version("Version: 1$$2\n"), Ok("1$2".into()));
    }

    #[test]
    fn comments_are_dropped_and_escaped_hash_is_kept() {
        assert_eq!(version("# Version: 9\nVersion: 1.0 # trailing\n"), Ok("1.0".into()));
        assert_eq!(version("Version: 1.0\\#2\n"), Ok("1.0#2".into()));
    }

    #[test]
    fn backslash_newline_continues_the_line() {
        assert_eq!(version("Version: 1.\\\n0\n"), Ok("1.0".into()));
        let pc = parse("Requires: a, \\\n  b\nVersion: 1\n");
        assert_eq!(pc.requires, vec!["a", "b"]);
    }

    #[test]
    fn crlf_line_endings() {
        let pc = parse("version=4.0\r\nVersion: ${version}\r\nRequires: a\r\n");
        assert_eq!(pc.version, Ok("4.0".into()));
        assert_eq!(pc.requires, vec!["a"]);
    }

    #[test]
    fn field_names_are_case_sensitive() {
        assert_eq!(version("version: 1.0\n"), Err(SkipReason::NoVersion));
    }

    #[test]
    fn requires_and_private_are_separate() {
        let pc = parse("Version: 1\nRequires: a\nRequires.private: b, c\n");
        assert_eq!(pc.requires, vec!["a"]);
        assert_eq!(pc.requires_private, vec!["b", "c"]);
    }

    // T021: the `Requires` grammar.
    #[test]
    fn requires_grammar() {
        assert_eq!(module_names("a, b"), vec!["a", "b"]);
        assert_eq!(module_names("a b"), vec!["a", "b"]);
        assert_eq!(module_names("a >= 1.0, b"), vec!["a", "b"]);
        assert_eq!(module_names("a>=1.0"), vec!["a"]);
        assert_eq!(module_names("a != 2 b < 3"), vec!["a", "b"]);
        assert_eq!(module_names("a = 1.0 b"), vec!["a", "b"]);
        assert_eq!(module_names(""), Vec::<String>::new());
        assert_eq!(module_names("a, a"), vec!["a", "a"]);
        assert_eq!(module_names("glib-2.0 >= 2.50, gobject-2.0"), vec!["glib-2.0", "gobject-2.0"]);
    }

    #[test]
    fn requires_with_variables() {
        let pc = parse("dep=waybill-fixture-c\nVersion: 1\nRequires: ${dep} >= 1.0\n");
        assert_eq!(pc.requires, vec!["waybill-fixture-c"]);
    }
}
