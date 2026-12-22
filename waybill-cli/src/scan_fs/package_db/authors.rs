//! Spec 1989 (research R1): a component's authors, for every reader.
//!
//! Moved from the cargo reader's host-cache module (spec 1988), where only the
//! registry read set them. A reader sets them with [`set`]; the writers read
//! them with [`manifest_authors`] and emit the formats' author fields
//! (CycloneDX `authors[]`, SPDX 2.3 `originator`, SPDX 3 `originatedBy`).

/// Spec 1988 (research R4): a component's authors, a JSON array of
/// `{"name", "email"?}`, carried to the writers, which emit them as the
/// formats' author fields (CycloneDX `authors[]`, SPDX 2.3 `originator`,
/// SPDX 3 `originatedBy`). Internal: never emitted as a property.
pub(crate) const MANIFEST_AUTHORS_KEY: &str = "waybill:manifest-authors";

/// One author: a name, and an email when one is declared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Author {
    pub(crate) name: String,
    pub(crate) email: Option<String>,
}

impl Author {
    /// `Name <email>` gives both, and npm's `Name <email> (url)` the same
    /// without the URL, which no format's component author can carry (spec
    /// 1989 research R2). A bare email, `a@x` or `<a@x>`, is both the name and
    /// the email. Anything else is a name; an empty string is nothing.
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let mut s = s.trim();
        if s.ends_with(')') {
            if let Some(open) = s.rfind('(').filter(|&i| i == 0 || s[..i].ends_with(char::is_whitespace)) {
                s = s[..open].trim_end();
            }
        }
        if s.is_empty() {
            return None;
        }
        if let Some((name, rest)) = s.strip_suffix('>').and_then(|t| t.rsplit_once('<')) {
            let (name, email) = (name.trim(), rest.trim());
            if !email.is_empty() {
                let name = if name.is_empty() { email } else { name };
                return Some(Author { name: name.to_string(), email: Some(email.to_string()) });
            }
        }
        if is_email(s) {
            return Some(Author { name: s.to_string(), email: Some(s.to_string()) });
        }
        Some(Author { name: s.to_string(), email: None })
    }

    /// From a name and an email declared apart (an npm `author` object, pip's
    /// `Author` with an `Author-email` holding one bare address). A missing
    /// name takes the email.
    pub(crate) fn from_parts(name: Option<&str>, email: Option<&str>) -> Option<Self> {
        let name = name.map(str::trim).filter(|n| !n.is_empty());
        let email = email.map(str::trim).filter(|e| !e.is_empty());
        match (name, email) {
            (Some(n), e) => Some(Author { name: n.to_string(), email: e.map(str::to_string) }),
            (None, Some(e)) => Some(Author { name: e.to_string(), email: Some(e.to_string()) }),
            (None, None) => None,
        }
    }

    pub(crate) fn to_json(&self) -> serde_json::Value {
        match &self.email {
            Some(e) => serde_json::json!({"name": self.name, "email": e}),
            None => serde_json::json!({"name": self.name}),
        }
    }
}

/// An address with no spaces and one `@` inside it.
fn is_email(s: &str) -> bool {
    !s.contains(char::is_whitespace)
        && s.matches('@').count() == 1
        && !s.starts_with('@')
        && !s.ends_with('@')
        && !s.contains("://")
}

/// Several authors in one string: split on any of `seps`, but not inside
/// double quotes (core metadata's `"Last, First" <a@x>`), each piece parsed
/// by [`Author::parse`] with its quotes removed.
pub(crate) fn parse_list(s: &str, seps: &[char]) -> Vec<Author> {
    let mut out = Vec::new();
    let mut piece = String::new();
    let mut quoted = false;
    for c in s.chars() {
        if c == '"' {
            quoted = !quoted;
            continue;
        }
        if !quoted && seps.contains(&c) {
            out.extend(Author::parse(&piece));
            piece.clear();
        } else {
            piece.push(c);
        }
    }
    out.extend(Author::parse(&piece));
    out
}

/// Give an entry its authors, in order, as [`MANIFEST_AUTHORS_KEY`] in its
/// `extra_annotations`. An empty list adds nothing.
pub(crate) fn set(annotations: &mut std::collections::BTreeMap<String, serde_json::Value>, authors: &[Author]) {
    if authors.is_empty() {
        return;
    }
    let value = serde_json::Value::Array(authors.iter().map(Author::to_json).collect());
    annotations.insert(MANIFEST_AUTHORS_KEY.to_string(), value);
}

