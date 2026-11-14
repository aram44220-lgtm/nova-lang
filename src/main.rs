//! Nova command-line interface: `run`, `check` and `repl`.

use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::{CommandFactory, Parser};

use nova_lang::error::NovaError;
use nova_lang::{check_source, repl, run_source};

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

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        None => {
            Cli::command().print_help().ok();
            ExitCode::SUCCESS
        }
        Some(Command::Run { file }) => run_file(&file),
        Some(Command::Check { file }) => check_file(&file),
        Some(Command::Repl) => run_repl(),
    }
}

/// Reads a source file, reporting a read failure like any other error.
fn read_source(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("cannot read '{path}': {err}"))
}

fn run_file(path: &str) -> ExitCode {
    let source = match read_source(path) {
        Ok(source) => source,
        Err(message) => return fail_with(&message),
    };
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let result = run_source(&source, &mut out);
    let _ = out.flush();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(errors) => {
            report(&errors);
            ExitCode::FAILURE
        }
    }
}

fn check_file(path: &str) -> ExitCode {
    let source = match read_source(path) {
        Ok(source) => source,
        Err(message) => return fail_with(&message),
    };
    match check_source(&source) {
        Ok(()) => ExitCode::SUCCESS,
        Err(errors) => {
            report(&errors);
            ExitCode::FAILURE
        }
    }
}

fn run_repl() -> ExitCode {
    match repl::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => fail_with(&message),
    }
}

/// Prints a non-Nova failure message to stderr and returns a failing code.
fn fail_with(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::FAILURE
}

/// Prints every diagnostic to stderr.
fn report(errors: &[NovaError]) {
    for err in errors {
        eprintln!("{err}");
    }
}
