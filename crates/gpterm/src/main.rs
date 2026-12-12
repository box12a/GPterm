//! GPterm CLI and TUI binary entry point.

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    match gpterm::run_from_env().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
