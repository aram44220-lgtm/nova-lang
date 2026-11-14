//! Nova Programming Language — compiler/interpreter library.
//!
//! MVP phase: tree-walking interpreter. No LLVM backend yet
//! (the `llvm` feature flag is reserved for a later phase).
//!
//! The entry points [`check_source`] and [`run_source`] are shared by the
//! CLI and the integration tests, so both exercise the same pipeline:
//! lex, parse, static check, execute.

pub mod check;
pub mod error;
pub mod interp;
pub mod lexer;
pub mod parser;
pub mod repl;

use std::io::Write;

use error::NovaError;
use parser::Program;

/// Lexes and parses `source` into a program.
fn compile(source: &str) -> Result<Program, NovaError> {
    let tokens = lexer::tokenize(source)?;
    parser::parse(&tokens)
}

/// Parses `source` and runs the static checks, without executing it.
///
/// Returns every error found: a single lexer/parser error, or the full
/// list of static check errors (see `docs/DECISIONS.md` D23).
pub fn check_source(source: &str) -> Result<(), Vec<NovaError>> {
    let program = compile(source).map_err(|err| vec![err])?;
    let errors = check::check(&program);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Parses and executes `source` in a fresh interpreter, writing program
/// output to `out`.
///
/// The program is statically checked first; if the check fails the
/// program is not executed.
pub fn run_source(source: &str, out: &mut dyn Write) -> Result<(), Vec<NovaError>> {
    let mut interpreter = interp::Interpreter::new();
    eval_in(&mut interpreter, source, out)
}

/// Runs `source` in an existing [`interp::Interpreter`], preserving any
/// state (globals, functions) it already holds. Used by the REPL.
pub fn eval_in(
    interpreter: &mut interp::Interpreter,
    source: &str,
    out: &mut dyn Write,
) -> Result<(), Vec<NovaError>> {
    let program = compile(source).map_err(|err| vec![err])?;
    let errors = check::check(&program);
    if !errors.is_empty() {
        return Err(errors);
    }
    interpreter
        .execute(&program, out)
        .map_err(|err| vec![err])
}
