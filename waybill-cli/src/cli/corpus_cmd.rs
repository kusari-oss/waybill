//! Spec 1962 (#1667): `waybill corpus update|status`. The identity corpus
//! (the curated libraries' entries) is updated only on request: this is
//! the one command that fetches it by itself, and no scan does.

use std::process::ExitCode;

use clap::{Args, Subcommand};
use serde_json::json;

use crate::scan_fs::binary::identity::{self, short, Updated};

#[derive(Debug, Args)]
pub struct CorpusCommand {
    #[command(subcommand)]
    pub command: CorpusSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum CorpusSubcommand {
    /// Fetch the identity corpus repository's newest commit (or `--rev`),
    /// check it, and make it the data every later scan on this machine
    /// uses. Prints the old and new commits. Refused under --offline and on
    /// any failure, leaving the data in use unchanged.
    Update(UpdateArgs),
    /// The identity corpus scans use: its commit, date, origin (`embedded`
    /// or `cache`), age in days, and the cache directory. No network.
    Status(StatusArgs),
}

#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// Take this commit (full or short SHA) instead of the newest.
    #[arg(long, value_name = "COMMIT")]
    pub rev: Option<String>,
}

#[derive(Debug, Args)]
pub struct StatusArgs {
    /// Print `{commit, date, origin, age_days, cache_dir}` as JSON.
    #[arg(long)]
    pub json: bool,
}

fn dated(date: Option<&str>) -> &str {
    date.unwrap_or("date unknown")
}

pub fn execute(cmd: CorpusCommand, offline: bool) -> anyhow::Result<ExitCode> {
    let now = chrono::Utc::now();
    match cmd.command {
        CorpusSubcommand::Update(args) => {
            match identity::update(args.rev.as_deref(), offline, now).map_err(anyhow::Error::msg)? {
                Updated::Changed { old, new, date } => {
                    println!("identity corpus: {} → {} ({})", short(&old), short(&new), dated(date.as_deref()));
                }
                Updated::Current { commit, date } => {
                    println!("identity corpus: {} is current ({})", short(&commit), dated(date.as_deref()));
                }
            }
        }
        CorpusSubcommand::Status(args) => {
            let s = identity::status(now);
            if args.json {
                let j = json!({
                    "commit": s.info.commit,
                    "date": s.info.date,
                    "origin": s.info.origin.as_str(),
                    "age_days": s.age_days,
                    "cache_dir": s.cache_dir.display().to_string(),
                });
                println!("{}", serde_json::to_string_pretty(&j)?);
            } else {
                println!("commit     {}", s.info.commit);
                println!("date       {}", dated(s.info.date.as_deref()));
                println!("origin     {}", s.info.origin.as_str());
                match s.age_days {
                    Some(d) => println!("age        {d} days"),
                    None => println!("age        unknown"),
                }
                println!("cache      {}", s.cache_dir.display());
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
