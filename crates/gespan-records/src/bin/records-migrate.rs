//! Writes the next migration of the records database, for both dialects,
//! from its models.
//!
//! `cargo run -p gespan-records --bin records-migrate -- <name> [--reset]`.
//! `--reset` regenerates the migrations from scratch; use it only before they
//! ship.
use gespan_orm::migrations;
use gespan_records::RecordsKind;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let reset = args.iter().any(|arg| arg == "--reset");
    let positional: Vec<&str> = args
        .iter()
        .filter(|arg| !arg.starts_with("--"))
        .map(String::as_str)
        .collect();
    let [name] = positional[..] else {
        println!("usage: records-migrate <name> [--reset]");
        return ExitCode::FAILURE;
    };
    match migrations::generate(RecordsKind, name, reset) {
        Ok(written) if written.is_empty() => {
            println!("The records models match the last migrations.");
            ExitCode::SUCCESS
        }
        Ok(written) => {
            for path in written {
                println!("Wrote {}", path.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("{error}");
            ExitCode::FAILURE
        }
    }
}
