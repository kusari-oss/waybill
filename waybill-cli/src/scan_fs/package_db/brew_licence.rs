//! Spec 1713 (US2, research R8): a Homebrew formula's `license` stanza, read
//! from the formula source a keg keeps (`.brew/<formula>.rb`) by pattern.
//! No Ruby is evaluated (Principle I).
//!
//! Grammar (`contracts/homebrew-licence.md`):
//!
//! ```text
//! value     := string | list_form | string "=>" "{" "with:" string "}"
//! list_form := ("any_of:" | "all_of:") "[" item ("," item)* ","? "]"
//! item      := value | "{" list_form "}" | list_form
//! ```
//!
//! Only a stanza in the formula class's body is read. One inside a block
//! (`on_macos do … end`) depends on the platform, so it is not read.

use waybill_common::types::license::SpdxExpression;

/// Why a formula's `license` stanza gave no licence (C264).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnreadFormula {
    /// A symbol, interpolation, a method call, a stanza inside a block, or
    /// anything else outside the grammar.
    UnsupportedForm,
    /// Read, but the expression it builds is not a valid SPDX expression.
    InvalidExpression,
}

impl UnreadFormula {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedForm => "unsupported-form",
            Self::InvalidExpression => "invalid-expression",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Str(String),
    Key(String),
    Open(char),
    Close(char),
    Comma,
    Arrow,
}

/// `Ok(None)`: no `license` stanza at all. `Err`: one that is not read.
pub(crate) fn formula_licence(source: &str) -> Result<Option<SpdxExpression>, UnreadFormula> {
    let lines: Vec<String> = source.lines().map(strip_comment).collect();
    let mut depth: i32 = 0;
    let mut found_elsewhere = false;
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        let is_licence = t == "license" || t.starts_with("license ") || t.starts_with("license\t");
        if is_licence {
            if depth == 1 {
                let rest: String = std::iter::once(&t["license".len()..]).chain(lines[i + 1..].iter().map(String::as_str)).collect::<Vec<_>>().join("\n");
                return parse_value_text(&rest).map(Some);
            }
            found_elsewhere = true;
        }
        depth += block_delta(t);
    }
    if found_elsewhere {
        Err(UnreadFormula::UnsupportedForm)
    } else {
        Ok(None)
    }
}

/// A line with a trailing `#` comment removed (outside strings).
fn strip_comment(line: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in line.chars() {
        match quote {
            Some(q) => {
                out.push(ch);
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
            }
            None => {
                if ch == '#' {
                    break;
                }
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                }
                out.push(ch);
            }
        }
    }
    out
}

/// How a (comment-stripped, trimmed) line changes the block depth.
fn block_delta(t: &str) -> i32 {
    let first = t.split_whitespace().next().unwrap_or("");
    let mut d = 0;
    if matches!(first, "class" | "module" | "def" | "if" | "unless" | "case" | "begin" | "while" | "until") {
        d += 1;
    }
    let last = t.split_whitespace().last().unwrap_or("");
    if last == "do" || t.contains(" do |") {
        d += 1;
    }
    if first == "end" || t == "end" {
        d -= 1;
    }
    // `def x = value` (endless) and one-line `if … then … end` are rare in
    // formulae; a trailing `end` on the same line closes what it opened.
    if first != "end" && t.ends_with(" end") {
        d -= 1;
    }
    d
}

