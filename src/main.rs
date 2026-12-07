//! SigmaOS-tools-databricks — notebook cell executor CLI.
//!
//! Commands:
//!   run <file>    split on `# %% [sql|python|markdown]` markers,
//!                 execute each cell through DatabricksExecutor
//!                 (variables persist across python cells), print
//!                 per-cell results
//!   cells <file>  list cells without executing

use std::io::Write;
use std::process::ExitCode;
use SigmaOS_tools_databricks::{CellKind, DatabricksExecutor, NotebookCell};

fn parse_cells(text: &str) -> Vec<(CellKind, String)> {
    let mut cells = Vec::new();
    let mut kind = CellKind::Python;
    let mut cur = String::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("# %%") {
            if !cur.trim().is_empty() || !cells.is_empty() {
                cells.push((kind.clone(), std::mem::take(&mut cur)));
            }
            kind = match rest.trim() {
                "[sql]" | "sql" => CellKind::Sql,
                "[markdown]" | "markdown" | "md" => CellKind::Markdown,
                _ => CellKind::Python,
            };
        } else {
            cur.push_str(line);
            cur.push('\n');
        }
    }
    if !cur.trim().is_empty() {
        cells.push((kind, cur));
    }
    cells
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 || (args[0] != "run" && args[0] != "cells") {
        eprintln!("usage: databricks run|cells <file>");
        return ExitCode::from(2);
    }
    let text = match std::fs::read_to_string(&args[1]) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error reading {}: {e}", args[1]);
            return ExitCode::FAILURE;
        }
    };
    let cells = parse_cells(&text);
    if cells.is_empty() {
        eprintln!("no cells found");
        return ExitCode::FAILURE;
    }
    let mut exec = DatabricksExecutor::new();
    let out = std::io::stdout();
    let mut w = out.lock();
    let mut failures = 0;
    for (i, (kind, source)) in cells.iter().enumerate() {
        let cell = NotebookCell {
            id: i as u32,
            kind: kind.clone(),
            source: source.trim_end().to_string(),
        };
        let kn = match kind {
            CellKind::Sql => "sql",
            CellKind::Python => "python",
            CellKind::Markdown => "markdown",
        };
        if args[0] == "cells" {
            writeln!(
                w,
                "cell {} [{}] {}",
                i,
                kn,
                source.lines().next().unwrap_or("").trim()
            )
            .ok();
            continue;
        }
        let r = exec.execute_cell(&cell);
        if !r.success {
            failures += 1;
        }
        writeln!(
            w,
            "cell {} [{}] success={} -> {}",
            i, kn, r.success, r.output
        )
        .ok();
    }
    if args[0] == "run" {
        writeln!(w, "cells={} failures={}", cells.len(), failures).ok();
    }
    ExitCode::SUCCESS
}
