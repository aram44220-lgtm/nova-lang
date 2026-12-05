//! Nova lexer: converts source text into tokens.
//!
//! The scanner is hand written (no parser generators, see `docs/DECISIONS.md`
//! D2). Indentation handling ([`Lexer::start_of_line`] and
//! [`Lexer::apply_indent`]) is kept separate from token scanning
//! ([`Lexer::scan`]).

mod token;

pub use token::{decode_string, Token, TokenKind};

use crate::error::{NovaError, Pos};

/// Width of one indentation level, in spaces.
const INDENT_WIDTH: usize = 4;

/// Message used for both an unterminated string and a raw newline inside one.
const UNTERMINATED: &str = "unterminated string literal";

/// Splits Nova source text into tokens.
///
/// The returned stream always ends with exactly one `Eof` token and never
/// contains `Indent`/`Dedent` tokens that are not balanced.
pub fn tokenize(src: &str) -> Result<Vec<Token>, NovaError> {
    Lexer::new(src).run()
}

/// Hand written scanner over a `Vec<char>` so that columns count Unicode
/// characters instead of bytes.
pub struct Lexer {
    chars: Vec<char>,
    i: usize,
    line: usize,
    col: usize,
    /// Stack of open indentation widths, starting with 0.
    indents: Vec<usize>,
    out: Vec<Token>,
    /// True once a real token was emitted on the current logical line.
    line_has_code: bool,
    at_line_start: bool,
}

impl Lexer {
    pub fn new(src: &str) -> Self {
        Self {
            chars: src.chars().collect(),
            i: 0,
            line: 1,
            col: 1,
            indents: vec![0],
            out: Vec::new(),
            line_has_code: false,
            at_line_start: true,
        }
    }

    /// Consumes the whole input and returns the token stream.
    pub fn run(mut self) -> Result<Vec<Token>, NovaError> {
        while self.i < self.chars.len() {
            if self.at_line_start {
                if self.start_of_line()? {
                    continue;
                }
                self.at_line_start = false;
            }
            self.scan()?;
        }
        self.finish();
        Ok(self.out)
    }

    /// Handles the beginning of a logical line: leading spaces, blank lines,
    /// comment-only lines and indentation changes.
    ///
    /// Returns `true` when the line carries no code and was skipped entirely.
    fn start_of_line(&mut self) -> Result<bool, NovaError> {
        let mut width = 0;
        while self.peek() == Some(' ') {
            width += 1;
            self.advance();
        }
        if self.peek() == Some('\t') {
            return Err(self.error_here("tab characters are not allowed, use 4 spaces"));
        }
        match self.peek() {
            None => return Ok(true),
            Some('\n') | Some('\r') => {
                self.skip_line_break();
                return Ok(true);
            }
            Some('/') if self.peek_at(1) == Some('/') => {
                self.skip_comment();
                self.skip_line_break();
                return Ok(true);
            }
            _ => {}
        }
        self.apply_indent(width)?;
        Ok(false)
    }

    /// Emits `Indent`/`Dedent` tokens for a line indented by `width` spaces.
    fn apply_indent(&mut self, width: usize) -> Result<(), NovaError> {
        if !width.is_multiple_of(INDENT_WIDTH) {
            return Err(self.error_here("indentation must be a multiple of 4 spaces"));
        }
        let top = self.indent();
        if width > top {
            if width - top != INDENT_WIDTH {
                return Err(self.error_here("a block must be indented by exactly 4 spaces"));
            }
            self.indents.push(width);
            self.emit_mark(TokenKind::Indent, self.pos());
        } else if width < top {
            while self.indent() > width {
                self.indents.pop();
                self.emit_mark(TokenKind::Dedent, self.pos());
            }
            if self.indent() != width {
                return Err(self.error_here("inconsistent dedent"));
            }
        }
        Ok(())
    }

