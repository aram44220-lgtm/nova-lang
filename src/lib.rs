//! Nova Programming Language — compiler/interpreter library.
//!
//! MVP phase: tree-walking interpreter. No LLVM backend yet
//! (the `llvm` feature flag is reserved for a later phase).

pub mod check;
pub mod error;
pub mod interp;
pub mod lexer;
pub mod parser;
