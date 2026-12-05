//! Static checks that run before a program is executed.
//!
//! The checker reports *every* problem it can prove statically instead of
//! stopping at the first one (see `docs/DECISIONS.md` D23), so `nova check`
//! shows all violations at once:
//!
//! * `stop` or `next` outside a loop, and `yield` outside a `craft`;
//! * assignment to a `core` binding that is visible statically;
//! * a call to a `craft` declared in the same file with the wrong number of
//!   arguments;
//! * a variable initializer whose statically known type does not match its
//!   annotation.
//!
//! Anything the checker cannot prove is left to the interpreter, which
//! repeats the checks with concrete values (see D23).

use std::collections::HashMap;

use crate::error::{NovaError, Pos};
use crate::parser::{
    Assign, AssignTarget, BinaryOp, Binding, Each, Expr, ExprKind, FuncDecl, Program, Stmt,
    StmtKind, TypeName, UnaryOp, VarDecl, When, While,
};

/// What the checker knows about a binding.
#[derive(Debug, Clone, Copy)]
struct VarInfo {
    /// `Spark` bindings may be reassigned, `Core` bindings may not.
    binding: Binding,
    /// The type of the binding when it can be derived statically.
    ty: Option<TypeName>,
}

/// The signature of a `craft` defined in the file being checked.
#[derive(Debug, Clone, Copy)]
struct FuncInfo {
    arity: usize,
    ret: Option<TypeName>,
}

/// Walks a program once and collects every check error it finds.
#[derive(Debug, Default)]
struct Checker {
    errors: Vec<NovaError>,
    funcs: HashMap<String, FuncInfo>,
    globals: HashMap<String, VarInfo>,
    scopes: Vec<HashMap<String, VarInfo>>,
    loop_depth: usize,
    func_depth: usize,
}

/// Runs every static check on `program` and returns all errors found.
///
/// An empty result means the program passed the checks; the interpreter may
/// still fail at run time.
pub fn check(program: &Program) -> Vec<NovaError> {
    Checker::default().run(program)
}

impl Checker {
    fn run(mut self, program: &Program) -> Vec<NovaError> {
        self.collect_functions(&program.stmts);
        self.collect_globals(&program.stmts);
        self.check_stmts(&program.stmts);
        self.errors
    }

    // --- collection pass -----------------------------------------------