    /// Scans one token. Panics never: any bad character becomes an error.
    fn scan(&mut self) -> Result<(), NovaError> {
        let ch = match self.peek() {
            Some(ch) => ch,
            None => return Ok(()),
        };
        let pos = self.pos();
        match ch {
            '\n' | '\r' => self.end_of_line(pos),
            ' ' => self.advance(),
            '\t' => {
                return Err(self.error_here("tab characters are not allowed, use 4 spaces"));
            }
            'a'..='z' | 'A'..='Z' | '_' => self.identifier(),
            '0'..='9' => self.number()?,
            '"' => self.string()?,
            '/' if self.peek_at(1) == Some('/') => {
                self.skip_comment();
                self.end_of_line(pos);
            }
            '/' => self.punctuate(TokenKind::Slash, pos, 1),
            '+' => self.punctuate(TokenKind::Plus, pos, 1),
            '-' if self.peek_at(1) == Some('>') => {
                return Err(self.error_here("unexpected character '->'"));
            }
            '-' => self.punctuate(TokenKind::Minus, pos, 1),
            '*' => self.punctuate(TokenKind::Star, pos, 1),
            '%' => self.punctuate(TokenKind::Percent, pos, 1),
            '=' if self.peek_at(1) == Some('=') => self.punctuate(TokenKind::EqEq, pos, 2),
            '=' if self.peek_at(1) == Some('>') => {
                return Err(self.error_here("unexpected character '=>'"));
            }
            '=' => self.punctuate(TokenKind::Assign, pos, 1),
            '!' if self.peek_at(1) == Some('=') => self.punctuate(TokenKind::NotEq, pos, 2),
            '<' if self.peek_at(1) == Some('=') => self.punctuate(TokenKind::Le, pos, 2),
            '<' => self.punctuate(TokenKind::Lt, pos, 1),
            '>' if self.peek_at(1) == Some('=') => self.punctuate(TokenKind::Ge, pos, 2),
            '>' => self.punctuate(TokenKind::Gt, pos, 1),
            '(' => self.punctuate(TokenKind::LParen, pos, 1),
            ')' => self.punctuate(TokenKind::RParen, pos, 1),
            '[' => self.punctuate(TokenKind::LBracket, pos, 1),
            ']' => self.punctuate(TokenKind::RBracket, pos, 1),
            ',' => self.punctuate(TokenKind::Comma, pos, 1),
            ':' => self.punctuate(TokenKind::Colon, pos, 1),
            _ => return Err(self.error_here(format!("unexpected character '{ch}'"))),
        }
        Ok(())
    }

    /// Emits one `Newline` for the line that just ended, unless it was empty
    /// or contained only a comment.
    fn end_of_line(&mut self, pos: Pos) {
        self.skip_line_break();
        if self.line_has_code {
            self.emit_mark(TokenKind::Newline, pos);
            self.line_has_code = false;
        }
        self.at_line_start = true;
    }

    /// Closes the last line and all remaining blocks.
    fn finish(&mut self) {
        if self.line_has_code {
            self.emit_mark(TokenKind::Newline, self.pos());
            self.line_has_code = false;
        }
        while self.indent() > 0 {
            self.indents.pop();
            self.emit_mark(TokenKind::Dedent, self.pos());
        }
        self.emit_mark(TokenKind::Eof, self.pos());
    }

