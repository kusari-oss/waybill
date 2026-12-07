//! Spec 1703 (#1484): `waybill catalogers list` — every cataloger a scan
//! can run, with what `--catalogers` selects it by.

use std::process::ExitCode;

use clap::{Args, Subcommand};
use serde_json::{json, Value};

use crate::scan_fs::catalog::builtin::ALL_CATALOGERS;
use crate::scan_fs::catalog::selection::{FlagState, Selection};
use crate::scan_fs::catalog::{Cataloger, Phase};

#[derive(Debug, Args)]
pub struct CatalogersCommand {
    #[command(subcommand)]
    pub command: CatalogersSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum CatalogersSubcommand {
    /// List every cataloger: identifier, phase, whether a scan given no
    /// flags runs it, the tags `--catalogers` selects by, and what it reads
    /// from other catalogers.
    List(ListArgs),
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Print a JSON array instead of a table.
    #[arg(long)]
    pub json: bool,
}

pub fn execute(cmd: CatalogersCommand) -> anyhow::Result<ExitCode> {
    match cmd.command {
        CatalogersSubcommand::List(args) => {
            let rows = rows();
            let text = if args.json { serde_json::to_string_pretty(&Value::Array(rows))? } else { table(&rows) };
            println!("{text}");
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// One object per cataloger, sorted by identifier.
pub(crate) fn rows() -> Vec<Value> {
    let default = Selection::default_for(&FlagState::DEFAULT);
    let mut catalogers: Vec<&'static dyn Cataloger> = ALL_CATALOGERS.clone();
    catalogers.sort_by_key(|c| c.id());
    catalogers
        .into_iter()
        .map(|c| {
            let mut tags: Vec<String> = c.tags().iter().map(|t| t.render()).collect();
            tags.sort();
            let mut inputs: Vec<&str> = c.inputs().iter().map(|i| i.producer.as_str()).collect();
            if c.reads_claims() {
                inputs.push("claims");
            }
            inputs.dedup();
            json!({
                "id": c.id().as_str(),
                "phase": phase(c.phase()),
                "default": default.runs(c.id()),
                "tags": tags,
                "inputs": inputs,
            })
        })
        .collect()
}

fn phase(p: Phase) -> &'static str {
    match p {
        Phase::Tree => "tree",
        Phase::Resolved => "resolved",
    }
}

fn table(rows: &[Value]) -> String {
    let cells: Vec<[String; 5]> = rows
        .iter()
        .map(|r| {
            let list = |k: &str| {
                let items: Vec<&str> = r[k].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                if items.is_empty() { "-".to_string() } else { items.join(",") }
            };
            [
                r["id"].as_str().unwrap_or_default().to_string(),
                r["phase"].as_str().unwrap_or_default().to_string(),
                if r["default"].as_bool() == Some(true) { "yes" } else { "no" }.to_string(),
                list("tags"),
                list("inputs"),
            ]
        })
        .collect();
    let header = ["ID", "PHASE", "DEFAULT", "TAGS", "INPUTS"].map(str::to_string);
    let widths: Vec<usize> =
        (0..4).map(|i| cells.iter().chain([&header]).map(|c| c[i].len()).max().unwrap_or(0)).collect();
    let line = |c: &[String; 5]| {
        let mut s = String::new();
        for (i, w) in widths.iter().enumerate() {
            s.push_str(&format!("{:<w$}  ", c[i], w = *w));
        }
        s.push_str(&c[4]);
        s
    };
    std::iter::once(&header).chain(cells.iter()).map(line).collect::<Vec<_>>().join("\n")
}
