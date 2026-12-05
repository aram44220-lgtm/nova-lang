//! Nova parser: turns a token stream into an AST.
//!
//! Statements are parsed with recursive descent, expressions with a
//! Pratt parser (precedence climbing over binding powers); see
//! `docs/DECISIONS.md` D2. The grammar implemented here is documented in
//! `docs/MVP_GRAMMAR.md`.
//!
//! Only the first error is reported: parsing stops at the first problem
//! and no error recovery is attempted.

mod ast;

pub use ast::{
    Assign, AssignTarget, BinaryOp, Binding, Branch, Each, Expr, ExprKind, FuncDecl, Param,
    Program, Stmt, StmtKind, TypeName, UnaryOp, VarDecl, When, While,
};

use crate::error::{NovaError, Pos};
use crate::lexer::{decode_string, Token, TokenKind};

/// Parses a token stream into a [`Program`].
///
/// The stream is expected to come from [`crate::lexer::tokenize`] and to
/// end with `Eof`.
pub fn parse(tokens: &[Token]) -> Result<Program, NovaError> {
    Parser::new(tokens).parse_program()
}

/// Binding power of the `or` operator (left associative).
const BP_OR: u8 = 1;
/// Binding power of the `and` operator (left associative).
const BP_AND: u8 = 2;
/// Binding power of the comparison operators (non associative).
const BP_COMPARISON: u8 = 3;
/// Binding power of the additive operators (left associative).
const BP_ADDITIVE: u8 = 4;
/// Binding power of the multiplicative operators (left associative).
const BP_MULTIPLICATIVE: u8 = 5;
/// Binding power of the operand of unary `-` (tighter than `* / %`).
const BP_UNARY_MINUS: u8 = 6;

/// Returns the operator and its binding powers for an infix token.
fn infix_op(kind: TokenKind) -> Option<(BinaryOp, u8, u8)> {
    // Left associative operators use `(n, n + 1)`.
    let triple = match kind {
        TokenKind::Or => (BinaryOp::Or, BP_OR, BP_OR + 1),
        TokenKind::And => (BinaryOp::And, BP_AND, BP_AND + 1),
        TokenKind::EqEq => (BinaryOp::Eq, BP_COMPARISON, BP_COMPARISON + 1),
        TokenKind::NotEq => (BinaryOp::Ne, BP_COMPARISON, BP_COMPARISON + 1),
        TokenKind::Lt => (BinaryOp::Lt, BP_COMPARISON, BP_COMPARISON + 1),
        TokenKind::Gt => (BinaryOp::Gt, BP_COMPARISON, BP_COMPARISON + 1),
        TokenKind::Le => (BinaryOp::Le, BP_COMPARISON, BP_COMPARISON + 1),
        TokenKind::Ge => (BinaryOp::Ge, BP_COMPARISON, BP_COMPARISON + 1),
        TokenKind::Plus => (BinaryOp::Add, BP_ADDITIVE, BP_ADDITIVE + 1),
        TokenKind::Minus => (BinaryOp::Sub, BP_ADDITIVE, BP_ADDITIVE + 1),
        TokenKind::Star => (BinaryOp::Mul, BP_MULTIPLICATIVE, BP_MULTIPLICATIVE + 1),
        TokenKind::Slash => (BinaryOp::Div, BP_MULTIPLICATIVE, BP_MULTIPLICATIVE + 1),
        TokenKind::Percent => (BinaryOp::Rem, BP_MULTIPLICATIVE, BP_MULTIPLICATIVE + 1),
        _ => return None,
    };
    Some(triple)
}

