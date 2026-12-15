//! Spec 1961 (research R5): the import paths of a Go source file, read the
//! way Go's grammar places them.
//!
//! A Go file is a package clause, then import declarations, then other
//! declarations. Only the import declarations count: the scan skips
//! comments (build constraints are comments), reads each import spec's
//! path, and stops at the first other declaration. An `import` in a comment
//! or a path in a string later in the file is never read.
//! `golang/legacy.rs::extract_go_imports` searches the whole text instead;
//! it is used for scope, where a stray match costs little.

/// The import paths of `source`, in order. Empty when `source` does not
/// start with a package clause.
pub(crate) fn imports(source: &[u8]) -> Vec<String> {
    let mut s = Scanner { b: source.strip_prefix(b"\xef\xbb\xbf").unwrap_or(source), i: 0 };
    s.trivia();
    if s.ident() != Some("package") {
        return Vec::new();
    }
    s.trivia();
    if s.ident().is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    loop {
        s.trivia();
        if s.ident() != Some("import") {
            return out;
        }
        s.trivia();
        if s.peek() == Some(b'(') {
            s.i += 1;
            loop {
                s.trivia();
                match s.peek() {
                    Some(b')') => {
                        s.i += 1;
                        break;
                    }
                    None => return out,
                    _ => match s.spec() {
                        Some(path) => out.push(path),
                        None => return out,
                    },
                }
            }
        } else {
            match s.spec() {
                Some(path) => out.push(path),
                None => return out,
            }
        }
    }
}

struct Scanner<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Scanner<'a> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    /// Skips white space, semicolons and comments.
    fn trivia(&mut self) {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\n' | b'\r' | b';') => self.i += 1,
                Some(b'/') if self.b.get(self.i + 1) == Some(&b'/') => {
                    while self.peek().is_some_and(|c| c != b'\n') {
                        self.i += 1;
                    }
                }
                Some(b'/') if self.b.get(self.i + 1) == Some(&b'*') => {
                    self.i += 2;
                    while self.i < self.b.len() && !(self.b[self.i] == b'*' && self.b.get(self.i + 1) == Some(&b'/')) {
                        self.i += 1;
                    }
                    self.i = (self.i + 2).min(self.b.len());
                }
                _ => return,
            }
        }
    }

    /// An identifier (letters, digits, `_`, and any non-ASCII byte).
    fn ident(&mut self) -> Option<&'a str> {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80) {
            self.i += 1;
        }
        if self.i == start || self.b[start].is_ascii_digit() {
            self.i = start;
            return None;
        }
        std::str::from_utf8(&self.b[start..self.i]).ok()
    }

    /// One import spec: an optional name (`.`, `_` or an identifier), then
    /// the path as a string literal.
    fn spec(&mut self) -> Option<String> {
        if self.peek() == Some(b'.') {
            self.i += 1;
        } else if self.peek().is_some_and(|c| c != b'"' && c != b'`') {
            self.ident()?;
        }
        self.trivia();
        self.string()
    }

    /// An interpreted (`"…"`) or raw (`` `…` ``) string literal.
    fn string(&mut self) -> Option<String> {
        let quote = self.peek()?;
        if quote != b'"' && quote != b'`' {
            return None;
        }
        self.i += 1;
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            if c == quote {
                return String::from_utf8(out).ok();
            }
            if c == b'\\' && quote == b'"' {
                out.push(self.peek()?);
                self.i += 1;
                continue;
            }
            if c == b'\n' && quote == b'"' {
                return None;
            }
            out.push(c);
        }
        None
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::imports;

    fn of(src: &str) -> Vec<String> {
        imports(src.as_bytes())
    }

    #[test]
    fn s1961_single_and_grouped() {
        assert_eq!(of("package main\nimport \"crypto/sha256\"\n"), ["crypto/sha256"]);
        assert_eq!(
            of("package main\n\nimport (\n\t\"fmt\"\n\t\"crypto/aes\"\n)\n\nimport \"crypto/tls\"\nfunc main() {}\n"),
            ["fmt", "crypto/aes", "crypto/tls"]
        );
        assert_eq!(of("package p; import \"crypto/md5\"; import (\"crypto/sha1\"; \"os\")"), ["crypto/md5", "crypto/sha1", "os"]);
    }

    #[test]
    fn s1961_named_dot_blank_raw_and_cgo() {
        assert_eq!(
            of("package p\nimport (\n\th \"crypto/hmac\"\n\t. \"crypto/rand\"\n\t_ \"crypto/md5\"\n\t`crypto/rc4`\n\t\"C\"\n)\n"),
            ["crypto/hmac", "crypto/rand", "crypto/md5", "crypto/rc4", "C"]
        );
        assert_eq!(of("package p\nimport x\"crypto/aes\""), ["crypto/aes"]);
    }

    #[test]
    fn s1961_comments_and_build_constraints_are_skipped() {
        let src = "//go:build linux && amd64\n// +build linux\n\n/* import \"crypto/des\" */\n// import \"crypto/des\"\npackage p // import \"crypto/des\"\n\nimport (\n\t// \"crypto/des\"\n\t\"crypto/aes\" // a comment\n\t/* \"crypto/rc4\" */ \"crypto/sha1\"\n)\n";
        assert_eq!(of(src), ["crypto/aes", "crypto/sha1"]);
    }

    #[test]
    fn s1961_nothing_after_the_first_other_declaration() {
        let src = "package p\nimport \"crypto/aes\"\nconst s = \"crypto/des\"\nvar v = `import \"crypto/md5\"`\nimport \"crypto/rc4\"\nfunc f() { _ = \"crypto/sha1\" }\n";
        assert_eq!(of(src), ["crypto/aes"]);
        assert_eq!(of("package p\nfunc main() {}\nimport \"crypto/aes\"\n"), Vec::<String>::new());
    }

    #[test]
    fn s1961_not_go() {
        assert!(of("").is_empty());
        assert!(of("import \"crypto/aes\"").is_empty(), "no package clause");
        // Mutation i5: two words before the import are not a package clause.
        assert!(of("waybill fixture\nimport \"crypto/aes\"\n").is_empty(), "no package clause");
        // Mutation i4: an escaped quote stays inside the path.
        assert_eq!(of("package p\nimport \"a\\\"b\"\nimport \"crypto/aes\"\n"), ["a\"b", "crypto/aes"]);
        assert!(of("// only a comment\n").is_empty());
        assert!(imports(b"\xff\xfe binary").is_empty());
        assert_eq!(imports(b"\xef\xbb\xbfpackage p\nimport \"crypto/aes\""), ["crypto/aes"], "a byte-order mark");
        assert_eq!(of("package p\nimport (\n\t\"crypto/aes\"\n"), ["crypto/aes"], "an unclosed group keeps what it read");
        assert_eq!(of("package p\nimport \"crypto/aes"), Vec::<String>::new(), "an unterminated path");
    }
}
