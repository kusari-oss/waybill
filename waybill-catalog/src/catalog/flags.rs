//! What the scan's other flags say about catalogers (spec 2025: moved from
//! `waybill-cli/src/scan_fs/catalog/selection.rs`, since `CatalogContext`
//! carries it; choosing the catalogers that run stays in the scanner).

use crate::walk_registry::ReaderId;
use super::Cataloger;

/// Milestone 665: what `--no-binary-scan=<MODE>` names. The command line's
/// `BinaryScanMode` (`waybill-cli/src/cli/scan_cmd.rs`), which clap parses,
/// converts into it (spec 2025: clap stays in the command line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryScanMode {
    /// `--no-binary-scan=go`.
    Go,
    /// `--no-binary-scan=all`.
    All,
}

impl BinaryScanMode {
    /// The canonical string used in `waybill:binary-scan-suppressed`
    /// annotation values AND in `--help` output AND in FR-009
    /// error messages. Kept in sync with the command line's
    /// `#[clap(name = ...)]` attributes — single source of truth per
    /// data-model.md V1.
    pub fn as_annotation_value(&self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::All => "all",
        }
    }
}

/// What the scan's other flags say about catalogers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlagState {
    /// `--no-binary-scan=go` or `=all`.
    pub go_binary_off: bool,
    /// `--no-binary-scan=all`.
    pub binary_tier_off: bool,
    /// `--no-package-db`.
    pub package_db_off: bool,
    /// `--file-inventory=off`.
    pub file_tier_off: bool,
    /// `--nix-closure`.
    pub closure_requested: bool,
    /// Spec 1961: `--cbom`.
    pub cbom_requested: bool,
}

impl FlagState {
    /// A scan given none of the flags.
    pub const DEFAULT: FlagState = FlagState {
        go_binary_off: false,
        binary_tier_off: false,
        package_db_off: false,
        file_tier_off: false,
        closure_requested: false,
        cbom_requested: false,
    };


    /// Spec 1961: with `--cbom`, the crypto cataloger runs.
    pub fn with_cbom(self, cbom_requested: bool) -> FlagState {
        FlagState { cbom_requested, ..self }
    }

    /// The flag that keeps `cataloger` out of the default set, if any.
    pub fn kept_out_by(&self, cataloger: &dyn Cataloger) -> Option<&'static str> {
        self.keeps_out(cataloger.id())
    }

    /// The same, by identifier.
    pub fn keeps_out(&self, id: ReaderId) -> Option<&'static str> {
        if id == ReaderId::NIX_CLOSURE {
            return (!self.closure_requested).then_some("the absence of --nix-closure");
        }
        // Spec 1961 (FR-016): crypto detection runs only when asked.
        if id == ReaderId::GO_CRYPTO && !self.cbom_requested {
            return Some("the absence of --cbom");
        }
        if id == ReaderId::FILE_TIER {
            return self.file_tier_off.then_some("--file-inventory=off");
        }
        // The package readers and the binary tier run only when the
        // package databases are read (`scan_fs/mod.rs`, `read_package_db`).
        if self.package_db_off {
            return Some("--no-package-db");
        }
        None
    }

    /// Spec 1956: the `--no-binary-scan` mode that removes `id` from the
    /// selection, if any. A removed cataloger is in the default set and is
    /// deselected; a selection that adds it back is refused.
    pub fn removes(&self, id: ReaderId) -> Option<&'static str> {
        let mode = if self.binary_tier_off { "--no-binary-scan=all" } else { "--no-binary-scan=go" };
        if id == ReaderId::BINARY_TIER && self.binary_tier_off {
            return Some(mode);
        }
        if id == ReaderId::GO_BINARY && self.go_binary_off {
            return Some(mode);
        }
        None
    }

    /// The flag that keeps `cataloger` out or removes it, if any: what a
    /// selection adding it contradicts.
    pub fn withholds(&self, cataloger: &dyn Cataloger) -> Option<&'static str> {
        self.kept_out_by(cataloger).or_else(|| self.removes(cataloger.id()))
    }
}
