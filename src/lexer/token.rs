//! Token definitions for the Nova lexer.

use std::fmt;

use crate::error::Pos;

/// Lexical category of a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    // Literals and identifiers.
    Int,
    Float,
    Str,
    Ident,

    // Declarations and control flow (MVP keyword set).
    Spark,
    Core,
    Craft,
    Yield,
    When,
    Otherwise,
    Each,
    In,
    While,
    Stop,
    Next,
    Echo,

    // Boolean and logical keywords.
    True,
    False,
    And,
    Or,
    Not,

    // Type names.
    IntType,
    FloatType,
    BoolType,
    StringType,
    ListType,

    // Operators and punctuation.
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    EqEq,
    NotEq,
    Lt,
    Gt,
    Le,
    Ge,
    Assign,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Colon,

    // Structural tokens produced by the indentation logic.
    Newline,
    Indent,
    Dedent,
    Eof,
}

impl TokenKind {
    /// Maps a word to its keyword token kind, or `Ident` for a plain name.
    pub fn from_word(word: &str) -> TokenKind {
        match word {
            "spark" => TokenKind::Spark,
            "core" => TokenKind::Core,
            "craft" => TokenKind::Craft,
            "yield" => TokenKind::Yield,
            "when" => TokenKind::When,
            "otherwise" => TokenKind::Otherwise,
            "each" => TokenKind::Each,
            "in" => TokenKind::In,
            "while" => TokenKind::While,
            "stop" => TokenKind::Stop,
            "next" => TokenKind::Next,
            "echo" => TokenKind::Echo,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "not" => TokenKind::Not,
            "int" => TokenKind::IntType,
            "float" => TokenKind::FloatType,
            "bool" => TokenKind::BoolType,
            "string" => TokenKind::StringType,
            "list" => TokenKind::ListType,
            _ => TokenKind::Ident,
        }
    }

    /// Human readable name used in diagnostics.
    pub fn name(&self) -> &'static str {
        match self {
            TokenKind::Int => "integer literal",
            TokenKind::Float => "float literal",
            TokenKind::Str => "string literal",
            TokenKind::Ident => "identifier",
            TokenKind::Spark => "'spark'",
            TokenKind::Core => "'core'",
            TokenKind::Craft => "'craft'",
            TokenKind::Yield => "'yield'",
            TokenKind::When => "'when'",
            TokenKind::Otherwise => "'otherwise'",
            TokenKind::Each => "'each'",
            TokenKind::In => "'in'",
            TokenKind::While => "'while'",
            TokenKind::Stop => "'stop'",
            TokenKind::Next => "'next'",
            TokenKind::Echo => "'echo'",
            TokenKind::True => "'true'",
            TokenKind::False => "'false'",
            TokenKind::And => "'and'",
            TokenKind::Or => "'or'",
            TokenKind::Not => "'not'",
            TokenKind::IntType => "'int'",
            TokenKind::FloatType => "'float'",
            TokenKind::BoolType => "'bool'",
            TokenKind::StringType => "'string'",
            TokenKind::ListType => "'list'",
            TokenKind::Plus => "'+'",
            TokenKind::Minus => "'-'",
            TokenKind::Star => "'*'",
            TokenKind::Slash => "'/'",
            TokenKind::Percent => "'%'",
            TokenKind::EqEq => "'=='",
            TokenKind::NotEq => "'!='",
            TokenKind::Lt => "'<'",
            TokenKind::Gt => "'>'",
            TokenKind::Le => "'<='",
            TokenKind::Ge => "'>='",
            TokenKind::Assign => "'='",
            TokenKind::LParen => "'('",
            TokenKind::RParen => "')'",
            TokenKind::LBracket => "'['",
            TokenKind::RBracket => "']'",
            TokenKind::Comma => "','",
            TokenKind::Colon => "':'",
            TokenKind::Newline => "end of line",
            TokenKind::Indent => "indent",
            TokenKind::Dedent => "dedent",
            TokenKind::Eof => "end of file",
        }
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A lexed token: its category, the raw source text (empty for tokens that
/// have none) and the 1-based position of its first character.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
    pub pos: Pos,
}

impl Token {
    pub fn new(kind: TokenKind, text: impl Into<String>, pos: Pos) -> Self {
        Self {
            kind,
            text: text.into(),
            pos,
        }
    }

    /// Description used in "found ..." diagnostics, e.g. `identifier 'x'`.
    pub fn describe(&self) -> String {
        match self.kind {
            TokenKind::Ident => format!("identifier '{}'", self.text),
            other => other.name().to_string(),
        }
    }

    /// Decoded value of a `Str` token (keeps the raw text untouched).
    pub fn string_value(&self) -> String {
        decode_string(&self.text)
    }
}

/// Turns the raw text of a string literal (with quotes and escapes) into its
/// value. Escape sequences are already validated by the lexer.
pub fn decode_string(raw: &str) -> String {
    let inner = raw
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(raw);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}
