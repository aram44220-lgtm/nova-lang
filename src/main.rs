//! Nova command-line interface.
//!
//! Commands (`run`, `check`, `repl`) are wired up in milestone M4.

use clap::{CommandFactory, Parser};

#[derive(Parser)]
#[command(name = "nova", version, about = "Nova Programming Language")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, clap::Subcommand)]
enum Command {
    /// Run a Nova program.
    Run { file: String },
    /// Check a Nova program without executing it.
    Check { file: String },
    /// Start an interactive REPL.
    Repl,
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        None => {
            Cli::command().print_help().ok();
        }
        Some(Command::Run { file }) => {
            eprintln!("not implemented yet: run {file}");
            std::process::exit(1);
        }
        Some(Command::Check { file }) => {
            eprintln!("not implemented yet: check {file}");
            std::process::exit(1);
        }
        Some(Command::Repl) => {
            eprintln!("not implemented yet: repl");
            std::process::exit(1);
        }
    }
}
