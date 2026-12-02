//! What one `nix eval` invocation produced, and the domain values it needs.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use super::preflight::IfdPolicy;

/// A Nix platform double — `x86_64-linux`, `aarch64-darwin`.
///
/// A newtype rather than a `String` because it is load-bearing twice over.
/// It is the value that makes an emitted document mean something specific
/// (`hinotify` is 0.4.2 on `x86_64-linux` and 0.1.8 on `aarch64-darwin` at one
/// nixpkgs revision), and naming it explicitly is a *precondition* for
/// evaluating in pure mode at all: `builtins.currentSystem` does not exist
/// there, so an evaluation that asks Nix what platform it is on has already
/// left purity behind (research R2).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct NixSystem(String);

/// Why a string is not a usable Nix platform double.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum NixSystemParseError {
    #[error("a nix system must be `<arch>-<os>`, got {0:?}")]
    NotTwoSegments(String),
    #[error("a nix system must not have an empty segment, got {0:?}")]
    EmptySegment(String),
    #[error("a nix system must be ascii alphanumeric, `_` or `-`, got {0:?}")]
    UnexpectedCharacter(String),
}

impl NixSystem {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for NixSystem {
    type Err = NixSystemParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let owned = s.to_string();
        if !s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(NixSystemParseError::UnexpectedCharacter(owned));
        }
        // Split once from the right: `x86_64-linux` has one hyphen, but
        // `aarch64-unknown-linux-gnu`-shaped values would have more, and the
        // architecture is the part that can contain them.
        let Some((arch, os)) = s.split_once('-') else {
            return Err(NixSystemParseError::NotTwoSegments(owned));
        };
        if arch.is_empty() || os.is_empty() {
            return Err(NixSystemParseError::EmptySegment(owned));
        }
        Ok(Self(owned))
    }
}

impl fmt::Display for NixSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Proof that the import-from-derivation refusal was observed to be in effect.
///
/// Constructible only by [`crate::scan_fs::package_db::nix::eval::preflight`],
/// so a caller cannot assert the safety property by writing `true`. The
/// distinction matters because `nix` accepts an unsupported `--option` with a
/// warning and exit code 0 (research R3): *requesting* the refusal and
/// *having* it look identical from the outside, and only the pre-flight can
/// tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IfdRefusalVerified(pub(super) ());

impl IfdRefusalVerified {
    /// Mint the token. `pub(super)` so only this module tree can call it, and
    /// by convention only `preflight` does.
    pub(super) fn attest() -> Self {
        Self(())
    }
}

/// Milestone 1283 (#1283) — proof that the import-from-derivation
/// *allowance* requested by `--nix-allow-ifd` was observed to be in effect.
///
/// The counterpart of [`IfdRefusalVerified`], with the same private
/// constructor, for the same reason: an old nix accepts an unknown `--option`
/// and ignores it, so requesting the allowance is not evidence of having it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IfdAllowanceVerified(pub(super) ());

impl IfdAllowanceVerified {
    /// Mint the token. `pub(super)`, and by convention only `preflight` calls
    /// it.
    pub(super) fn attest() -> Self {
        Self(())
    }
}

/// Milestone 1283 — the import-from-derivation policy in effect, verified.
///
/// Every evaluating entry point takes this, so no evaluation can run on a
/// policy the pre-flight did not confirm. Its variants hold tokens only
/// `eval` can mint, so code outside it can hold one but not make one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IfdPolicyVerified {
    Refused(IfdRefusalVerified),
    Allowed(IfdAllowanceVerified),
}

impl IfdPolicyVerified {
    /// The policy that was verified, whose [`IfdPolicy::setting`] every
    /// evaluating argv carries.
    pub(crate) fn policy(&self) -> IfdPolicy {
        match self {
            Self::Refused(_) => IfdPolicy::Refuse,
            Self::Allowed(_) => IfdPolicy::Allow,
        }
    }

    /// A token for argv-shape tests outside `eval`, which cannot mint one.
    /// Test builds only: production code obtains it from the pre-flight.
    #[cfg(test)]
    pub(crate) fn assumed_for_test(policy: IfdPolicy) -> Self {
        match policy {
            IfdPolicy::Refuse => Self::Refused(IfdRefusalVerified::attest()),
            IfdPolicy::Allow => Self::Allowed(IfdAllowanceVerified::attest()),
        }
    }
}