    /// Registers every `craft` so that a call may be checked before its
    /// declaration is reached (and so recursion resolves).
    fn collect_functions(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            match &stmt.kind {
                StmtKind::FuncDecl(decl) => {
                    self.funcs.insert(
                        decl.name.clone(),
                        FuncInfo {
                            arity: decl.params.len(),
                            ret: decl.ret,
                        },
                    );
                    self.collect_functions(&decl.body);
                }
                StmtKind::When(when) => {
                    for branch in &when.branches {
                        self.collect_functions(&branch.body);
                    }
                    if let Some(body) = &when.otherwise {
                        self.collect_functions(body);
                    }
                }
                StmtKind::While(while_stmt) => self.collect_functions(&while_stmt.body),
                StmtKind::Each(each) => self.collect_functions(&each.body),
                _ => {}
            }
        }
    }

    /// Records the top-level bindings, so that a `craft` body can see all
    /// global names regardless of the order of the declarations.
    fn collect_globals(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            if let StmtKind::VarDecl(decl) = &stmt.kind {
                self.globals.insert(
                    decl.name.clone(),
                    VarInfo {
                        binding: decl.binding,
                        ty: decl.ty,
                    },
                );
            }
        }
    }

    // --- scopes --------------------------------------------------------

    /// Opens a local block scope.
    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    /// Closes the innermost block scope.
    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    /// Declares `name` in the innermost block, or globally when no block is
    /// open.
    fn declare(&mut self, name: String, info: VarInfo) {
        match self.scopes.last_mut() {
            Some(scope) => {
                scope.insert(name, info);
            }
            None => {
                self.globals.insert(name, info);
            }
        }
    }

    /// Finds a visible binding: blocks first, then globals.
    fn lookup(&self, name: &str) -> Option<VarInfo> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.get(name) {
                return Some(*info);
            }
        }
        self.globals.get(name).copied()
    }

    fn error(&mut self, pos: Pos, message: impl Into<String>) {
        self.errors.push(NovaError::new(pos, message));
    }

    // --- statements ----------------------------------------------------

    fn check_stmts(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            self.check_stmt(stmt);
        }
    }

    /// Checks a statement list in a fresh block scope.
    fn check_scoped(&mut self, stmts: &[Stmt]) {
        self.push_scope();
        self.check_stmts(stmts);
        self.pop_scope();
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::VarDecl(decl) => self.check_var_decl(decl),
            StmtKind::FuncDecl(decl) => self.check_func_decl(decl),
            StmtKind::Assign(assign) => self.check_assign(stmt.pos, assign),
            StmtKind::Call(expr) => self.check_expr(expr),
            StmtKind::Yield(expr) => {
                if self.func_depth == 0 {
                    self.error(stmt.pos, "yield outside of a craft");
                }
                self.check_expr(expr);
            }
            StmtKind::Echo(expr) => self.check_expr(expr),
            StmtKind::When(when) => self.check_when(when),
            StmtKind::While(while_stmt) => self.check_while(while_stmt),
            StmtKind::Each(each) => self.check_each(each),
            StmtKind::Stop => {
                if self.loop_depth == 0 {
                    self.error(stmt.pos, "stop outside of a loop");
                }
            }
            StmtKind::Next => {
                if self.loop_depth == 0 {
                    self.error(stmt.pos, "next outside of a loop");
                }
            }
        }
    }

    fn check_var_decl(&mut self, decl: &VarDecl) {
        self.check_expr(&decl.value);
        let inferred = self.static_type(&decl.value);
        if let (Some(expected), Some(actual)) = (decl.ty, inferred) {
            if expected != actual {
                self.error(
                    decl.value.pos,
                    format!(
                        "'{}' is declared as {} but initialized with {}",
                        decl.name,
                        expected.as_str(),
                        actual.as_str()
                    ),
                );
            }
        }
        self.declare(
            decl.name.clone(),
            VarInfo {
                binding: decl.binding,
                ty: decl.ty.or(inferred),
            },
        );
    }

    fn check_assign(&mut self, pos: Pos, assign: &Assign) {
        self.check_expr(&assign.value);
        match &assign.target {
            AssignTarget::Name(name) => {
                if let Some(info) = self.lookup(name) {
                    if info.binding == Binding::Core {
                        self.error(pos, format!("cannot assign to core variable '{name}'"));
                    }
                }
            }
            AssignTarget::Index { target, index } => {
                self.check_expr(target);
                self.check_expr(index);
            }
        }
    }

    /// A function body runs with its parameters and the globals in scope,
    /// never with the caller's locals (see D7).
    fn check_func_decl(&mut self, decl: &FuncDecl) {
        let saved_scopes = std::mem::take(&mut self.scopes);
        let saved_loop_depth = self.loop_depth;
        self.loop_depth = 0;
        self.func_depth += 1;
        self.push_scope();
        for param in &decl.params {
            self.declare(
                param.name.clone(),
                VarInfo {
                    binding: Binding::Spark,
                    ty: Some(param.ty),
                },
            );
        }
        self.check_stmts(&decl.body);
        self.func_depth -= 1;
        self.loop_depth = saved_loop_depth;
        self.scopes = saved_scopes;
    }

    fn check_when(&mut self, when: &When) {
        for branch in &when.branches {
            self.check_expr(&branch.cond);
            self.check_scoped(&branch.body);
        }
        if let Some(body) = &when.otherwise {
            self.check_scoped(body);
        }
    }

    fn check_while(&mut self, while_stmt: &While) {
        self.check_expr(&while_stmt.cond);
        self.loop_depth += 1;
        self.check_scoped(&while_stmt.body);
        self.loop_depth -= 1;
    }

    fn check_each(&mut self, each: &Each) {
        self.check_expr(&each.iter);
        self.loop_depth += 1;
        self.push_scope();
        self.declare(
            each.name.clone(),
            VarInfo {
                binding: Binding::Spark,
                ty: None,
            },
        );
        self.check_stmts(&each.body);
        self.pop_scope();
        self.loop_depth -= 1;
    }

    // --- expressions ---------------------------------------------------

    /// Walks an expression, checking every call it contains.
    fn check_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Str(_)
            | ExprKind::Bool(_)
            | ExprKind::Name(_) => {}
            ExprKind::Unary { operand, .. } => self.check_expr(operand),
            ExprKind::Binary { left, right, .. } => {
                self.check_expr(left);
                self.check_expr(right);
            }
            ExprKind::Call { callee, args } => {
                self.check_expr(callee);
                for arg in args {
                    self.check_expr(arg);
                }
                self.check_call(expr.pos, callee, args);
            }
            ExprKind::List(items) => {
                for item in items {
                    self.check_expr(item);
                }
            }
            ExprKind::Index { target, index } => {
                self.check_expr(target);
                self.check_expr(index);
            }
        }
    }

    /// Verifies the argument count of a call to a `craft` from this file.
    /// Unknown callees (built-ins, names only known at run time) are left to
    /// the interpreter.
    fn check_call(&mut self, pos: Pos, callee: &Expr, args: &[Expr]) {
        let ExprKind::Name(name) = &callee.kind else {
            return;
        };
        let Some(info) = self.funcs.get(name).copied() else {
            return;
        };
        if info.arity != args.len() {
            self.error(
                pos,
                format!(
                    "function '{}' expects {} argument(s), found {}",
                    name,
                    info.arity,
                    args.len()
                ),
            );
        }
    }

    // --- static types --------------------------------------------------

    /// The type of an expression when it can be derived without running the
    /// program, or `None` when it is only known at run time.
    fn static_type(&self, expr: &Expr) -> Option<TypeName> {
        match &expr.kind {
            ExprKind::Int(_) => Some(TypeName::Int),
            ExprKind::Float(_) => Some(TypeName::Float),
            ExprKind::Str(_) => Some(TypeName::String),
            ExprKind::Bool(_) => Some(TypeName::Bool),
            ExprKind::Name(name) => self.lookup(name).and_then(|info| info.ty),
            ExprKind::Unary { op, operand } => self.unary_type(*op, operand),
            ExprKind::Binary { op, left, right } => self.binary_type(*op, left, right),
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Name(name) => {
                    if let Some(info) = self.funcs.get(name) {
                        info.ret
                    } else if name == "len" {
                        // `len` is a built-in that always yields an int.
                        Some(TypeName::Int)
                    } else {
                        None
                    }
                }
                _ => None,
            },
            ExprKind::List(_) => Some(TypeName::List),
            // The element type of a list is not tracked, so indexing has no
            // statically known type.
            ExprKind::Index { .. } => None,
        }
    }

    fn unary_type(&self, op: UnaryOp, operand: &Expr) -> Option<TypeName> {
        match op {
            UnaryOp::Not => Some(TypeName::Bool),
            UnaryOp::Neg => match self.static_type(operand)? {
                TypeName::Int => Some(TypeName::Int),
                TypeName::Float => Some(TypeName::Float),
                TypeName::Bool | TypeName::String | TypeName::List => None,
            },
        }
    }

    fn binary_type(&self, op: BinaryOp, left: &Expr, right: &Expr) -> Option<TypeName> {
        match op {
            BinaryOp::And | BinaryOp::Or => Some(TypeName::Bool),
            BinaryOp::Eq
            | BinaryOp::Ne
            | BinaryOp::Lt
            | BinaryOp::Gt
            | BinaryOp::Le
            | BinaryOp::Ge => Some(TypeName::Bool),
            BinaryOp::Add => match (self.static_type(left)?, self.static_type(right)?) {
                (TypeName::Int, TypeName::Int) => Some(TypeName::Int),
                (TypeName::String, TypeName::String) => Some(TypeName::String),
                (TypeName::Int | TypeName::Float, TypeName::Int | TypeName::Float) => {
                    Some(TypeName::Float)
                }
                _ => None,
            },
            // `-`, `*` and `/` mix int and float into a float, `int / int`
            // stays an int (truncating division, D25).
            BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                match (self.static_type(left)?, self.static_type(right)?) {
                    (TypeName::Int, TypeName::Int) => Some(TypeName::Int),
                    (TypeName::Int | TypeName::Float, TypeName::Int | TypeName::Float) => {
                        Some(TypeName::Float)
                    }
                    _ => None,
                }
            }
            // `%` exists for ints only (D25).
            BinaryOp::Rem => match (self.static_type(left)?, self.static_type(right)?) {
                (TypeName::Int, TypeName::Int) => Some(TypeName::Int),
                _ => None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenize;
    use crate::parser::parse;

    /// Parses `src` and runs the checks, panicking if it does not parse.
    fn errors(src: &str) -> Vec<NovaError> {
        let tokens = match tokenize(src) {
            Ok(tokens) => tokens,
            Err(err) => panic!("unexpected lexer error: {err}"),
        };
        let program = match parse(&tokens) {
            Ok(program) => program,
            Err(err) => panic!("unexpected parse error: {err}"),
        };
        check(&program)
    }

    /// Asserts that `src` passes every check.
    fn assert_clean(src: &str) {
        let found = errors(src);
        assert!(found.is_empty(), "expected no errors, found {found:?}");
    }

    /// `message at line:col` for each error, in reporting order.
    fn messages(src: &str) -> Vec<String> {
        errors(src)
            .into_iter()
            .map(|err| format!("{} at {}", err.msg, err.pos))
            .collect()
    }

    // --- loops and yield -----------------------------------------------

    #[test]
    fn stop_and_next_need_a_loop() {
        assert_eq!(messages("stop\n"), vec!["stop outside of a loop at 1:1"]);
        assert_eq!(messages("next\n"), vec!["next outside of a loop at 1:1"]);
    }

    #[test]
    fn stop_and_next_inside_a_loop_are_allowed() {
        assert_clean("spark i = 0\nwhile i < 3\n    i = i + 1\n    next\n    stop\n");
        assert_clean("each i in range(3)\n    when i == 1\n        next\n    stop\n");
    }

    #[test]
    fn yield_needs_a_craft() {
        assert_eq!(
            messages("yield 1\n"),
            vec!["yield outside of a craft at 1:1"]
        );
    }

    #[test]
    fn yield_inside_a_craft_is_allowed() {
        assert_clean("craft f() int\n    yield 1\n");
        assert_clean("craft f() int\n    when true\n        yield 1\n");
        assert_clean("craft f() int\n    while true\n        yield 1\n");
    }

    #[test]
    fn a_loop_does_not_make_yield_legal_at_top_level() {
        assert_eq!(
            messages("while true\n    yield 1\n"),
            vec!["yield outside of a craft at 2:5"]
        );
    }

    // --- core assignment -----------------------------------------------

    #[test]
    fn assigning_to_core_is_rejected() {
        assert_eq!(
            messages("core x = 1\nx = 2\n"),
            vec!["cannot assign to core variable 'x' at 2:1"]
        );
    }

    #[test]
    fn assigning_to_core_from_a_nested_block_is_rejected() {
        assert_eq!(
            messages("core x = 1\nwhen true\n    x = 2\n"),
            vec!["cannot assign to core variable 'x' at 3:5"]
        );
    }

    #[test]
    fn assigning_to_core_from_a_function_is_rejected() {
        assert_eq!(
            messages("core x = 1\ncraft f()\n    x = 2\n"),
            vec!["cannot assign to core variable 'x' at 3:5"]
        );
    }

    #[test]
    fn assigning_to_spark_is_allowed() {
        assert_clean("spark x = 1\nx = 2\n");
    }

    #[test]
    fn assigning_to_an_unknown_name_is_left_to_runtime() {
        assert_clean("x = 1\n");
    }

    #[test]
    fn a_parameter_shadows_a_core_global() {
        assert_clean("core x = 1\ncraft f(x int) int\n    x = 2\n    yield x\n");
    }

    // --- call arity ----------------------------------------------------

    #[test]
    fn wrong_argument_count_is_rejected() {
        let src = "craft add(a int, b int) int\n    yield a + b\necho add(1)\n";
        assert_eq!(
            messages(src),
            vec!["function 'add' expects 2 argument(s), found 1 at 3:6"]
        );
    }

    #[test]
    fn calls_before_the_declaration_are_checked() {
        let src = "echo f()\ncraft f(a int) int\n    yield a\n";
        assert_eq!(
            messages(src),
            vec!["function 'f' expects 1 argument(s), found 0 at 1:6"]
        );
    }

    #[test]
    fn recursion_and_matching_calls_are_allowed() {
        assert_clean("craft fib(n int) int\n    when n < 2\n        yield n\n    yield fib(n - 1) + fib(n - 2)\necho fib(10)\n");
    }

    #[test]
    fn calls_to_unknown_names_are_left_to_runtime() {
        assert_clean("echo nope()\n");
        assert_clean("each i in range(3)\n    echo i\n");
    }

    // --- initializer types ---------------------------------------------

    #[test]
    fn a_literal_initializer_must_match_the_annotation() {
        assert_clean("spark x int = 1\n");
        assert_eq!(
            messages("spark x int = 1.0\n"),
            vec!["'x' is declared as int but initialized with float at 1:15"]
        );
        assert_eq!(
            messages("spark s bool = \"hi\"\n"),
            vec!["'s' is declared as bool but initialized with string at 1:16"]
        );
    }

    #[test]
    fn computed_initializers_are_checked_when_their_type_is_known() {
        assert_clean("spark x int = 1 + 2\n");
        assert_eq!(
            messages("spark x float = 1 / 2\n"),
            vec!["'x' is declared as float but initialized with int at 1:17"]
        );
        assert_eq!(
            messages("spark x int = 1.5 + 1.5\n"),
            vec!["'x' is declared as int but initialized with float at 1:15"]
        );
    }

    #[test]
    fn an_unknown_initializer_type_is_left_to_runtime() {
        // `value()` has no return annotation, so its type is unknown here.
        assert_clean("craft value()\n    yield 1.5\nspark x int = value()\n");
    }

    // --- collecting every error ----------------------------------------

    #[test]
    fn all_errors_are_collected() {
        assert_eq!(
            messages("stop\nyield 1\nnext\n"),
            vec![
                "stop outside of a loop at 1:1",
                "yield outside of a craft at 2:1",
                "next outside of a loop at 3:1",
            ]
        );
    }

    #[test]
    fn the_sample_program_passes_every_check() {
        let src = "core PI = 3.14\nspark count int = 0\nspark name = \"Nova\"\n\ncraft add(a int, b int) int\n    yield a + b\n\nspark total = 0\neach i in range(5)\n    total = total + i\n\nwhen total > 5\n    echo \"big\"\notherwise when total > 2\n    echo \"medium\"\notherwise\n    echo \"small\"\n\nspark n = 0\nwhile n < 3\n    n = n + 1\n    when n == 2\n        next\n\necho add(2, 3)\n";
        assert_clean(src);
    }

    // --- lists ---------------------------------------------------------

    #[test]
    fn a_list_annotation_matches_a_list_literal() {
        assert_clean("spark xs list = [1, 2]\n");
        assert_clean("spark xs list = []\n");
    }

    #[test]
    fn a_list_annotation_rejects_a_non_list_initializer() {
        assert_eq!(
            messages("spark xs list = 1\n"),
            vec!["'xs' is declared as list but initialized with int at 1:17"]
        );
    }

    #[test]
    fn indexing_and_index_assignment_are_checked_recursively() {
        assert_clean("spark xs = [1, 2]\nxs[0] = xs[1]\necho xs[0]\n");
        // An arity error inside the index is still reported.
        assert_eq!(
            messages("craft f(a int) int\n    yield a\nspark xs = [1]\nxs[f()] = 0\n"),
            vec!["function 'f' expects 1 argument(s), found 0 at 4:4"]
        );
    }

    #[test]
    fn index_assignment_to_a_core_binding_is_not_reported() {
        // Element assignment mutates the list, not the binding, so the core
        // check does not apply.
        assert_clean("core xs = [1, 2]\nxs[0] = 9\n");
    }
}