    fn identifier(&mut self) {
        let pos = self.pos();
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == '_') {
            self.advance();
        }
        let text = self.slice(start);
        let kind = TokenKind::from_word(&text);
        self.emit(kind, text, pos);
    }

    fn number(&mut self) -> Result<(), NovaError> {
        let pos = self.pos();
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.advance();
        }
        let mut kind = TokenKind::Int;
        if self.peek() == Some('.') {
            let dot = self.pos();
            if !matches!(self.peek_at(1), Some(c) if c.is_ascii_digit()) {
                return Err(NovaError::new(
                    dot,
                    "expected a digit after the decimal point",
                ));
            }
            kind = TokenKind::Float;
            self.advance();
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.advance();
            }
        }
        let text = self.slice(start);
        self.emit(kind, text, pos);
        Ok(())
    }

    fn string(&mut self) -> Result<(), NovaError> {
        let pos = self.pos();
        let start = self.i;
        self.advance();
        loop {
            match self.peek() {
                None | Some('\n') | Some('\r') => return Err(NovaError::new(pos, UNTERMINATED)),
                Some('"') => {
                    self.advance();
                    break;
                }
                Some('\\') => {
                    self.advance();
                    match self.peek() {
                        None | Some('\n') | Some('\r') => {
                            return Err(NovaError::new(pos, UNTERMINATED));
                        }
                        Some('n' | 't' | '"' | '\\') => self.advance(),
                        Some(other) => {
                            return Err(
                                self.error_here(format!("unknown escape sequence '\\{other}'"))
                            );
                        }
                    }
                }
                Some('\t') => {
                    return Err(self.error_here("tab characters are not allowed, use \\t"));
                }
                Some(_) => self.advance(),
            }
        }
        let text = self.slice(start);
        self.emit(TokenKind::Str, text, pos);
        Ok(())
    }

    /// Consumes `width` punctuation characters and emits a token without text.
    fn punctuate(&mut self, kind: TokenKind, pos: Pos, width: usize) {
        for _ in 0..width {
            self.advance();
        }
        self.emit(kind, "", pos);
    }

    fn skip_comment(&mut self) {
        while !matches!(self.peek(), None | Some('\n') | Some('\r')) {
            self.advance();
        }
    }

    fn skip_line_break(&mut self) {
        if self.peek() == Some('\r') {
            self.advance();
        }
        if self.peek() == Some('\n') {
            self.advance();
        }
    }

    /// Pushes a token that carries source text.
    fn emit(&mut self, kind: TokenKind, text: impl Into<String>, pos: Pos) {
        self.line_has_code = true;
        self.out.push(Token::new(kind, text, pos));
    }

    /// Pushes a structural token (`Newline`, `Indent`, `Dedent`, `Eof`).
    fn emit_mark(&mut self, kind: TokenKind, pos: Pos) {
        self.out.push(Token::new(kind, "", pos));
    }

    fn indent(&self) -> usize {
        self.indents.last().copied().unwrap_or(0)
    }

    fn advance(&mut self) {
        if let Some(ch) = self.chars.get(self.i).copied() {
            self.i += 1;
            if ch == '\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
        }
    }

    fn slice(&self, start: usize) -> String {
        self.chars[start..self.i].iter().collect()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.i + offset).copied()
    }

    fn pos(&self) -> Pos {
        Pos::new(self.line, self.col)
    }

    fn error_here(&self, msg: impl Into<String>) -> NovaError {
        NovaError::new(self.pos(), msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lexes `src`, failing the test on any error.
    fn lex(src: &str) -> Vec<Token> {
        match tokenize(src) {
            Ok(tokens) => tokens,
            Err(err) => panic!("unexpected lexer error: {err}"),
        }
    }

    /// Token kinds of `src`, without the trailing `Newline`/`Eof` noise.
    fn kinds(src: &str) -> Vec<TokenKind> {
        lex(src).into_iter().map(|t| t.kind).collect()
    }

    /// Lexes `src`, failing the test when lexing succeeds.
    fn lex_err(src: &str) -> NovaError {
        match tokenize(src) {
            Ok(tokens) => panic!("expected a lexer error, got {tokens:?}"),
            Err(err) => err,
        }
    }

    fn pos(line: usize, col: usize) -> Pos {
        Pos::new(line, col)
    }

    #[test]
    fn empty_file_is_only_eof() {
        assert_eq!(kinds(""), vec![TokenKind::Eof]);
    }

    #[test]
    fn whitespace_only_file_is_only_eof() {
        assert_eq!(kinds("   \n\n   \n"), vec![TokenKind::Eof]);
    }

    #[test]
    fn int_literal() {
        let tokens = lex("42");
        assert_eq!(tokens[0].kind, TokenKind::Int);
        assert_eq!(tokens[0].text, "42");
        assert_eq!(tokens[0].pos, pos(1, 1));
        assert_eq!(
            tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
            vec![TokenKind::Int, TokenKind::Newline, TokenKind::Eof]
        );
    }

    #[test]
    fn float_literals() {
        let tokens = lex("3.14 0.5");
        assert_eq!(tokens[0].kind, TokenKind::Float);
        assert_eq!(tokens[0].text, "3.14");
        assert_eq!(tokens[1].kind, TokenKind::Float);
        assert_eq!(tokens[1].text, "0.5");
        assert_eq!(tokens[1].pos, pos(1, 6));
    }

    #[test]
    fn string_literal_keeps_raw_text_and_decodes_value() {
        let tokens = lex(r#""a\nb""#);
        assert_eq!(tokens[0].kind, TokenKind::Str);
        assert_eq!(tokens[0].text, r#""a\nb""#);
        assert_eq!(tokens[0].string_value(), "a\nb");
    }

    #[test]
    fn string_literal_is_the_last_token_of_the_line() {
        assert_eq!(
            kinds("\"x\""),
            vec![TokenKind::Str, TokenKind::Newline, TokenKind::Eof]
        );
    }

    #[test]
    fn identifier_is_ascii_only() {
        let tokens = lex("user_name2");
        assert_eq!(tokens[0].kind, TokenKind::Ident);
        assert_eq!(tokens[0].text, "user_name2");
        assert_eq!(tokens[0].pos, pos(1, 1));
    }

    #[test]
    fn underscore_is_a_valid_identifier() {
        assert_eq!(
            kinds("_"),
            vec![TokenKind::Ident, TokenKind::Newline, TokenKind::Eof]
        );
    }

    #[test]
    fn mvp_keywords_are_recognised() {
        let cases: &[(&str, TokenKind)] = &[
            ("spark", TokenKind::Spark),
            ("core", TokenKind::Core),
            ("craft", TokenKind::Craft),
            ("yield", TokenKind::Yield),
            ("when", TokenKind::When),
            ("otherwise", TokenKind::Otherwise),
            ("each", TokenKind::Each),
            ("in", TokenKind::In),
            ("while", TokenKind::While),
            ("stop", TokenKind::Stop),
            ("next", TokenKind::Next),
            ("echo", TokenKind::Echo),
            ("true", TokenKind::True),
            ("false", TokenKind::False),
            ("and", TokenKind::And),
            ("or", TokenKind::Or),
            ("not", TokenKind::Not),
        ];
        for (src, want) in cases {
            assert_eq!(*kinds(src).first().unwrap(), *want, "keyword {src}");
        }
    }

    #[test]
    fn type_names_are_recognised() {
        let cases: &[(&str, TokenKind)] = &[
            ("int", TokenKind::IntType),
            ("float", TokenKind::FloatType),
            ("bool", TokenKind::BoolType),
            ("string", TokenKind::StringType),
            ("list", TokenKind::ListType),
        ];
        for (src, want) in cases {
            assert_eq!(*kinds(src).first().unwrap(), *want, "type {src}");
        }
    }

    #[test]
    fn spec_words_that_are_not_mvp_keywords_stay_identifiers() {
        for word in ["text", "image", "model", "forge", "mind"] {
            assert_eq!(
                *kinds(word).first().unwrap(),
                TokenKind::Ident,
                "word {word}"
            );
        }
    }

    #[test]
    fn brackets_are_recognised() {
        let cases: &[(&str, TokenKind)] = &[("[", TokenKind::LBracket), ("]", TokenKind::RBracket)];
        for (src, want) in cases {
            assert_eq!(*kinds(src).first().unwrap(), *want, "bracket {src}");
        }
    }

    #[test]
    fn operators_and_punctuation() {
        let cases: &[(&str, TokenKind)] = &[
            ("+", TokenKind::Plus),
            ("-", TokenKind::Minus),
            ("*", TokenKind::Star),
            ("/", TokenKind::Slash),
            ("%", TokenKind::Percent),
            ("==", TokenKind::EqEq),
            ("!=", TokenKind::NotEq),
            ("<", TokenKind::Lt),
            (">", TokenKind::Gt),
            ("<=", TokenKind::Le),
            (">=", TokenKind::Ge),
            ("=", TokenKind::Assign),
            ("(", TokenKind::LParen),
            (")", TokenKind::RParen),
            (",", TokenKind::Comma),
            (":", TokenKind::Colon),
        ];
        for (src, want) in cases {
            assert_eq!(*kinds(src).first().unwrap(), *want, "operator {src}");
        }
    }

    #[test]
    fn newline_ends_a_logical_line() {
        assert_eq!(
            kinds("spark x = 1"),
            vec![
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn trailing_newline_does_not_duplicate_the_token() {
        let with = lex("spark x = 1\n");
        let without = lex("spark x = 1");
        // The only difference is where `Eof` sits; the token kinds match.
        assert_eq!(with.len(), without.len());
        assert_eq!(
            with.iter().map(|t| t.kind).collect::<Vec<_>>(),
            without.iter().map(|t| t.kind).collect::<Vec<_>>()
        );
    }

    #[test]
    fn crlf_line_endings_are_accepted() {
        assert_eq!(
            kinds("spark x = 1\r\nspark y = 2\r\n"),
            vec![
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn blank_lines_produce_no_newline() {
        assert_eq!(
            kinds("spark x = 1\n\n\nspark y = 2\n"),
            vec![
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn comment_only_lines_produce_no_newline() {
        assert_eq!(kinds("// hello\n// world\n"), vec![TokenKind::Eof]);
    }

    #[test]
    fn trailing_comment_is_ignored() {
        assert_eq!(
            kinds("spark x = 1 // note"),
            vec![
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn comment_lines_do_not_touch_the_indent_stack() {
        // The comment is indented deeper than the block it sits in.
        let src =
            "when true\n    spark a = 1\n        // deep comment\n    spark b = 2\nspark c = 3\n";
        assert_eq!(
            kinds(src),
            vec![
                TokenKind::When,
                TokenKind::True,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Spark,
                TokenKind::Ident,
                TokenKind::Assign,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn simple_indent_and_dedent() {
        let tokens = lex("when true\n    echo 1\n");
        assert_eq!(
            tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
            vec![
                TokenKind::When,
                TokenKind::True,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Echo,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Eof
            ]
        );
        // INDENT points at the first token of the indented line.
        assert_eq!(tokens[3].pos, pos(2, 5));
    }

    #[test]
    fn nested_indents_emit_one_indent_per_level() {
        let src = "when true\n    when false\n        echo 1\n";
        assert_eq!(
            kinds(src),
            vec![
                TokenKind::When,
                TokenKind::True,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::When,
                TokenKind::False,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Echo,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Dedent,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn dedent_to_an_intermediate_level_is_allowed() {
        let src = "when true\n    when false\n        echo 1\n    echo 2\n";
        assert_eq!(
            kinds(src),
            vec![
                TokenKind::When,
                TokenKind::True,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::When,
                TokenKind::False,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Echo,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Echo,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn all_blocks_are_closed_at_end_of_file() {
        let tokens = lex("when true\n    echo 1");
        assert_eq!(
            tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
            vec![
                TokenKind::When,
                TokenKind::True,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Echo,
                TokenKind::Int,
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Eof
            ]
        );
        assert_eq!(tokens.last().map(|t| t.kind), Some(TokenKind::Eof));
    }

    #[test]
    fn positions_track_lines_and_columns() {
        let tokens = lex("spark x = 1\necho x\n");
        assert_eq!(tokens[0].pos, pos(1, 1));
        assert_eq!(tokens[1].pos, pos(1, 7));
        assert_eq!(tokens[3].pos, pos(1, 11));
        // NEWLINE sits on the line break itself.
        assert_eq!(tokens[4].pos, pos(1, 12));
        assert_eq!(tokens[5].pos, pos(2, 1));
        assert_eq!(tokens[6].pos, pos(2, 6));
    }

    #[test]
    fn columns_count_unicode_characters_not_bytes() {
        // The string literal holds 6 Cyrillic characters, so it spans
        // columns 1..=8 and the following name starts at column 10.
        let tokens = lex("\"привет\" x\n");
        assert_eq!(tokens[0].pos, pos(1, 1));
        assert_eq!(tokens[1].pos, pos(1, 10));
    }

    #[test]
    fn cyrillic_in_comments_and_strings_is_allowed() {
        let tokens = lex("// комментарий\n\"текст\"\n");
        assert_eq!(tokens[0].kind, TokenKind::Str);
        assert_eq!(tokens[0].pos, pos(2, 1));
        assert_eq!(tokens[0].string_value(), "текст");
    }

    #[test]
    fn cyrillic_identifier_is_rejected() {
        let err = lex_err("spark имя = 1\n");
        assert_eq!(err.pos, pos(1, 7));
        assert_eq!(err.msg, "unexpected character 'и'");
    }

    #[test]
    fn tab_indentation_is_rejected() {
        let err = lex_err("when true\n\techo 1\n");
        assert_eq!(err.pos, pos(2, 1));
        assert!(err.msg.contains("tab"), "message was: {}", err.msg);
    }

    #[test]
    fn tab_between_tokens_is_rejected() {
        let err = lex_err("spark x =\t1\n");
        assert_eq!(err.pos, pos(1, 10));
        assert!(err.msg.contains("tab"), "message was: {}", err.msg);
    }

    #[test]
    fn indentation_must_be_a_multiple_of_four() {
        let err = lex_err("when true\n  echo 1\n");
        assert_eq!(err.pos, pos(2, 3));
        assert!(
            err.msg.contains("multiple of 4"),
            "message was: {}",
            err.msg
        );
    }

    #[test]
    fn indentation_cannot_jump_two_levels() {
        let err = lex_err("when true\n        echo 1\n");
        assert_eq!(err.pos, pos(2, 9));
        assert!(
            err.msg.contains("exactly 4 spaces"),
            "message was: {}",
            err.msg
        );
    }

    #[test]
    fn inconsistent_dedent_is_rejected() {
        // With 4-space indents that may only grow by 4 the indent stack is
        // always `0, 4, 8, ...`, so this branch is unreachable through
        // `tokenize`; drive it directly instead.
        let mut lexer = Lexer::new("");
        lexer.indents = vec![0, 12];
        let err = match lexer.apply_indent(8) {
            Ok(()) => panic!("expected an inconsistent dedent error"),
            Err(err) => err,
        };
        assert_eq!(err.pos, pos(1, 1));
        assert!(
            err.msg.contains("inconsistent dedent"),
            "message was: {}",
            err.msg
        );
    }

    #[test]
    fn unterminated_string_reports_the_start_position() {
        let err = lex_err("spark s = \"abc\n");
        assert_eq!(err.pos, pos(1, 11));
        assert_eq!(err.msg, UNTERMINATED);
    }

    #[test]
    fn unterminated_string_at_end_of_file_reports_the_start_position() {
        let err = lex_err("spark s = \"abc");
        assert_eq!(err.pos, pos(1, 11));
        assert_eq!(err.msg, UNTERMINATED);
    }

    #[test]
    fn newline_inside_a_string_is_rejected() {
        let err = lex_err("\"a\nb\"\n");
        assert_eq!(err.pos, pos(1, 1));
        assert_eq!(err.msg, UNTERMINATED);
    }

    #[test]
    fn unknown_escape_is_rejected() {
        let err = lex_err("\"a\\qb\"\n");
        assert_eq!(err.pos, pos(1, 4));
        assert!(
            err.msg.contains("unknown escape"),
            "message was: {}",
            err.msg
        );
    }

    #[test]
    fn raw_tab_inside_a_string_is_rejected() {
        let err = lex_err("\"a\tb\"\n");
        assert_eq!(err.pos, pos(1, 3));
        assert!(err.msg.contains("tab"), "message was: {}", err.msg);
    }

    #[test]
    fn trailing_decimal_point_is_rejected() {
        let err = lex_err("spark x = 1.\n");
        assert_eq!(err.pos, pos(1, 12));
        assert!(
            err.msg.contains("decimal point"),
            "message was: {}",
            err.msg
        );
    }

    #[test]
    fn leading_decimal_point_is_rejected() {
        let err = lex_err("spark x = .5\n");
        assert_eq!(err.pos, pos(1, 11));
        assert!(
            err.msg.contains("unexpected character"),
            "message was: {}",
            err.msg
        );
    }

    #[test]
    fn unsupported_operators_are_rejected() {
        let cases: &[(&str, usize)] = &[
            ("spark x = 1 ! 2\n", 13),
            ("spark x = 1 & 2\n", 13),
            ("spark x = 1 | 2\n", 13),
            ("spark x = 1 => 2\n", 13),
            ("spark x = 1 -> 2\n", 13),
        ];
        for (src, col) in cases {
            let err = lex_err(src);
            assert_eq!(err.pos, pos(1, *col), "input {src}");
            assert!(
                err.msg.contains("unexpected character"),
                "input {src} gave: {}",
                err.msg
            );
        }
    }

    #[test]
    fn bare_bang_is_rejected() {
        let err = lex_err("spark x = !1\n");
        assert_eq!(err.pos, pos(1, 11));
        assert_eq!(err.msg, "unexpected character '!'");
    }

    #[test]
    fn braces_and_semicolons_are_rejected() {
        for src in ["spark x = {1}\n", "spark x = 1;\n"] {
            let err = lex_err(src);
            assert!(
                err.msg.contains("unexpected character"),
                "input {src} gave: {}",
                err.msg
            );
        }
    }

    #[test]
    fn square_brackets_are_lexed() {
        assert_eq!(
            kinds("[1]"),
            vec![
                TokenKind::LBracket,
                TokenKind::Int,
                TokenKind::RBracket,
                TokenKind::Newline,
                TokenKind::Eof
            ]
        );
    }
}