/// Spec 1678 (FR-005) — which package set's compiler the same evaluation
/// also reports. Read from `flake.nix` by the caller; the name has passed
/// `is_safe_attribute_name` before it reaches an expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CompilerQuery {
    /// `pkgs.haskellPackages`.
    HaskellPackages,
    /// `pkgs.haskell.packages.<name>`, if the pinned nixpkgs defines it.
    Named(String),
}

/// What the evaluation said about the queried set's compiler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SetCompiler {
    /// `<set>.ghc.version`, as Nix reported it.
    Version(String),
    /// The pinned nixpkgs defines no such set (FR-006): an overlay's.
    Absent,
    /// The set exists and its `ghc.version` did not evaluate.
    Failed,
}

/// The evaluation's answer: per-name versions, and the compiler when one
/// was queried.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EvaluatedSet {
    pub(crate) versions: BTreeMap<String, Option<String>>,
    /// `None` when not queried, or when the output carried no answer.
    pub(crate) compiler: Option<SetCompiler>,
}

/// What one successful evaluation produced.
///
/// Holding [`IfdPolicyVerified`] by value rather than a `bool` is what makes
/// spec FR-008 enforceable at the type level: a caller cannot obtain an
/// `EvaluationOutcome` without the pre-flight having succeeded first.
#[derive(Debug, Clone)]
pub(crate) struct EvaluationOutcome {
    /// The nixpkgs revision evaluated against, 40 hex characters.
    pub(crate) revision: String,
    /// The platform the result describes.
    pub(crate) system: NixSystem,
    /// Component name to version, as Nix reported it. `None` means the
    /// attribute was absent or `tryEval` caught it — not an error, and not a
    /// version.
    pub(crate) versions: BTreeMap<String, Option<String>>,
    /// Spec 1678 — the queried set's compiler. `None`: not queried, or the
    /// evaluation returned no answer for it.
    pub(crate) compiler: Option<SetCompiler>,
}

impl EvaluationOutcome {
    /// Build an outcome, consuming the pre-flight's proof.
    ///
    /// Taking [`IfdPolicyVerified`] by value is what makes spec FR-008
    /// enforceable at the type level: there is no way to obtain an
    /// `EvaluationOutcome` without the pre-flight having succeeded, because
    /// there is no other way to mint the token. It is consumed rather than
    /// stored because holding it would add a field nothing reads — the
    /// guarantee lives in the constructor's signature, not in the struct.
    pub(crate) fn new(
        revision: String,
        system: NixSystem,
        evaluated: EvaluatedSet,
        _ifd: IfdPolicyVerified,
    ) -> Self {
        Self {
            revision,
            system,
            versions: evaluated.versions,
            compiler: evaluated.compiler,
        }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_platforms_the_research_measured() {
        for s in ["x86_64-linux", "aarch64-darwin", "aarch64-linux"] {
            assert_eq!(NixSystem::from_str(s).unwrap().as_str(), s);
        }
    }

    #[test]
    fn rejects_shapes_that_are_not_a_platform_double() {
        use NixSystemParseError::*;
        assert!(matches!(NixSystem::from_str("linux"), Err(NotTwoSegments(_))));
        assert!(matches!(NixSystem::from_str(""), Err(NotTwoSegments(_))));
        assert!(matches!(NixSystem::from_str("-linux"), Err(EmptySegment(_))));
        assert!(matches!(NixSystem::from_str("x86_64-"), Err(EmptySegment(_))));
        assert!(matches!(
            NixSystem::from_str("x86_64 linux"),
            Err(UnexpectedCharacter(_))
        ));
        // Nix expressions are code; a platform that could carry expression
        // syntax must never reach one.
        assert!(matches!(
            NixSystem::from_str("x86_64-linux\"; evil = \""),
            Err(UnexpectedCharacter(_))
        ));
    }

    #[test]
    fn architecture_may_contain_underscores_and_extra_hyphens() {
        assert!(NixSystem::from_str("x86_64-linux").is_ok());
        assert!(NixSystem::from_str("armv7l-linux").is_ok());
        // split_once takes the FIRST hyphen, so a longer triple still parses
        // with a non-empty os segment rather than being rejected outright.
        assert!(NixSystem::from_str("aarch64-unknown-linux").is_ok());
    }
}
