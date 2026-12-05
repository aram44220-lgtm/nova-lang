//! Abstract syntax tree for the Nova MVP.
//!
//! Every statement and every expression carries the [`Pos`] of its first
//! token so that later phases (M3) can report run-time errors at the
//! right place. The grammar these nodes implement is documented in
//! `docs/MVP_GRAMMAR.md`.

use crate::error::Pos;

/// A whole program: the list of top-level statements.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub stmts: Vec<Stmt>,
}

/// One of the type names supported by the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeName {
    Int,
    Float,
    Bool,
    String,
    List,
}

impl TypeName {
    /// Source spelling of the type.
    pub fn as_str(&self) -> &'static str {
        match self {
            TypeName::Int => "int",
            TypeName::Float => "float",
            TypeName::Bool => "bool",
            TypeName::String => "string",
            TypeName::List => "list",
        }
    }
}

/// Mutability of a `spark`/`core` binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    /// `spark` — mutable.
    Spark,
    /// `core` — immutable.
    Core,
}

impl Binding {
    /// Source spelling of the keyword.
    pub fn as_str(&self) -> &'static str {
        match self {
            Binding::Spark => "spark",
            Binding::Core => "core",
        }
    }
}

/// A statement together with the position of its first token.
#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub pos: Pos,
}

impl Stmt {
    pub fn new(kind: StmtKind, pos: Pos) -> Self {
        Self { kind, pos }
    }
}

/// The kind of a [`Stmt`].
#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    /// `spark name [type] = value` or `core name [type] = value`.
    VarDecl(VarDecl),
    /// `craft name(params) [rettype]` followed by an indented block.
    FuncDecl(FuncDecl),
    /// `name = value`.
    Assign(Assign),
    /// A call used for its side effects, e.g. `print(x)`.
    Call(Expr),
    /// `yield expression`.
    Yield(Expr),
    /// `echo expression`.
    Echo(Expr),
    /// `when` / `otherwise when` / `otherwise`.
    When(When),
    /// `while cond` followed by an indented block.
    While(While),
    /// `each name in iterable` followed by an indented block.
    Each(Each),
    /// `stop` — leave the enclosing loop.
    Stop,
    /// `next` — skip to the next iteration of the enclosing loop.
    Next,
}

/// A `spark`/`core` declaration. The initializer is mandatory; the type
/// annotation is optional (see `docs/DECISIONS.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct VarDecl {
    pub binding: Binding,
    pub name: String,
    pub ty: Option<TypeName>,
    pub value: Expr,
}

/// A `craft` function definition.
#[derive(Debug, Clone, PartialEq)]
pub struct FuncDecl {
    pub name: String,
    pub params: Vec<Param>,
    /// Optional return type annotation.
    pub ret: Option<TypeName>,
    pub body: Vec<Stmt>,
}

/// A function parameter. The type annotation is mandatory.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: TypeName,
    pub pos: Pos,
}

/// `name = value` or `name[index] = value`.
#[derive(Debug, Clone, PartialEq)]
pub struct Assign {
    pub target: AssignTarget,
    pub value: Expr,
}

/// What an assignment writes to. The `Index` target keeps the base
/// expression and the subscript, so `a[i] = v` can be evaluated without a
/// dedicated AST node.
#[derive(Debug, Clone, PartialEq)]
pub enum AssignTarget {
    /// `name = value`.
    Name(String),
    /// `target[index] = value`.
    Index { target: Box<Expr>, index: Box<Expr> },
}

/// `when` / `otherwise when` chain with an optional `otherwise` branch.
/// `branches` is never empty; `branches[0]` is the leading `when`.
#[derive(Debug, Clone, PartialEq)]
pub struct When {
    pub branches: Vec<Branch>,
    pub otherwise: Option<Vec<Stmt>>,
}

/// A `when`/`otherwise when` arm.
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub cond: Expr,
    pub body: Vec<Stmt>,
}

/// `while cond` loop.
#[derive(Debug, Clone, PartialEq)]
pub struct While {
    pub cond: Expr,
    pub body: Vec<Stmt>,
}

/// `each name in iterable` loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Each {
    pub name: String,
    pub iter: Expr,
    pub body: Vec<Stmt>,
}

/// An expression together with the position of its first token.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub pos: Pos,
}

impl Expr {
    pub fn new(kind: ExprKind, pos: Pos) -> Self {
        Self { kind, pos }
    }
}

/// The kind of an [`Expr`].
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    /// Decoded string value (escapes already resolved).
    Str(String),
    Bool(bool),
    /// A variable or function name.
    Name(String),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// A list literal: `[a, b, c]` (possibly empty).
    List(Vec<Expr>),
    /// Indexing `target[index]`.
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
}

/// Prefix operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// Arithmetic negation `-x`.
    Neg,
    /// Logical negation `not x`.
    Not,
}

impl UnaryOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            UnaryOp::Neg => "-",
            UnaryOp::Not => "not",
        }
    }
}

/// Infix operators, including the two logical connectives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
}

impl BinaryOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Rem => "%",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Gt => ">",
            BinaryOp::Le => "<=",
            BinaryOp::Ge => ">=",
            BinaryOp::And => "and",
            BinaryOp::Or => "or",
        }
    }

    /// True for `== != < > <= >=`, which may not be chained.
    pub fn is_comparison(&self) -> bool {
        matches!(
            self,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge
        )
    }
}