/// Cursor over a token slice.
struct Parser<'a> {
    tokens: &'a [Token],
    i: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, i: 0 }
    }

    // --- token helpers -------------------------------------------------

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.i)
    }

    fn peek_kind(&self) -> Option<TokenKind> {
        self.peek().map(|token| token.kind)
    }

    fn at(&self, kind: TokenKind) -> bool {
        self.peek_kind() == Some(kind)
    }

    fn pos(&self) -> Pos {
        match self.peek() {
            Some(token) => token.pos,
            None => self.tokens.last().map(|t| t.pos).unwrap_or(Pos::new(1, 1)),
        }
    }

    fn bump(&mut self) {
        if self.i < self.tokens.len() {
            self.i += 1;
        }
    }

    fn current_text(&self) -> String {
        self.peek()
            .map(|token| token.text.clone())
            .unwrap_or_default()
    }

    /// Human readable description of the token under the cursor.
    fn describe_current(&self) -> String {
        match self.peek() {
            Some(token) => token.describe(),
            None => "end of file".to_string(),
        }
    }

    /// `expected <what>, found <current token>` at the current position.
    fn error_expected(&self, what: &str) -> NovaError {
        NovaError::new(
            self.pos(),
            format!("expected {what}, found {}", self.describe_current()),
        )
    }

    fn expect(&mut self, kind: TokenKind, what: &str) -> Result<Pos, NovaError> {
        match self.peek() {
            Some(token) if token.kind == kind => {
                let pos = token.pos;
                self.bump();
                Ok(pos)
            }
            _ => Err(self.error_expected(what)),
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<String, NovaError> {
        match self.peek() {
            Some(token) if token.kind == TokenKind::Ident => {
                let text = token.text.clone();
                self.bump();
                Ok(text)
            }
            _ => Err(self.error_expected(what)),
        }
    }

    fn expect_newline(&mut self) -> Result<(), NovaError> {
        self.expect(TokenKind::Newline, "end of line")?;
        Ok(())
    }

    /// Consumes an optional type annotation, if one follows.
    fn parse_optional_type(&mut self) -> Result<Option<TypeName>, NovaError> {
        let ty = match self.peek_kind() {
            Some(TokenKind::IntType) => TypeName::Int,
            Some(TokenKind::FloatType) => TypeName::Float,
            Some(TokenKind::BoolType) => TypeName::Bool,
            Some(TokenKind::StringType) => TypeName::String,
            Some(TokenKind::ListType) => TypeName::List,
            _ => return Ok(None),
        };
        self.bump();
        Ok(Some(ty))
    }

    // --- statements ----------------------------------------------------

    fn parse_program(mut self) -> Result<Program, NovaError> {
        let mut stmts = Vec::new();
        while !self.at(TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        Ok(Program { stmts })
    }

    fn parse_stmt(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        match self.peek_kind() {
            Some(TokenKind::Spark) | Some(TokenKind::Core) => self.parse_var_decl(),
            Some(TokenKind::Craft) => self.parse_func_decl(),
            Some(TokenKind::When) => self.parse_when(),
            Some(TokenKind::While) => self.parse_while(),
            Some(TokenKind::Each) => self.parse_each(),
            Some(TokenKind::Yield) => self.parse_yield(),
            Some(TokenKind::Echo) => self.parse_echo(),
            Some(TokenKind::Stop) => {
                self.bump();
                self.expect_newline()?;
                Ok(Stmt::new(StmtKind::Stop, pos))
            }
            Some(TokenKind::Next) => {
                self.bump();
                self.expect_newline()?;
                Ok(Stmt::new(StmtKind::Next, pos))
            }
            Some(TokenKind::Ident) => self.parse_ident_stmt(),
            _ => Err(self.error_expected("a statement")),
        }
    }

    /// A statement that starts with a name: `name = expr`, `name[index] =
    /// expr` or a call.
    fn parse_ident_stmt(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        let name = self.expect_ident("an identifier")?;
        match self.peek_kind() {
            Some(TokenKind::Assign) => {
                self.bump();
                let value = self.parse_expr()?;
                self.expect_newline()?;
                Ok(Stmt::new(
                    StmtKind::Assign(Assign {
                        target: AssignTarget::Name(name),
                        value,
                    }),
                    pos,
                ))
            }
            Some(TokenKind::LBracket) => {
                self.bump();
                let index = self.parse_expr()?;
                self.expect(TokenKind::RBracket, "']'")?;
                self.expect(TokenKind::Assign, "'='")?;
                let value = self.parse_expr()?;
                self.expect_newline()?;
                let target = Expr::new(ExprKind::Name(name), pos);
                Ok(Stmt::new(
                    StmtKind::Assign(Assign {
                        target: AssignTarget::Index {
                            target: Box::new(target),
                            index: Box::new(index),
                        },
                        value,
                    }),
                    pos,
                ))
            }
            Some(TokenKind::LParen) => {
                let callee = Expr::new(ExprKind::Name(name), pos);
                let call = self.parse_call(callee)?;
                self.expect_newline()?;
                Ok(Stmt::new(StmtKind::Call(call), pos))
            }
            _ => {
                if name == "else" {
                    return Err(NovaError::new(
                        pos,
                        "expected 'otherwise', found identifier 'else'",
                    ));
                }
                Err(self.error_expected("'=', '[' or '('"))
            }
        }
    }

    fn parse_var_decl(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        let binding = if self.at(TokenKind::Spark) {
            Binding::Spark
        } else {
            Binding::Core
        };
        self.bump();
        let name = self.expect_ident("a variable name")?;
        let ty = self.parse_optional_type()?;
        self.expect(TokenKind::Assign, "'='")?;
        let value = self.parse_expr()?;
        self.expect_newline()?;
        Ok(Stmt::new(
            StmtKind::VarDecl(VarDecl {
                binding,
                name,
                ty,
                value,
            }),
            pos,
        ))
    }

    fn parse_func_decl(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        self.bump();
        let name = self.expect_ident("a function name")?;
        self.expect(TokenKind::LParen, "'('")?;
        let mut params = Vec::new();
        if !self.at(TokenKind::RParen) {
            loop {
                params.push(self.parse_param()?);
                if self.at(TokenKind::Comma) {
                    self.bump();
                    continue;
                }
                break;
            }
        }
        self.expect(TokenKind::RParen, "')'")?;
        let ret = self.parse_optional_type()?;
        let body = self.parse_block()?;
        Ok(Stmt::new(
            StmtKind::FuncDecl(FuncDecl {
                name,
                params,
                ret,
                body,
            }),
            pos,
        ))
    }

    fn parse_param(&mut self) -> Result<Param, NovaError> {
        let pos = self.pos();
        let name = self.expect_ident("a parameter name")?;
        let ty = match self.parse_optional_type()? {
            Some(ty) => ty,
            None => {
                return Err(self.error_expected(
                    "a parameter type ('int', 'float', 'bool', 'string' or 'list')",
                ))
            }
        };
        Ok(Param { name, ty, pos })
    }

    fn parse_when(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        self.bump();
        let cond = self.parse_expr()?;
        let body = self.parse_block()?;
        let mut branches = vec![Branch { cond, body }];
        let mut otherwise = None;
        while self.at(TokenKind::Otherwise) {
            self.bump();
            if self.at(TokenKind::When) {
                self.bump();
                let cond = self.parse_expr()?;
                let body = self.parse_block()?;
                branches.push(Branch { cond, body });
            } else {
                otherwise = Some(self.parse_block()?);
                break;
            }
        }
        Ok(Stmt::new(
            StmtKind::When(When {
                branches,
                otherwise,
            }),
            pos,
        ))
    }

    fn parse_while(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        self.bump();
        let cond = self.parse_expr()?;
        let body = self.parse_block()?;
        Ok(Stmt::new(StmtKind::While(While { cond, body }), pos))
    }

    fn parse_each(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        self.bump();
        let name = self.expect_ident("a loop variable name")?;
        self.expect(TokenKind::In, "'in'")?;
        let iter = self.parse_expr()?;
        let body = self.parse_block()?;
        Ok(Stmt::new(StmtKind::Each(Each { name, iter, body }), pos))
    }

    fn parse_yield(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        self.bump();
        let value = self.parse_expr()?;
        self.expect_newline()?;
        Ok(Stmt::new(StmtKind::Yield(value), pos))
    }

    fn parse_echo(&mut self) -> Result<Stmt, NovaError> {
        let pos = self.pos();
        self.bump();
        let value = self.parse_expr()?;
        self.expect_newline()?;
        Ok(Stmt::new(StmtKind::Echo(value), pos))
    }

    /// Parses `NEWLINE INDENT stmt* DEDENT`. An empty or missing block is
    /// an error.
    fn parse_block(&mut self) -> Result<Vec<Stmt>, NovaError> {
        self.expect(TokenKind::Newline, "end of line")?;
        self.expect(TokenKind::Indent, "an indented block")?;
        let mut stmts = Vec::new();
        while !self.at(TokenKind::Dedent) && !self.at(TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        self.expect(TokenKind::Dedent, "dedent")?;
        Ok(stmts)
    }

    // --- expressions ---------------------------------------------------

    fn parse_expr(&mut self) -> Result<Expr, NovaError> {
        self.parse_expr_bp(0)
    }

    /// Pratt loop: parses an expression whose operators bind at least as
    /// tightly as `min_bp`.
    fn parse_expr_bp(&mut self, min_bp: u8) -> Result<Expr, NovaError> {
        let mut lhs = self.parse_prefix(min_bp)?;
        loop {
            if self.at(TokenKind::LParen) {
                lhs = self.parse_call(lhs)?;
                continue;
            }
            if self.at(TokenKind::LBracket) {
                lhs = self.parse_index(lhs)?;
                continue;
            }
            let (op, lbp, rbp) = match self.peek_kind().and_then(infix_op) {
                Some(found) => found,
                None => break,
            };
            if lbp < min_bp {
                break;
            }
            self.bump();
            let right = self.parse_expr_bp(rbp)?;
            let pos = lhs.pos;
            if op.is_comparison() && self.peek_kind().is_some_and(is_comparison_token) {
                return Err(NovaError::new(
                    self.pos(),
                    "comparison operators cannot be chained; add parentheses",
                ));
            }
            lhs = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(lhs),
                    right: Box::new(right),
                },
                pos,
            );
        }
        Ok(lhs)
    }

    /// Parses a prefix operator or a primary expression.
    ///
    /// `min_bp` matters only for `not`: it may start an expression only
    /// where the grammar allows a `not_expr`, i.e. at or above comparison
    /// level. Deeper (e.g. as the operand of `+`) it is not a valid
    /// prefix, so it falls through to `parse_primary` and is reported as
    /// a missing expression.
    fn parse_prefix(&mut self, min_bp: u8) -> Result<Expr, NovaError> {
        let pos = self.pos();
        match self.peek_kind() {
            Some(TokenKind::Not) if min_bp <= BP_COMPARISON => {
                self.bump();
                let operand = self.parse_expr_bp(BP_COMPARISON)?;
                Ok(Expr::new(
                    ExprKind::Unary {
                        op: UnaryOp::Not,
                        operand: Box::new(operand),
                    },
                    pos,
                ))
            }
            Some(TokenKind::Minus) => {
                self.bump();
                let operand = self.parse_expr_bp(BP_UNARY_MINUS)?;
                Ok(Expr::new(
                    ExprKind::Unary {
                        op: UnaryOp::Neg,
                        operand: Box::new(operand),
                    },
                    pos,
                ))
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, NovaError> {
        let pos = self.pos();
        match self.peek_kind() {
            Some(TokenKind::Int) => {
                let text = self.current_text();
                self.bump();
                let value = text.parse::<i64>().map_err(|_| {
                    NovaError::new(pos, format!("integer literal '{text}' is out of range"))
                })?;
                Ok(Expr::new(ExprKind::Int(value), pos))
            }
            Some(TokenKind::Float) => {
                let text = self.current_text();
                self.bump();
                let value = text.parse::<f64>().map_err(|_| {
                    NovaError::new(pos, format!("float literal '{text}' is out of range"))
                })?;
                Ok(Expr::new(ExprKind::Float(value), pos))
            }
            Some(TokenKind::Str) => {
                let value = decode_string(&self.current_text());
                self.bump();
                Ok(Expr::new(ExprKind::Str(value), pos))
            }
            Some(TokenKind::True) => {
                self.bump();
                Ok(Expr::new(ExprKind::Bool(true), pos))
            }
            Some(TokenKind::False) => {
                self.bump();
                Ok(Expr::new(ExprKind::Bool(false), pos))
            }
            Some(TokenKind::Ident) => {
                let name = self.current_text();
                self.bump();
                Ok(Expr::new(ExprKind::Name(name), pos))
            }
            Some(TokenKind::LParen) => {
                self.bump();
                let inner = self.parse_expr()?;
                self.expect(TokenKind::RParen, "')'")?;
                Ok(inner)
            }
            Some(TokenKind::LBracket) => self.parse_list(),
            _ => Err(self.error_expected("an expression")),
        }
    }

    /// Parses a list literal `[a, b, c]`; the opening bracket is current.
    fn parse_list(&mut self) -> Result<Expr, NovaError> {
        let pos = self.pos();
        self.expect(TokenKind::LBracket, "'['")?;
        let mut items = Vec::new();
        if !self.at(TokenKind::RBracket) {
            loop {
                items.push(self.parse_expr()?);
                if self.at(TokenKind::Comma) {
                    self.bump();
                    continue;
                }
                break;
            }
        }
        self.expect(TokenKind::RBracket, "']'")?;
        Ok(Expr::new(ExprKind::List(items), pos))
    }

    /// Parses the subscript `[index]` of an expression; the opening bracket
    /// is current.
    fn parse_index(&mut self, target: Expr) -> Result<Expr, NovaError> {
        let pos = target.pos;
        self.expect(TokenKind::LBracket, "'['")?;
        let index = self.parse_expr()?;
        self.expect(TokenKind::RBracket, "']'")?;
        Ok(Expr::new(
            ExprKind::Index {
                target: Box::new(target),
                index: Box::new(index),
            },
            pos,
        ))
    }

    /// Parses the argument list of a call whose callee was already read.
    fn parse_call(&mut self, callee: Expr) -> Result<Expr, NovaError> {
        let pos = callee.pos;
        self.expect(TokenKind::LParen, "'('")?;
        let mut args = Vec::new();
        if !self.at(TokenKind::RParen) {
            loop {
                args.push(self.parse_expr()?);
                if self.at(TokenKind::Comma) {
                    self.bump();
                    continue;
                }
                break;
            }
        }
        self.expect(TokenKind::RParen, "')'")?;
        Ok(Expr::new(
            ExprKind::Call {
                callee: Box::new(callee),
                args,
            },
            pos,
        ))
    }
}

fn is_comparison_token(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::EqEq
            | TokenKind::NotEq
            | TokenKind::Lt
            | TokenKind::Gt
            | TokenKind::Le
            | TokenKind::Ge
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenize;

    fn pos(line: usize, col: usize) -> Pos {
        Pos::new(line, col)
    }

    fn parse_src(src: &str) -> Result<Program, NovaError> {
        let tokens = tokenize(src)?;
        parse(&tokens)
    }

    /// Lexes and parses `src`, then renders it with the test-only pretty
    /// printer below. Panics on any error.
    fn dump(src: &str) -> String {
        match parse_src(src) {
            Ok(program) => dump_program(&program),
            Err(err) => panic!("unexpected parse error: {err}"),
        }
    }

    fn parse_err(src: &str) -> NovaError {
        match parse_src(src) {
            Ok(program) => panic!("expected a parse error, got {program:?}"),
            Err(err) => err,
        }
    }

    // The pretty printer is the test vehicle for the AST: every construct
    // test below asserts on its exact output, so it is exercised (and thus
    // checked) together with the parser. Binary expressions are fully
    // parenthesised, which makes precedence mistakes visible. Positions are
    // deliberately *not* printed here; they are checked by the dedicated
    // position tests. Blocks get `end` markers and 2-space indentation.

    fn dump_program(program: &Program) -> String {
        let mut out = String::new();
        dump_stmts(&program.stmts, 0, &mut out);
        out
    }

    fn dump_stmts(stmts: &[Stmt], depth: usize, out: &mut String) {
        for stmt in stmts {
            dump_stmt(stmt, depth, out);
        }
    }

    fn write_indent(depth: usize, out: &mut String) {
        for _ in 0..depth {
            out.push_str("  ");
        }
    }

    fn dump_stmt(stmt: &Stmt, depth: usize, out: &mut String) {
        write_indent(depth, out);
        match &stmt.kind {
            StmtKind::VarDecl(decl) => {
                out.push_str(decl.binding.as_str());
                out.push(' ');
                out.push_str(&decl.name);
                if let Some(ty) = decl.ty {
                    out.push(' ');
                    out.push_str(ty.as_str());
                }
                out.push_str(" = ");
                dump_expr(&decl.value, out);
                out.push('\n');
            }
            StmtKind::FuncDecl(func) => {
                out.push_str("craft ");
                out.push_str(&func.name);
                out.push('(');
                for (index, param) in func.params.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&param.name);
                    out.push(' ');
                    out.push_str(param.ty.as_str());
                }
                out.push(')');
                if let Some(ty) = func.ret {
                    out.push(' ');
                    out.push_str(ty.as_str());
                }
                out.push('\n');
                dump_stmts(&func.body, depth + 1, out);
                write_indent(depth, out);
                out.push_str("end\n");
            }
            StmtKind::Assign(assign) => {
                match &assign.target {
                    AssignTarget::Name(name) => out.push_str(name),
                    AssignTarget::Index { target, index } => {
                        dump_expr(target, out);
                        out.push('[');
                        dump_expr(index, out);
                        out.push(']');
                    }
                }
                out.push_str(" = ");
                dump_expr(&assign.value, out);
                out.push('\n');
            }
            StmtKind::Call(expr) => {
                dump_expr(expr, out);
                out.push('\n');
            }
            StmtKind::Yield(expr) => {
                out.push_str("yield ");
                dump_expr(expr, out);
                out.push('\n');
            }
            StmtKind::Echo(expr) => {
                out.push_str("echo ");
                dump_expr(expr, out);
                out.push('\n');
            }
            StmtKind::When(when) => {
                for (index, branch) in when.branches.iter().enumerate() {
                    if index > 0 {
                        write_indent(depth, out);
                        out.push_str("otherwise ");
                    }
                    out.push_str("when ");
                    dump_expr(&branch.cond, out);
                    out.push('\n');
                    dump_stmts(&branch.body, depth + 1, out);
                }
                if let Some(body) = &when.otherwise {
                    write_indent(depth, out);
                    out.push_str("otherwise\n");
                    dump_stmts(body, depth + 1, out);
                }
                write_indent(depth, out);
                out.push_str("end\n");
            }
            StmtKind::While(loop_stmt) => {
                out.push_str("while ");
                dump_expr(&loop_stmt.cond, out);
                out.push('\n');
                dump_stmts(&loop_stmt.body, depth + 1, out);
                write_indent(depth, out);
                out.push_str("end\n");
            }
            StmtKind::Each(each) => {
                out.push_str("each ");
                out.push_str(&each.name);
                out.push_str(" in ");
                dump_expr(&each.iter, out);
                out.push('\n');
                dump_stmts(&each.body, depth + 1, out);
                write_indent(depth, out);
                out.push_str("end\n");
            }
            StmtKind::Stop => out.push_str("stop\n"),
            StmtKind::Next => out.push_str("next\n"),
        }
    }

    fn dump_expr(expr: &Expr, out: &mut String) {
        match &expr.kind {
            ExprKind::Int(value) => out.push_str(&value.to_string()),
            ExprKind::Float(value) => out.push_str(&value.to_string()),
            ExprKind::Str(value) => {
                out.push('"');
                for ch in value.chars() {
                    match ch {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\t' => out.push_str("\\t"),
                        other => out.push(other),
                    }
                }
                out.push('"');
            }
            ExprKind::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            ExprKind::Name(name) => out.push_str(name),
            ExprKind::Unary { op, operand } => {
                out.push('(');
                out.push_str(op.as_str());
                if *op == UnaryOp::Not {
                    out.push(' ');
                }
                dump_expr(operand, out);
                out.push(')');
            }
            ExprKind::Binary { op, left, right } => {
                out.push('(');
                dump_expr(left, out);
                out.push(' ');
                out.push_str(op.as_str());
                out.push(' ');
                dump_expr(right, out);
                out.push(')');
            }
            ExprKind::Call { callee, args } => {
                dump_expr(callee, out);
                out.push('(');
                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    dump_expr(arg, out);
                }
                out.push(')');
            }
            ExprKind::List(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    dump_expr(item, out);
                }
                out.push(']');
            }
            ExprKind::Index { target, index } => {
                dump_expr(target, out);
                out.push('[');
                dump_expr(index, out);
                out.push(']');
            }
        }
    }

    // --- declarations --------------------------------------------------

    #[test]
    fn parses_empty_program() {
        assert_eq!(dump(""), "");
    }

    #[test]
    fn comments_only_program_is_empty() {
        assert_eq!(dump("// just a comment\n"), "");
    }

    #[test]
    fn parses_var_decl_with_type() {
        assert_eq!(dump("spark count int = 0\n"), "spark count int = 0\n");
        assert_eq!(
            dump("spark ratio float = 0.5\n"),
            "spark ratio float = 0.5\n"
        );
        assert_eq!(dump("spark ok bool = true\n"), "spark ok bool = true\n");
        assert_eq!(
            dump("spark s string = \"hi\"\n"),
            "spark s string = \"hi\"\n"
        );
    }

    #[test]
    fn parses_var_decl_without_type() {
        assert_eq!(dump("spark count = 0\n"), "spark count = 0\n");
    }

    #[test]
    fn parses_core_decl() {
        assert_eq!(dump("core PI = 3.14\n"), "core PI = 3.14\n");
    }

    #[test]
    fn parses_literals() {
        let src =
            "spark a = 42\nspark b = 0.5\nspark c = \"hi\"\nspark d = true\nspark e = false\n";
        assert_eq!(
            dump(src),
            "spark a = 42\nspark b = 0.5\nspark c = \"hi\"\nspark d = true\nspark e = false\n"
        );
    }

    #[test]
    fn parses_string_escapes() {
        assert_eq!(dump("spark s = \"a\\nb\"\n"), "spark s = \"a\\nb\"\n");
    }

    #[test]
    fn parses_func_decl_with_return_type() {
        let src = "craft add(a int, b int) int\n    yield a + b\n";
        assert_eq!(
            dump(src),
            "craft add(a int, b int) int\n  yield (a + b)\nend\n"
        );
    }

    #[test]
    fn parses_func_decl_without_params_or_return_type() {
        let src = "craft hello()\n    echo \"hi\"\n";
        assert_eq!(dump(src), "craft hello()\n  echo \"hi\"\nend\n");
    }

    // --- simple statements ---------------------------------------------

    #[test]
    fn parses_assignment() {
        assert_eq!(dump("x = 1\n"), "x = 1\n");
        assert_eq!(dump("x = x + 1\n"), "x = (x + 1)\n");
    }

    #[test]
    fn parses_call_statement() {
        assert_eq!(dump("add(2, 3)\n"), "add(2, 3)\n");
        assert_eq!(dump("tick()\n"), "tick()\n");
    }

    #[test]
    fn parses_echo() {
        assert_eq!(dump("echo \"hi\"\n"), "echo \"hi\"\n");
        assert_eq!(dump("echo add(2, 3)\n"), "echo add(2, 3)\n");
    }

    #[test]
    fn parses_yield() {
        assert_eq!(
            dump("craft f()\n    yield 1\n"),
            "craft f()\n  yield 1\nend\n"
        );
    }

    #[test]
    fn parses_stop_and_next() {
        let src = "while true\n    stop\nwhile true\n    next\n";
        assert_eq!(
            dump(src),
            "while true\n  stop\nend\nwhile true\n  next\nend\n"
        );
    }

    #[test]
    fn stop_and_next_outside_a_loop_are_parsed() {
        // Whether they are legal is a semantic (M3) question, not a
        // parsing one.
        assert_eq!(dump("stop\nnext\n"), "stop\nnext\n");
    }

    // --- control flow --------------------------------------------------

    #[test]
    fn parses_while() {
        let src = "spark n = 0\nwhile n < 3\n    n = n + 1\n";
        assert_eq!(
            dump(src),
            "spark n = 0\nwhile (n < 3)\n  n = (n + 1)\nend\n"
        );
    }

    #[test]
    fn parses_each() {
        let src = "spark total = 0\neach i in range(5)\n    total = total + i\n";
        assert_eq!(
            dump(src),
            "spark total = 0\neach i in range(5)\n  total = (total + i)\nend\n"
        );
    }

    #[test]
    fn parses_when_with_otherwise_when_and_otherwise() {
        let src = "when total > 5\n    echo \"big\"\notherwise when total > 2\n    echo \"medium\"\notherwise\n    echo \"small\"\n";
        let expected = "when (total > 5)\n  echo \"big\"\notherwise when (total > 2)\n  echo \"medium\"\notherwise\n  echo \"small\"\nend\n";
        assert_eq!(dump(src), expected);
    }

    #[test]
    fn parses_when_without_otherwise() {
        let src = "when ok\n    echo 1\n";
        assert_eq!(dump(src), "when ok\n  echo 1\nend\n");
    }

    #[test]
    fn when_followed_by_a_statement_keeps_otherwise_optional() {
        // The `when` block ends before `echo`, which is a sibling.
        let src = "when ok\n    echo 1\necho 2\n";
        assert_eq!(dump(src), "when ok\n  echo 1\nend\necho 2\n");
    }

    #[test]
    fn parses_nested_blocks() {
        let src = "when true\n    while false\n        echo 1\n";
        assert_eq!(
            dump(src),
            "when true\n  while false\n    echo 1\n  end\nend\n"
        );
    }

    // --- expressions ---------------------------------------------------

    #[test]
    fn multiplicative_binds_tighter_than_additive() {
        assert_eq!(dump("spark x = 1 + 2 * 3\n"), "spark x = (1 + (2 * 3))\n");
        assert_eq!(dump("spark x = 1 * 2 + 3\n"), "spark x = ((1 * 2) + 3)\n");
    }

    #[test]
    fn parentheses_override_precedence() {
        assert_eq!(dump("spark x = (1 + 2) * 3\n"), "spark x = ((1 + 2) * 3)\n");
        assert_eq!(dump("spark x = ((1))\n"), "spark x = 1\n");
    }

    #[test]
    fn additive_and_multiplicative_are_left_associative() {
        assert_eq!(dump("spark x = a - b - c\n"), "spark x = ((a - b) - c)\n");
        assert_eq!(dump("spark x = a % b / c\n"), "spark x = ((a % b) / c)\n");
    }

    #[test]
    fn comparisons_bind_tighter_than_and_then_or() {
        assert_eq!(
            dump("spark x = a == b and c < d or e\n"),
            "spark x = (((a == b) and (c < d)) or e)\n"
        );
    }

    #[test]
    fn not_binds_looser_than_comparison_but_tighter_than_and() {
        assert_eq!(dump("spark x = not a == b\n"), "spark x = (not (a == b))\n");
        assert_eq!(
            dump("spark x = not a and b\n"),
            "spark x = ((not a) and b)\n"
        );
        assert_eq!(dump("spark x = not not a\n"), "spark x = (not (not a))\n");
    }

    #[test]
    fn not_cannot_be_the_operand_of_an_arithmetic_operator() {
        // `not` is a low-precedence prefix, not a `unary` operand, so
        // `1 + not a` is a parse error (matching the EBNF).
        assert_eq!(
            parse_err("spark x = 1 + not a\n").to_string(),
            "expected an expression, found 'not' at 1:15"
        );
        assert_eq!(
            dump("spark x = a and not b\n"),
            "spark x = (a and (not b))\n"
        );
    }

    #[test]
    fn unary_minus_binds_tighter_than_multiplication() {
        assert_eq!(dump("spark x = -a * b\n"), "spark x = ((-a) * b)\n");
        assert_eq!(dump("spark x = -a - b\n"), "spark x = ((-a) - b)\n");
        assert_eq!(dump("spark x = --a\n"), "spark x = (-(-a))\n");
    }

    #[test]
    fn calls_bind_tighter_than_unary_minus() {
        assert_eq!(dump("spark x = -f(1)\n"), "spark x = (-f(1))\n");
    }

    #[test]
    fn parses_call_inside_expression() {
        assert_eq!(dump("spark x = 1 + f(2, 3)\n"), "spark x = (1 + f(2, 3))\n");
    }

    // --- lists ---------------------------------------------------------

    #[test]
    fn parses_list_literals() {
        assert_eq!(dump("spark xs = [1, 2, 3]\n"), "spark xs = [1, 2, 3]\n");
        assert_eq!(dump("spark empty = []\n"), "spark empty = []\n");
        assert_eq!(
            dump("spark nested = [[1], [2]]\n"),
            "spark nested = [[1], [2]]\n"
        );
        assert_eq!(
            dump("spark mixed = [\"a\", 1, true]\n"),
            "spark mixed = [\"a\", 1, true]\n"
        );
    }

    #[test]
    fn list_literal_has_no_trailing_comma() {
        assert_eq!(
            parse_err("spark xs = [1, 2,]\n").to_string(),
            "expected an expression, found ']' at 1:18"
        );
    }

    #[test]
    fn parses_index_expressions() {
        assert_eq!(dump("spark x = a[0]\n"), "spark x = a[0]\n");
        assert_eq!(dump("spark x = f(x)[1]\n"), "spark x = f(x)[1]\n");
        assert_eq!(dump("spark x = a[i + 1]\n"), "spark x = a[(i + 1)]\n");
        assert_eq!(dump("spark x = a[0][1]\n"), "spark x = a[0][1]\n");
    }

    #[test]
    fn parses_index_assignment() {
        assert_eq!(dump("xs[0] = 1\n"), "xs[0] = 1\n");
        assert_eq!(dump("xs[i] = xs[i] + 1\n"), "xs[i] = (xs[i] + 1)\n");
    }

    #[test]
    fn index_binds_tighter_than_arithmetic() {
        assert_eq!(dump("spark x = a[0] + b[1]\n"), "spark x = (a[0] + b[1])\n");
    }

    #[test]
    fn parses_list_type_annotation() {
        assert_eq!(dump("spark xs list = [1, 2]\n"), "spark xs list = [1, 2]\n");
        assert_eq!(
            dump("craft first(xs list) int\n    yield xs[0]\n"),
            "craft first(xs list) int\n  yield xs[0]\nend\n"
        );
    }

    // --- positions -----------------------------------------------------

    #[test]
    fn statement_and_expression_positions_are_recorded() {
        let program = match parse_src("spark x = 1 + 2\n") {
            Ok(program) => program,
            Err(err) => panic!("unexpected parse error: {err}"),
        };
        assert_eq!(program.stmts[0].pos, pos(1, 1));
        match &program.stmts[0].kind {
            StmtKind::VarDecl(decl) => {
                assert_eq!(decl.value.pos, pos(1, 11));
                match &decl.value.kind {
                    ExprKind::Binary { left, right, .. } => {
                        assert_eq!(left.pos, pos(1, 11));
                        assert_eq!(right.pos, pos(1, 15));
                    }
                    other => panic!("expected a binary expression, got {other:?}"),
                }
            }
            other => panic!("expected a variable declaration, got {other:?}"),
        }
    }

    #[test]
    fn call_positions_point_at_the_callee() {
        let program = match parse_src("echo add(2, 3)\n") {
            Ok(program) => program,
            Err(err) => panic!("unexpected parse error: {err}"),
        };
        match &program.stmts[0].kind {
            StmtKind::Echo(expr) => {
                assert_eq!(expr.pos, pos(1, 6));
                match &expr.kind {
                    ExprKind::Call { args, .. } => {
                        assert_eq!(args[0].pos, pos(1, 10));
                        assert_eq!(args[1].pos, pos(1, 13));
                    }
                    other => panic!("expected a call, got {other:?}"),
                }
            }
            other => panic!("expected an echo statement, got {other:?}"),
        }
    }

    #[test]
    fn when_branch_positions_are_recorded() {
        let src = "when a\n    echo 1\notherwise when b\n    echo 2\notherwise\n    echo 3\n";
        let program = match parse_src(src) {
            Ok(program) => program,
            Err(err) => panic!("unexpected parse error: {err}"),
        };
        match &program.stmts[0].kind {
            StmtKind::When(when) => {
                assert_eq!(when.branches.len(), 2);
                assert_eq!(when.branches[0].cond.pos, pos(1, 6));
                assert_eq!(when.branches[1].cond.pos, pos(3, 16));
                assert!(when.otherwise.is_some());
            }
            other => panic!("expected a when statement, got {other:?}"),
        }
    }

    // --- the sample program from the task ------------------------------

    const SAMPLE: &str = r#"core PI = 3.14
spark count int = 0
spark name = "Nova"

craft add(a int, b int) int
    yield a + b

spark total = 0
each i in range(5)
    total = total + i

when total > 5
    echo "big"
otherwise when total > 2
    echo "medium"
otherwise
    echo "small"

spark n = 0
while n < 3
    n = n + 1
    when n == 2
        next

echo add(2, 3)
"#;

    #[test]
    fn parses_the_sample_program() {
        let expected = "\
core PI = 3.14
spark count int = 0
spark name = \"Nova\"
craft add(a int, b int) int
  yield (a + b)
end
spark total = 0
each i in range(5)
  total = (total + i)
end
when (total > 5)
  echo \"big\"
otherwise when (total > 2)
  echo \"medium\"
otherwise
  echo \"small\"
end
spark n = 0
while (n < 3)
  n = (n + 1)
  when (n == 2)
    next
  end
end
echo add(2, 3)
";
        assert_eq!(dump(SAMPLE), expected);
        match parse_src(SAMPLE) {
            Ok(program) => assert_eq!(program.stmts.len(), 10),
            Err(err) => panic!("unexpected parse error: {err}"),
        }
    }

    // --- errors --------------------------------------------------------

    #[test]
    fn craft_without_block_is_rejected() {
        assert_eq!(
            parse_err("craft f() int\n").to_string(),
            "expected an indented block, found end of file at 2:1"
        );
    }

    #[test]
    fn when_without_block_is_rejected() {
        assert_eq!(
            parse_err("when true\necho 1\n").to_string(),
            "expected an indented block, found 'echo' at 2:1"
        );
    }

    #[test]
    fn block_with_only_a_comment_is_rejected() {
        assert_eq!(
            parse_err("when true\n    // nothing\n").to_string(),
            "expected an indented block, found end of file at 3:1"
        );
    }

    #[test]
    fn else_instead_of_otherwise_is_rejected() {
        let src = "when true\n    echo 1\nelse\n    echo 2\n";
        assert_eq!(
            parse_err(src).to_string(),
            "expected 'otherwise', found identifier 'else' at 3:1"
        );
    }

    #[test]
    fn extra_closing_parenthesis_is_rejected() {
        assert_eq!(
            parse_err("echo 1)\n").to_string(),
            "expected end of line, found ')' at 1:7"
        );
    }

    #[test]
    fn missing_closing_parenthesis_in_call_is_rejected() {
        assert_eq!(
            parse_err("echo f(1\n").to_string(),
            "expected ')', found end of line at 1:9"
        );
    }

    #[test]
    fn missing_closing_parenthesis_in_expression_is_rejected() {
        assert_eq!(
            parse_err("spark x = (1 + 2\n").to_string(),
            "expected ')', found end of line at 1:17"
        );
    }

    #[test]
    fn spark_without_initializer_is_rejected() {
        assert_eq!(
            parse_err("spark x\n").to_string(),
            "expected '=', found end of line at 1:8"
        );
    }

    #[test]
    fn core_without_initializer_is_rejected() {
        assert_eq!(
            parse_err("core x int\n").to_string(),
            "expected '=', found end of line at 1:11"
        );
    }

    #[test]
    fn declaration_without_name_is_rejected() {
        assert_eq!(
            parse_err("spark = 1\n").to_string(),
            "expected a variable name, found '=' at 1:7"
        );
    }

    #[test]
    fn assignment_without_value_is_rejected() {
        assert_eq!(
            parse_err("x =\n").to_string(),
            "expected an expression, found end of line at 1:4"
        );
    }

    #[test]
    fn parameter_without_type_is_rejected() {
        assert_eq!(
            parse_err("craft f(a)\n    yield 1\n").to_string(),
            "expected a parameter type ('int', 'float', 'bool', 'string' or 'list'), found ')' at 1:10"
        );
    }

    #[test]
    fn echo_without_expression_is_rejected() {
        assert_eq!(
            parse_err("echo\n").to_string(),
            "expected an expression, found end of line at 1:5"
        );
    }

    #[test]
    fn chained_comparison_is_rejected() {
        assert_eq!(
            parse_err("spark x = a < b < c\n").to_string(),
            "comparison operators cannot be chained; add parentheses at 1:17"
        );
    }

    #[test]
    fn chained_comparison_of_different_operators_is_rejected() {
        assert_eq!(
            parse_err("spark x = a == b != c\n").to_string(),
            "comparison operators cannot be chained; add parentheses at 1:18"
        );
    }

    #[test]
    fn parenthesised_comparison_is_allowed() {
        assert_eq!(
            dump("spark x = (a < b) == c\n"),
            "spark x = ((a < b) == c)\n"
        );
    }

    #[test]
    fn statement_cannot_start_with_a_delimiter() {
        assert_eq!(
            parse_err(")\n").to_string(),
            "expected a statement, found ')' at 1:1"
        );
    }

    #[test]
    fn statement_cannot_start_with_a_literal() {
        assert_eq!(
            parse_err("1 + 2\n").to_string(),
            "expected a statement, found integer literal at 1:1"
        );
    }

    #[test]
    fn indented_block_after_a_simple_statement_is_rejected() {
        assert_eq!(
            parse_err("echo 1\n    echo 2\n").to_string(),
            "expected a statement, found indent at 2:5"
        );
    }

    #[test]
    fn block_statement_must_be_followed_by_a_newline() {
        assert_eq!(
            parse_err("when ok echo 1\n").to_string(),
            "expected end of line, found 'echo' at 1:9"
        );
    }

    #[test]
    fn each_requires_in() {
        assert_eq!(
            parse_err("each i 5\n    echo 1\n").to_string(),
            "expected 'in', found integer literal at 1:8"
        );
    }
}