fn tokenize(s: &str) -> Result<Vec<Tok>, UnreadFormula> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut depth = 0i32;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\r' | '\n' => i += 1,
            '"' | '\'' => {
                let q = c;
                let mut j = i + 1;
                let mut value = String::new();
                while j < chars.len() && chars[j] != q {
                    if chars[j] == '\\' && j + 1 < chars.len() {
                        value.push(chars[j + 1]);
                        j += 2;
                        continue;
                    }
                    value.push(chars[j]);
                    j += 1;
                }
                if j >= chars.len() || value.contains("#{") {
                    return Err(UnreadFormula::UnsupportedForm);
                }
                out.push(Tok::Str(value));
                i = j + 1;
            }
            '[' | '{' => {
                depth += 1;
                out.push(Tok::Open(c));
                i += 1;
            }
            ']' | '}' => {
                depth -= 1;
                out.push(Tok::Close(c));
                i += 1;
                if depth == 0 && (c == ']' || c == '}') {
                    // The value ends with its outermost bracket.
                    if !matches!(out.first(), Some(Tok::Str(_))) || c == '}' {
                        return Ok(out);
                    }
                }
            }
            ',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            '=' if chars.get(i + 1) == Some(&'>') => {
                out.push(Tok::Arrow);
                i += 2;
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut j = i;
                while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                let word: String = chars[i..j].iter().collect();
                if chars.get(j) == Some(&':') && matches!(word.as_str(), "any_of" | "all_of" | "with") {
                    out.push(Tok::Key(word));
                    i = j + 1;
                } else if depth == 0 {
                    // A bare word after the value: the stanza has ended
                    // (the next line's statement). Anything else is a form
                    // outside the grammar.
                    return Ok(out);
                } else {
                    return Err(UnreadFormula::UnsupportedForm);
                }
            }
            _ => {
                if depth == 0 && !out.is_empty() {
                    return Ok(out);
                }
                return Err(UnreadFormula::UnsupportedForm);
            }
        }
        // A plain string value ends at the end of its line unless `=>` follows.
        if depth == 0 && matches!(out.as_slice(), [Tok::Str(_)]) {
            let rest: String = chars[i..].iter().collect();
            let next = rest.trim_start_matches([' ', '\t']);
            if !next.starts_with("=>") {
                return Ok(out);
            }
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    Id(String),
    With(String, String),
    Any(Vec<Expr>),
    All(Vec<Expr>),
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.at).cloned();
        self.at += 1;
        t
    }
    fn expect(&mut self, t: Tok) -> Result<(), UnreadFormula> {
        if self.next() == Some(t) {
            Ok(())
        } else {
            Err(UnreadFormula::UnsupportedForm)
        }
    }

    fn value(&mut self) -> Result<Expr, UnreadFormula> {
        match self.peek() {
            Some(Tok::Str(_)) => {
                let Some(Tok::Str(id)) = self.next() else { return Err(UnreadFormula::UnsupportedForm) };
                if self.peek() == Some(&Tok::Arrow) {
                    self.next();
                    self.expect(Tok::Open('{'))?;
                    self.expect(Tok::Key("with".into()))?;
                    let Some(Tok::Str(exc)) = self.next() else { return Err(UnreadFormula::UnsupportedForm) };
                    self.expect(Tok::Close('}'))?;
                    return Ok(Expr::With(id, exc));
                }
                Ok(Expr::Id(id))
            }
            Some(Tok::Key(k)) if k == "any_of" || k == "all_of" => self.list_form(),
            _ => Err(UnreadFormula::UnsupportedForm),
        }
    }

    fn list_form(&mut self) -> Result<Expr, UnreadFormula> {
        let any = match self.next() {
            Some(Tok::Key(k)) if k == "any_of" => true,
            Some(Tok::Key(k)) if k == "all_of" => false,
            _ => return Err(UnreadFormula::UnsupportedForm),
        };
        self.expect(Tok::Open('['))?;
        let mut items = Vec::new();
        loop {
            if self.peek() == Some(&Tok::Close(']')) {
                self.next();
                break;
            }
            let item = if self.peek() == Some(&Tok::Open('{')) {
                self.next();
                let inner = self.list_form()?;
                self.expect(Tok::Close('}'))?;
                inner
            } else {
                self.value()?
            };
            items.push(item);
            match self.next() {
                Some(Tok::Comma) => continue,
                Some(Tok::Close(']')) => break,
                _ => return Err(UnreadFormula::UnsupportedForm),
            }
        }
        if items.is_empty() {
            return Err(UnreadFormula::UnsupportedForm);
        }
        Ok(if any { Expr::Any(items) } else { Expr::All(items) })
    }
}

fn render(e: &Expr) -> String {
    let operand = |x: &Expr| match x {
        Expr::Any(v) | Expr::All(v) if v.len() > 1 => format!("({})", render(x)),
        _ => render(x),
    };
    match e {
        Expr::Id(id) => id.clone(),
        Expr::With(id, exc) => format!("{id} WITH {exc}"),
        Expr::Any(v) => v.iter().map(operand).collect::<Vec<_>>().join(" OR "),
        Expr::All(v) => v.iter().map(operand).collect::<Vec<_>>().join(" AND "),
    }
}

