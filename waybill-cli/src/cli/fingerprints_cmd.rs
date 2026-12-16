//! Milestone 108's `waybill fingerprints` commands, deprecated by spec 1965
//! (#1999) for one release (design section 8). The symbol fingerprints are
//! the identity corpus's data now, so `fetch` is `waybill corpus update`,
//! and `list` and `cache-clear` point at `waybill corpus status` and the
//! identity cache. Each prints one warning.

use std::process::ExitCode;

use clap::{Args, Subcommand};

use super::corpus_cmd::{CorpusCommand, CorpusSubcommand, UpdateArgs};

#[derive(Args, Debug)]
pub struct FingerprintsCommand {
    #[command(subcommand)]
    pub command: FingerprintsSubcommand,
}

#[derive(Subcommand, Debug)]
pub enum FingerprintsSubcommand {
    /// Deprecated (spec 1965): `waybill corpus update`. The symbol
    /// fingerprints are part of the identity corpus.
    Fetch(FingerprintsFetchArgs),
    /// Deprecated (spec 1965): does nothing. The identity cache
    /// (`WAYBILL_IDENTITY_CACHE_DIR`) is a plain directory that can be
    /// removed, and `~/.cache/waybill/fingerprints/` is no longer used.
    #[command(name = "cache-clear")]
    CacheClear(FingerprintsCacheClearArgs),
    /// Deprecated (spec 1965): `waybill corpus status` reports the corpus
    /// scans use.
    List,
}

#[derive(Args, Debug)]
pub struct FingerprintsFetchArgs {
    /// The commit to take, as `waybill corpus update --rev`.
    #[arg(long = "corpus-rev", value_name = "SHA")]
    pub corpus_rev: Option<String>,
}

#[derive(Args, Debug)]
pub struct FingerprintsCacheClearArgs {
    /// Accepted and ignored.
    #[arg(long = "keep-rev", value_name = "SHA")]
    pub keep_rev: Option<String>,
}

pub fn execute(cmd: FingerprintsCommand, offline: bool) -> anyhow::Result<ExitCode> {
    match cmd.command {
        FingerprintsSubcommand::Fetch(args) => {
            tracing::warn!("`waybill fingerprints fetch` is deprecated: use `waybill corpus update`");
            super::corpus_cmd::execute(
                CorpusCommand { command: CorpusSubcommand::Update(UpdateArgs { rev: args.corpus_rev }) },
                offline,
            )
        }
        FingerprintsSubcommand::List => {
            tracing::warn!("`waybill fingerprints list` is deprecated: use `waybill corpus status`");
            Ok(ExitCode::SUCCESS)
        }
        FingerprintsSubcommand::CacheClear(_) => {
            tracing::warn!(
                "`waybill fingerprints cache-clear` is deprecated and does nothing: nothing replaces it. The identity cache is {} (WAYBILL_IDENTITY_CACHE_DIR), a plain directory that can be removed; ~/.cache/waybill/fingerprints/ is no longer used and can be deleted by hand",
                crate::scan_fs::binary::identity::cache::root().display()
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}
