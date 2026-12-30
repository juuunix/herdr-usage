mod claude;
mod codex;

use serde::{Deserialize, Serialize};
use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Deserialize, Serialize)]
struct Limit {
    used: f64,
    reset: i64,
}

#[derive(Default, Serialize)]
struct Usage {
    h: Option<Limit>,
    w: Option<Limit>,
    seen: Option<i64>,
}

#[derive(Serialize)]
struct Report {
    claude: Option<Usage>,
    codex: Option<Usage>,
}

fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("HOME is unset").into())
}

fn read_provider(provider: &str, result: Result<Option<Usage>>) -> Option<Usage> {
    match result {
        Ok(usage) => usage,
        Err(error) => {
            eprintln!("{provider}: {error}");
            None
        }
    }
}

fn run() -> Result<()> {
    match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [command] if command == "collect" => {
            let report = Report {
                claude: read_provider("Claude Code", claude::collect()),
                codex: read_provider("Codex", codex::collect()),
            };
            serde_json::to_writer(io::stdout().lock(), &report)?;
            Ok(())
        }
        [command] if command == "claude-statusline" => claude::statusline(),
        _ => Err(io::Error::other("usage: herdr-usage <collect|claude-statusline>").into()),
    }
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("herdr-usage: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
