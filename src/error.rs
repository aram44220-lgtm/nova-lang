use std::fmt;
use thiserror::Error;

/// Position in source code: 1-based line and column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

impl Pos {
    pub const fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

/// Errors reported by the lexer, parser and interpreter. `pos` is 1-based.
#[derive(Debug, Error)]
#[error("{msg} at {pos}")]
pub struct NovaError {
    pub pos: Pos,
    pub msg: String,
}

impl NovaError {
    pub fn new(pos: Pos, msg: impl Into<String>) -> Self {
        Self {
            pos,
            msg: msg.into(),
        }
    }
}