/// The authors a component carries under [`MANIFEST_AUTHORS_KEY`], in order.
pub(crate) fn manifest_authors(annotations: &std::collections::BTreeMap<String, serde_json::Value>) -> Vec<Author> {
    annotations
        .get(MANIFEST_AUTHORS_KEY)
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let name = a.get("name")?.as_str()?.to_string();
            let email = a.get("email").and_then(|e| e.as_str()).map(str::to_string);
            Some(Author { name, email })
        })
        .collect()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1988 (research R4): `Name <email>` gives both; anything else is
    /// a name; an empty string is nothing.
    #[test]
    fn s1988_an_author_string() {
        let both = Author { name: "A B".into(), email: Some("a@b.example".into()) };
        assert_eq!(Author::parse("A B <a@b.example>"), Some(both.clone()));
        assert_eq!(Author::parse("  A B   < a@b.example >  "), Some(both));
        assert_eq!(Author::parse("bluss"), Some(Author { name: "bluss".into(), email: None }));
        // Spec 1989: a bare email is both the name and the email.
        let only = Author { name: "only@email.example".into(), email: Some("only@email.example".into()) };
        assert_eq!(Author::parse("<only@email.example>"), Some(only.clone()));
        assert_eq!(Author::parse("only@email.example"), Some(only));
        assert_eq!(Author::parse("   "), None);
        let mut ann = std::collections::BTreeMap::new();
        ann.insert(MANIFEST_AUTHORS_KEY.to_string(), serde_json::json!([{"name": "A", "email": "a@x.example"}, {"name": "B"}]));
        assert_eq!(
            manifest_authors(&ann),
            [Author { name: "A".into(), email: Some("a@x.example".into()) }, Author { name: "B".into(), email: None }]
        );
        assert!(manifest_authors(&std::collections::BTreeMap::new()).is_empty());
    }

    /// The key never reaches a document as a property.
    #[test]
    fn s1988_the_authors_key_is_internal() {
        use waybill_common::types::annotation_keys::{key_kind, KeyKind};
        assert_eq!(key_kind(MANIFEST_AUTHORS_KEY), Some(KeyKind::Internal));
    }

    /// Spec 1989 (research R1, R2): npm's `(url)` is dropped; parts declared
    /// apart; lists split outside quotes.
    #[test]
    fn s1989_author_forms() {
        let ab = |n: &str, e: Option<&str>| Author { name: n.into(), email: e.map(Into::into) };
        assert_eq!(Author::parse("Barney Rubble <b@rubble.example> (http://barnyrubble.example/)"), Some(ab("Barney Rubble", Some("b@rubble.example"))));
        assert_eq!(Author::parse("Barney Rubble (http://barnyrubble.example/)"), Some(ab("Barney Rubble", None)));
        assert_eq!(Author::parse("(http://x.example/)"), None);
        assert_eq!(Author::parse("A (B) C"), Some(ab("A (B) C", None)));
        assert_eq!(Author::parse("user@ host"), Some(ab("user@ host", None)));
        assert_eq!(Author::from_parts(Some(" A "), Some("a@x.example")), Some(ab("A", Some("a@x.example"))));
        assert_eq!(Author::from_parts(None, Some("a@x.example")), Some(ab("a@x.example", Some("a@x.example"))));
        assert_eq!(Author::from_parts(Some(""), None), None);
        assert_eq!(
            parse_list("First Author <first@x.example>, Second Author <second@x.example>", &[',']),
            [ab("First Author", Some("first@x.example")), ab("Second Author", Some("second@x.example"))]
        );
        assert_eq!(parse_list("\"Last, First\" <lf@x.example>", &[',']), [ab("Last, First", Some("lf@x.example"))]);
        assert_eq!(parse_list("A;B, C", &[',', ';']), [ab("A", None), ab("B", None), ab("C", None)]);
        assert!(parse_list(" , ", &[',']).is_empty());
    }

    #[test]
    fn s1989_set_writes_the_key_only_for_authors() {
        let mut ann = std::collections::BTreeMap::new();
        set(&mut ann, &[]);
        assert!(!ann.contains_key(MANIFEST_AUTHORS_KEY));
        set(&mut ann, &[Author { name: "A".into(), email: None }]);
        assert_eq!(ann[MANIFEST_AUTHORS_KEY], serde_json::json!([{"name": "A"}]));
    }
}