fn parse_value_text(text: &str) -> Result<SpdxExpression, UnreadFormula> {
    let toks = tokenize(text)?;
    let mut p = Parser { toks, at: 0 };
    let expr = p.value()?;
    if p.at != p.toks.len() {
        return Err(UnreadFormula::UnsupportedForm);
    }
    SpdxExpression::try_canonical(&render(&expr)).map_err(|_| UnreadFormula::InvalidExpression)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn formula(body: &str) -> String {
        format!("class WaybillFixture < Formula\n  desc \"x\"\n  url \"https://example.invalid/x.tar.gz\"\n{body}\n  def install\n    bin.install \"x\"\n  end\nend\n")
    }

    fn read(body: &str) -> Result<Option<String>, UnreadFormula> {
        formula_licence(&formula(body)).map(|o| o.map(|e| e.as_str().to_string()))
    }

    #[test]
    fn every_contract_form() {
        assert_eq!(read("  license \"MIT\""), Ok(Some("MIT".into())));
        assert_eq!(read("  license any_of: [\"LGPL-3.0-or-later\", \"GPL-2.0-or-later\"]"), Ok(Some("LGPL-3.0-or-later OR GPL-2.0-or-later".into())));
        assert_eq!(read("  license all_of: [\"MIT\", \"BSD-3-Clause\"]"), Ok(Some("MIT AND BSD-3-Clause".into())));
        assert_eq!(
            read("  license all_of: [\n    { any_of: [\"GPL-2.0-or-later\", \"LGPL-3.0-or-later\"] }, # lib\n    \"BSD-2-Clause\", # tools\n    any_of: [\"CC0-1.0\", \"MIT\"], # data\n  ]"),
            Ok(Some("(GPL-2.0-or-later OR LGPL-3.0-or-later) AND BSD-2-Clause AND (CC0-1.0 OR MIT)".into()))
        );
        assert_eq!(
            read("  license \"GPL-3.0-or-later\" => { with: \"GCC-exception-3.1\" }"),
            Ok(Some("GPL-3.0-or-later WITH GCC-exception-3.1".into()))
        );
    }

    #[test]
    fn forms_not_read() {
        assert_eq!(read("  license :public_domain"), Err(UnreadFormula::UnsupportedForm));
        assert_eq!(read("  license :cannot_represent"), Err(UnreadFormula::UnsupportedForm));
        assert_eq!(read("  license \"#{name}-1.0\""), Err(UnreadFormula::UnsupportedForm));
        assert_eq!(read("  license license_for(version)"), Err(UnreadFormula::UnsupportedForm));
        assert_eq!(read("  license any_of: [\"MIT\", \"Apache-2.0\""), Err(UnreadFormula::UnsupportedForm), "unbalanced");
        assert_eq!(read("  on_macos do\n    license \"MIT\"\n  end"), Err(UnreadFormula::UnsupportedForm), "inside a block");
        assert_eq!(read("  license \"Not A ( Licence\""), Err(UnreadFormula::InvalidExpression));
    }

    /// T015: this host's installed formulae (`/opt/homebrew/Cellar`), when
    /// present. Run by hand: `cargo nextest run --run-ignored only -E
    /// 'test(host_homebrew_formulae)' --no-capture`.
    #[test]
    #[ignore]
    fn host_homebrew_formulae() {
        let Ok(formulae) = std::fs::read_dir("/opt/homebrew/Cellar") else { return };
        let (mut read, mut absent, mut unread) = (0, 0, Vec::new());
        let mut forms = std::collections::BTreeMap::<&str, usize>::new();
        for f in formulae.flatten() {
            for v in std::fs::read_dir(f.path()).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                let Ok(text) = std::fs::read_to_string(v.path().join(".brew").join(format!("{name}.rb"))) else { continue };
                read += 1;
                match formula_licence(&text) {
                    Ok(Some(e)) => {
                        let s = e.as_str();
                        let form = if s.contains(" WITH ") { "with" } else if s.contains(" OR ") || s.contains(" AND ") { "list" } else { "string" };
                        *forms.entry(form).or_default() += 1;
                    }
                    Ok(None) => absent += 1,
                    Err(why) => {
                        // The only measured reason: a symbol in the stanza
                        // (`:public_domain`), which is outside the grammar.
                        assert_eq!(why, UnreadFormula::UnsupportedForm, "{name}");
                        assert!(text.contains(":public_domain") || text.contains(":cannot_represent"), "{name}");
                        unread.push((name, why.as_str()));
                    }
                }
            }
        }
        eprintln!("S1713-HOST read={read} absent={absent} forms={forms:?} unread={unread:?}");
    }

    #[test]
    fn absent_and_comment_only() {
        assert_eq!(read(""), Ok(None));
        assert_eq!(read("  # license \"MIT\""), Ok(None));
    }
}
