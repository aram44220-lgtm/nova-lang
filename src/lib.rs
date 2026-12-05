//! Nova Programming Language — compiler/interpreter library.
//!
//! Two engines run the same language and share one copy of the runtime
//! semantics ([`value`] and [`runtime`]), so they print identical output
//! and report identical diagnostics:
//!
//! * [`interp`] — a tree-walking evaluator, kept for the REPL and as the
//!   reference implementation;
//! * [`compiler`] + [`vm`] — a bytecode compiler and a stack virtual
//!   machine, used by [`run_source`] because it executes far faster.
//!
//! No LLVM backend yet (the `llvm` feature flag is reserved for a later
//! phase). The entry points [`check_source`] and [`run_source`] are shared
//! by the CLI and the integration tests, so both exercise the same
//! pipeline: lex, parse, static check, execute.

pub mod check;
pub mod compiler;
pub mod error;
pub mod interp;
pub mod lexer;
pub mod parser;
pub mod repl;
pub mod runtime;
pub mod value;
pub mod vm;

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

/// Parses `source` and executes it on the bytecode virtual machine,
/// writing program output to `out`.
///
/// The program is statically checked first; if the check fails the
/// program is not executed.
///
/// The bytecode engine produces exactly the same output and diagnostics
/// as the tree-walking [`interp::Interpreter`] (both run on [`runtime`]),
/// but it is substantially faster because the AST is compiled once into
/// flat instructions instead of being re-walked for every step.
pub fn run_source(source: &str, out: &mut dyn Write) -> Result<(), Vec<NovaError>> {
    let program = compile(source).map_err(|err| vec![err])?;
    let errors = check::check(&program);
    if !errors.is_empty() {
        return Err(errors);
    }
    let compiled = compiler::compile(&program);
    vm::run(&compiled, out).map_err(|err| vec![err])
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
    interpreter.execute(&program, out).map_err(|err| vec![err])
}
