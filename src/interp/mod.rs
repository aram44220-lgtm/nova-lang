//! Nova interpreter: a tree-walking evaluator for the MVP AST.
//!
//! The evaluator is split into small pieces: [`Interpreter::eval`] handles
//! expressions, [`Interpreter::exec_block`] runs statements, and control
//! flow is expressed with [`Flow`] values instead of panics. Runtime
//! errors always carry the [`Pos`] of the AST node that caused them and
//! their message starts with `runtime error: ` (see `docs/DECISIONS.md`
//! D21 and D24).
//!
//! Semantics (values, arithmetic, diagnostics, iterators) live in
//! [`crate::runtime`] and [`crate::value`], shared with the bytecode
//! [`crate::vm`], so both engines behave identically.

mod env;

pub use crate::value::Value;

use std::io::Write;
use std::rc::Rc;

use crate::error::{NovaError, Pos};
use crate::parser::{
    Assign, AssignTarget, BinaryOp, Binding, Each, Expr, ExprKind, FuncDecl, Program, Stmt,
    StmtKind, UnaryOp, VarDecl, When, While,
};
use crate::runtime::{
    apply_binary, index_get, index_set, length, logical_not, negate, push, range_from_args,
    require_bool, IntRange,
};

use env::{AssignError, Env, Flow};

/// Builds a runtime error at `pos`.
fn runtime(pos: Pos, message: impl Into<String>) -> NovaError {
    crate::runtime::runtime(pos, message)
}

/// Tree-walking evaluator. The interpreter owns the global variables and
/// the function table, so a REPL can reuse one instance across inputs.
#[derive(Debug, Default)]
pub struct Interpreter {
    env: Env,
}

/// The sequence an `each` statement can walk: an int range or the Unicode
/// scalar values of a string.
enum Iterable {
    Range(IntRange),
    Chars { chars: Vec<char>, index: usize },
}

impl Iterable {
    fn next_value(&mut self) -> Option<Value> {
        match self {
            Iterable::Range(range) => range.next_value().map(Value::Int),
            Iterable::Chars { chars, index } => {
                let ch = *chars.get(*index)?;
                *index += 1;
                Some(Value::Str(ch.to_string()))
            }
        }
    }
}

impl Interpreter {
    pub fn new() -> Self {
        Self { env: Env::new() }
    }

    /// Executes a whole program, writing `echo` output to `out`.
    pub fn execute(&mut self, program: &Program, out: &mut dyn Write) -> Result<(), NovaError> {
        self.register_functions(&program.stmts);
        self.exec_block(&program.stmts, out)?;
        Ok(())
    }

    /// Registers every top-level `craft` before execution so that
    /// declarations may appear after their first call (and so recursion
    /// always resolves).
    fn register_functions(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            if let StmtKind::FuncDecl(decl) = &stmt.kind {
                self.env.define_fn(decl.clone());
            }
        }
    }

    // --- statements ----------------------------------------------------

    /// Runs statements in order, stopping early when one of them changes
    /// the flow of control.
    fn exec_block(&mut self, stmts: &[Stmt], out: &mut dyn Write) -> Result<Flow, NovaError> {
        for stmt in stmts {
            match self.exec_stmt(stmt, out)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    /// Runs a statement list in a fresh local scope.
    fn exec_scoped(&mut self, stmts: &[Stmt], out: &mut dyn Write) -> Result<Flow, NovaError> {
        self.env.push_scope();
        let result = self.exec_block(stmts, out);
        self.env.pop_scope();
        result
    }

    fn exec_stmt(&mut self, stmt: &Stmt, out: &mut dyn Write) -> Result<Flow, NovaError> {
        match &stmt.kind {
            StmtKind::VarDecl(decl) => {
                self.exec_var_decl(decl, stmt.pos, out)?;
                Ok(Flow::Normal)
            }
            StmtKind::FuncDecl(decl) => {
                self.env.define_fn(decl.clone());
                Ok(Flow::Normal)
            }
            StmtKind::Assign(assign) => {
                self.exec_assign(assign, stmt.pos, out)?;
                Ok(Flow::Normal)
            }
            StmtKind::Call(expr) => {
                self.eval(expr, out)?;
                Ok(Flow::Normal)
            }
            StmtKind::Yield(expr) => {
                let value = self.eval(expr, out)?;
                Ok(Flow::Yield(value))
            }
            StmtKind::Echo(expr) => {
                self.exec_echo(expr, stmt.pos, out)?;
                Ok(Flow::Normal)
            }
            StmtKind::When(when) => self.exec_when(when, out),
            StmtKind::While(while_stmt) => self.exec_while(while_stmt, out),
            StmtKind::Each(each) => self.exec_each(each, out),
            StmtKind::Stop => Ok(Flow::Stop),
            StmtKind::Next => Ok(Flow::Next),
        }
    }

    fn exec_var_decl(
        &mut self,
        decl: &VarDecl,
        pos: Pos,
        out: &mut dyn Write,
    ) -> Result<(), NovaError> {
        let value = self.eval(&decl.value, out)?;
        if let Some(ty) = decl.ty {
            if !value.matches_type(ty) {
                return Err(runtime(
                    pos,
                    format!(
                        "'{}' is declared as {} but initialized with {}",
                        decl.name,
                        ty.as_str(),
                        value.type_name()
                    ),
                ));
            }
        }
        let mutable = decl.binding == Binding::Spark;
        self.env.declare(&decl.name, value, mutable);
        Ok(())
    }

    fn exec_assign(
        &mut self,
        assign: &Assign,
        pos: Pos,
        out: &mut dyn Write,
    ) -> Result<(), NovaError> {
        match &assign.target {
            AssignTarget::Name(name) => {
                let value = self.eval(&assign.value, out)?;
                match self.env.assign(name, value) {
                    Ok(()) => Ok(()),
                    Err(AssignError::Unknown) => {
                        Err(runtime(pos, format!("unknown name '{name}'")))
                    }
                    Err(AssignError::Immutable) => Err(runtime(
                        pos,
                        format!("cannot assign to core variable '{name}'"),
                    )),
                }
            }
            AssignTarget::Index { target, index } => {
                let container = self.eval(target, out)?;
                let index = self.eval(index, out)?;
                let value = self.eval(&assign.value, out)?;
                index_set(&container, &index, value, pos)
            }
        }
    }

    fn exec_echo(&mut self, expr: &Expr, pos: Pos, out: &mut dyn Write) -> Result<(), NovaError> {
        let value = self.eval(expr, out)?;
        writeln!(out, "{value}").map_err(|err| runtime(pos, format!("cannot write output: {err}")))
    }

    fn exec_when(&mut self, when: &When, out: &mut dyn Write) -> Result<Flow, NovaError> {
        for branch in &when.branches {
            let condition = self.eval(&branch.cond, out)?;
            if require_bool(condition, branch.cond.pos, "when condition")? {
                return self.exec_scoped(&branch.body, out);
            }
        }
        match &when.otherwise {
            Some(body) => self.exec_scoped(body, out),
            None => Ok(Flow::Normal),
        }
    }

    fn exec_while(&mut self, while_stmt: &While, out: &mut dyn Write) -> Result<Flow, NovaError> {
        loop {
            let condition = self.eval(&while_stmt.cond, out)?;
            if !require_bool(condition, while_stmt.cond.pos, "while condition")? {
                break;
            }
            let flow = self.exec_scoped(&while_stmt.body, out)?;
            match flow {
                Flow::Normal | Flow::Next => continue,
                Flow::Stop => break,
                Flow::Yield(value) => return Ok(Flow::Yield(value)),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_each(&mut self, each: &Each, out: &mut dyn Write) -> Result<Flow, NovaError> {
        let mut iterable = self.eval_iterable(&each.iter, out)?;
        while let Some(value) = iterable.next_value() {
            self.env.push_scope();
            self.env.declare(&each.name, value, true);
            let flow = self.exec_block(&each.body, out);
            self.env.pop_scope();
            match flow? {
                Flow::Normal | Flow::Next => continue,
                Flow::Stop => break,
                Flow::Yield(value) => return Ok(Flow::Yield(value)),
            }
        }
        Ok(Flow::Normal)
    }

    /// Turns the iterable expression of an `each` into a sequence.
    fn eval_iterable(&mut self, expr: &Expr, out: &mut dyn Write) -> Result<Iterable, NovaError> {
        if let ExprKind::Call { callee, args } = &expr.kind {
            if let ExprKind::Name(name) = &callee.kind {
                if name == "range" {
                    let values = self.eval_args(args, out)?;
                    // `range_from_args` reports bare messages; add the
                    // `runtime error: ` prefix every runtime error carries.
                    let range = range_from_args(&values, expr.pos)
                        .map_err(|err| runtime(expr.pos, err.msg))?;
                    return Ok(Iterable::Range(range));
                }
            }
        }
        match self.eval(expr, out)? {
            Value::Str(text) => Ok(Iterable::Chars {
                chars: text.chars().collect(),
                index: 0,
            }),
            other => Err(runtime(
                expr.pos,
                format!("cannot iterate over {}", other.type_name()),
            )),
        }
    }

    // --- expressions ---------------------------------------------------

    fn eval(&mut self, expr: &Expr, out: &mut dyn Write) -> Result<Value, NovaError> {
        match &expr.kind {
            ExprKind::Int(value) => Ok(Value::Int(*value)),
            ExprKind::Float(value) => Ok(Value::Float(*value)),
            ExprKind::Str(value) => Ok(Value::Str(value.clone())),
            ExprKind::Bool(value) => Ok(Value::Bool(*value)),
            ExprKind::Name(name) => self.eval_name(name, expr.pos),
            ExprKind::Unary { op, operand } => self.eval_unary(*op, operand, expr.pos, out),
            ExprKind::Binary { op, left, right } => {
                self.eval_binary(*op, left, right, expr.pos, out)
            }
            ExprKind::Call { callee, args } => self.eval_call(callee, args, expr.pos, out),
            ExprKind::List(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.eval(item, out)?);
                }
                Ok(Value::list(values))
            }
            ExprKind::Index { target, index } => {
                let container = self.eval(target, out)?;
                let index = self.eval(index, out)?;
                index_get(&container, &index, expr.pos)
            }
        }
    }

    fn eval_name(&self, name: &str, pos: Pos) -> Result<Value, NovaError> {
        match self.env.lookup(name) {
            Some(slot) => Ok(slot.value.clone()),
            None => Err(runtime(pos, format!("unknown name '{name}'"))),
        }
    }

    fn eval_unary(
        &mut self,
        op: UnaryOp,
        operand: &Expr,
        pos: Pos,
        out: &mut dyn Write,
    ) -> Result<Value, NovaError> {
        let value = self.eval(operand, out)?;
        match op {
            UnaryOp::Not => logical_not(value, pos),
            UnaryOp::Neg => negate(value, pos),
        }
    }

    fn eval_binary(
        &mut self,
        op: BinaryOp,
        left: &Expr,
        right: &Expr,
        pos: Pos,
        out: &mut dyn Write,
    ) -> Result<Value, NovaError> {
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            return self.eval_logical(op, left, right, out);
        }
        let left_value = self.eval(left, out)?;
        let right_value = self.eval(right, out)?;
        apply_binary(op, left_value, right_value, pos)
    }

    /// `and`/`or` with short-circuit evaluation; both operands must be
    /// bool.
    fn eval_logical(
        &mut self,
        op: BinaryOp,
        left: &Expr,
        right: &Expr,
        out: &mut dyn Write,
    ) -> Result<Value, NovaError> {
        // `or` short-circuits on `true`, `and` on `false`.
        let short_circuit = op == BinaryOp::Or;
        let left_value = self.eval(left, out)?;
        let context = format!("operand of '{}'", op.as_str());
        let left_bool = require_bool(left_value, left.pos, &context)?;
        if left_bool == short_circuit {
            return Ok(Value::Bool(short_circuit));
        }
        let right_value = self.eval(right, out)?;
        let right_bool = require_bool(right_value, right.pos, &context)?;
        Ok(Value::Bool(right_bool))
    }

    fn eval_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        pos: Pos,
        out: &mut dyn Write,
    ) -> Result<Value, NovaError> {
        let name = match &callee.kind {
            ExprKind::Name(name) => name.clone(),
            _ => return Err(runtime(callee.pos, "this expression is not callable")),
        };
        if name == "range" {
            return Err(runtime(
                pos,
                "'range' can only be used as the iterable of 'each'",
            ));
        }
        let function = match self.env.function(&name) {
            Some(function) => function,
            // A user `craft` always wins over a built-in of the same name.
            None => return self.call_builtin(&name, args, pos, out),
        };
        if args.len() != function.params.len() {
            return Err(runtime(
                pos,
                format!(
                    "function '{}' expects {} argument(s), found {}",
                    name,
                    function.params.len(),
                    args.len()
                ),
            ));
        }
        let mut values = Vec::with_capacity(args.len());
        for (param, arg) in function.params.iter().zip(args) {
            let value = self.eval(arg, out)?;
            if !value.matches_type(param.ty) {
                return Err(runtime(
                    pos,
                    format!(
                        "argument '{}' of '{}' expects {}, found {}",
                        param.name,
                        name,
                        param.ty.as_str(),
                        value.type_name()
                    ),
                ));
            }
            values.push(value);
        }
        self.call(&function, values, pos, out)
    }

    /// Evaluates a list of expressions (used for `range(...)` arguments).
    fn eval_args(&mut self, args: &[Expr], out: &mut dyn Write) -> Result<Vec<Value>, NovaError> {
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.eval(arg, out)?);
        }
        Ok(values)
    }

    /// Dispatches a built-in function call. Only reached when no user
    /// `craft` with the same name exists.
    fn call_builtin(
        &mut self,
        name: &str,
        args: &[Expr],
        pos: Pos,
        out: &mut dyn Write,
    ) -> Result<Value, NovaError> {
        match name {
            "len" => {
                if args.len() != 1 {
                    return Err(runtime(
                        pos,
                        format!("len() expects 1 argument, found {}", args.len()),
                    ));
                }
                let value = self.eval(&args[0], out)?;
                length(&value, pos)
            }
            "push" => {
                if args.len() != 2 {
                    return Err(runtime(
                        pos,
                        format!("push() expects 2 arguments, found {}", args.len()),
                    ));
                }
                let list = self.eval(&args[0], out)?;
                let value = self.eval(&args[1], out)?;
                push(&list, value, pos)
            }
            _ => Err(runtime(pos, format!("unknown function '{name}'"))),
        }
    }

    /// Invokes a user function: its body runs with the current local
    /// scopes hidden, so it sees only its parameters and the globals.
    fn call(
        &mut self,
        function: &Rc<FuncDecl>,
        args: Vec<Value>,
        pos: Pos,
        out: &mut dyn Write,
    ) -> Result<Value, NovaError> {
        let saved = self.env.take_scopes();
        self.env.push_scope();
        for (param, value) in function.params.iter().zip(args) {
            self.env.declare(&param.name, value, true);
        }
        let result = self.exec_block(&function.body, out);
        self.env.restore_scopes(saved);
        match result? {
            Flow::Normal => Ok(Value::None),
            Flow::Yield(value) => Ok(value),
            Flow::Stop => Err(runtime(pos, "stop outside of a loop")),
            Flow::Next => Err(runtime(pos, "next outside of a loop")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenize;
    use crate::parser::parse;

    /// Lexes and parses `src`; panics if either step fails.
    fn parse_program(src: &str) -> Program {
        let tokens = match tokenize(src) {
            Ok(tokens) => tokens,
            Err(err) => panic!("unexpected lexer error: {err}"),
        };
        match parse(&tokens) {
            Ok(program) => program,
            Err(err) => panic!("unexpected parse error: {err}"),
        }
    }

    /// Lexes, parses and runs `src`, returning what `echo` printed.
    /// Panics on any error.
    fn run(src: &str) -> String {
        match execute_program(&parse_program(src)) {
            Ok(output) => output,
            Err(err) => panic!("unexpected runtime error: {err}"),
        }
    }

    /// Lexes, parses and runs `src`, expecting a runtime error.
    fn run_err(src: &str) -> NovaError {
        match execute_program(&parse_program(src)) {
            Ok(output) => panic!("expected a runtime error, got output {output:?}"),
            Err(err) => err,
        }
    }

    fn execute_program(program: &Program) -> Result<String, NovaError> {
        let mut out: Vec<u8> = Vec::new();
        Interpreter::new().execute(program, &mut out)?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    #[test]
    fn echo_prints_values_with_a_trailing_newline() {
        assert_eq!(run("echo 42\n"), "42\n");
        assert_eq!(run("echo 3.5\n"), "3.5\n");
        assert_eq!(run("echo true\n"), "true\n");
        assert_eq!(run("echo \"hi\"\n"), "hi\n");
    }

    #[test]
    fn whole_floats_print_with_a_fraction() {
        assert_eq!(run("echo 6.0 / 2.0\n"), "3.0\n");
    }

    #[test]
    fn integer_arithmetic() {
        assert_eq!(run("echo 7 + 3\n"), "10\n");
        assert_eq!(run("echo 7 - 3\n"), "4\n");
        assert_eq!(run("echo 7 * 3\n"), "21\n");
        assert_eq!(run("echo 7 / 2\n"), "3\n");
        assert_eq!(run("echo 7 % 3\n"), "1\n");
    }

    #[test]
    fn integer_division_truncates_toward_zero() {
        assert_eq!(run("echo -7 / 2\n"), "-3\n");
        assert_eq!(run("echo 7 / -2\n"), "-3\n");
    }

    #[test]
    fn integer_remainder_follows_the_dividend() {
        assert_eq!(run("echo -7 % 3\n"), "-1\n");
    }

    #[test]
    fn mixing_int_and_float_yields_float() {
        assert_eq!(run("echo 1 + 2.5\n"), "3.5\n");
        assert_eq!(run("echo 2.5 + 1\n"), "3.5\n");
        assert_eq!(run("echo 3 * 2.0\n"), "6.0\n");
        assert_eq!(run("echo 3.0 - 1\n"), "2.0\n");
    }

    #[test]
    fn division_by_zero_is_a_runtime_error() {
        let err = run_err("echo 1 / 0\n");
        assert_eq!(err.msg, "runtime error: division by zero");
        // The position of a binary expression is the position of its left
        // operand (`1`), as recorded by the parser.
        assert_eq!(err.pos, Pos::new(1, 6));
    }

    #[test]
    fn float_division_by_zero_is_a_runtime_error() {
        let err = run_err("echo 1.0 / 0.0\n");
        assert_eq!(err.msg, "runtime error: division by zero");
    }

    #[test]
    fn modulo_by_zero_is_a_runtime_error() {
        let err = run_err("echo 1 % 0\n");
        assert_eq!(err.msg, "runtime error: modulo by zero");
    }

    #[test]
    fn modulo_is_not_defined_for_float() {
        let err = run_err("echo 5.0 % 2.0\n");
        assert_eq!(err.msg, "runtime error: '%' is not defined for float");
    }

    #[test]
    fn integer_overflow_is_a_runtime_error() {
        let err = run_err("echo 9223372036854775807 + 1\n");
        assert_eq!(err.msg, "runtime error: integer overflow");
    }

    #[test]
    fn plus_concatenates_strings() {
        assert_eq!(run("echo \"ab\" + \"cd\"\n"), "abcd\n");
    }

    #[test]
    fn adding_a_string_and_a_number_is_an_error() {
        let err = run_err("echo \"a\" + 1\n");
        assert_eq!(err.msg, "runtime error: cannot apply '+' to string and int");
    }

    #[test]
    fn comparisons_allow_int_and_float_mixing() {
        assert_eq!(run("echo 1 < 1.5\n"), "true\n");
        assert_eq!(run("echo 2.0 == 2\n"), "true\n");
        assert_eq!(run("echo 3 >= 3.0\n"), "true\n");
    }

    #[test]
    fn comparing_different_types_is_an_error() {
        let err = run_err("echo 1 == \"a\"\n");
        assert_eq!(err.msg, "runtime error: cannot compare int with string");
    }

    #[test]
    fn strings_compare_lexicographically() {
        assert_eq!(run("echo \"abc\" < \"abd\"\n"), "true\n");
        assert_eq!(run("echo \"abc\" == \"abc\"\n"), "true\n");
    }

    #[test]
    fn booleans_and_none_compare_by_equality() {
        assert_eq!(run("echo true == false\n"), "false\n");
        assert_eq!(run("echo true != false\n"), "true\n");
    }

    #[test]
    fn and_or_short_circuit() {
        // If `and` did not short-circuit, the division by zero would fire.
        assert_eq!(run("echo false and 1 / 0 == 0\n"), "false\n");
        assert_eq!(run("echo true or 1 / 0 == 0\n"), "true\n");
    }

    #[test]
    fn and_or_require_bools() {
        let err = run_err("echo 1 and true\n");
        assert_eq!(
            err.msg,
            "runtime error: operand of 'and' must be bool, found int"
        );
    }

    #[test]
    fn not_negates_a_bool() {
        assert_eq!(run("echo not true\n"), "false\n");
        assert_eq!(run("echo not (1 == 2)\n"), "true\n");
    }

    #[test]
    fn not_requires_a_bool() {
        let err = run_err("echo not 1\n");
        assert_eq!(
            err.msg,
            "runtime error: operand of 'not' must be bool, found int"
        );
    }

    #[test]
    fn unary_minus_negates_numbers() {
        assert_eq!(run("echo -5\n"), "-5\n");
        assert_eq!(run("echo -2.5\n"), "-2.5\n");
    }

    #[test]
    fn unary_minus_requires_a_number() {
        let err = run_err("echo -\"a\"\n");
        assert_eq!(err.msg, "runtime error: cannot negate string");
    }

    #[test]
    fn declarations_check_their_annotation_at_runtime() {
        assert_eq!(run("spark x int = 1\necho x\n"), "1\n");
        // `value()` has no return annotation, so the checker cannot prove the
        // initializer's type; the interpreter reports the mismatch.
        let src = "craft value()\n    yield 1.5\nspark x int = value()\n";
        let err = run_err(src);
        assert_eq!(
            err.msg,
            "runtime error: 'x' is declared as int but initialized with float"
        );
        assert_eq!(err.pos, Pos::new(3, 1));
    }

    #[test]
    fn assigning_to_core_fails_at_runtime() {
        let err = run_err("core x = 1\nx = 2\n");
        assert_eq!(err.msg, "runtime error: cannot assign to core variable 'x'");
        assert_eq!(err.pos, Pos::new(2, 1));
    }

    #[test]
    fn assigning_an_unknown_name_fails() {
        let err = run_err("x = 1\n");
        assert_eq!(err.msg, "runtime error: unknown name 'x'");
    }

    #[test]
    fn reading_an_unknown_name_fails() {
        let err = run_err("echo nope\n");
        assert_eq!(err.msg, "runtime error: unknown name 'nope'");
    }

    #[test]
    fn spark_is_reassignable() {
        assert_eq!(run("spark x = 1\nx = x + 1\necho x\n"), "2\n");
    }

    #[test]
    fn block_locals_shadow_and_do_not_leak() {
        let src = "spark x = 1\nwhen true\n    spark x = 10\n    echo x\necho x\n";
        assert_eq!(run(src), "10\n1\n");
    }

    #[test]
    fn when_otherwise_chain_picks_one_branch() {
        let src = "spark x = 2\nwhen x == 1\n    echo \"one\"\notherwise when x == 2\n    echo \"two\"\notherwise\n    echo \"other\"\n";
        assert_eq!(run(src), "two\n");
        let src = "spark x = 9\nwhen x == 1\n    echo \"one\"\notherwise\n    echo \"other\"\n";
        assert_eq!(run(src), "other\n");
    }

    #[test]
    fn when_condition_must_be_bool() {
        let err = run_err("when 1\n    echo 1\n");
        assert_eq!(
            err.msg,
            "runtime error: when condition must be bool, found int"
        );
    }

    #[test]
    fn while_loops_until_the_condition_is_false() {
        let src = "spark i = 0\nwhile i < 3\n    echo i\n    i = i + 1\n";
        assert_eq!(run(src), "0\n1\n2\n");
    }

    #[test]
    fn stop_leaves_the_loop_and_next_skips_an_iteration() {
        let src = "spark i = 0\nwhile i < 5\n    i = i + 1\n    when i % 2 == 0\n        next\n    when i == 5\n        stop\n    echo i\n";
        assert_eq!(run(src), "1\n3\n");
    }

    #[test]
    fn each_over_range_walks_the_three_forms() {
        assert_eq!(run("each i in range(3)\n    echo i\n"), "0\n1\n2\n");
        assert_eq!(run("each i in range(1, 4)\n    echo i\n"), "1\n2\n3\n");
        assert_eq!(run("each i in range(0, 6, 2)\n    echo i\n"), "0\n2\n4\n");
    }

    #[test]
    fn each_over_a_string_walks_unicode_characters() {
        // Four Cyrillic letters, each one iteration.
        assert_eq!(run("each c in \"нова\"\n    echo c\n"), "н\nо\nв\nа\n");
    }

    #[test]
    fn each_over_a_non_iterable_is_an_error() {
        let err = run_err("each n in 42\n    echo n\n");
        assert_eq!(err.msg, "runtime error: cannot iterate over int");
    }

    #[test]
    fn each_over_range_reports_bad_arguments() {
        let err = run_err("each i in range(0, 3, 0)\n    echo i\n");
        assert_eq!(err.msg, "runtime error: range() step cannot be zero");
        let err = run_err("each i in range(1.5)\n    echo i\n");
        assert_eq!(
            err.msg,
            "runtime error: range() expects int arguments, found float"
        );
    }

    #[test]
    fn range_outside_each_is_an_error() {
        let err = run_err("echo range(3)\n");
        assert_eq!(
            err.msg,
            "runtime error: 'range' can only be used as the iterable of 'each'"
        );
    }

    #[test]
    fn craft_returns_the_yielded_value() {
        let src = "craft double(n int) int\n    yield n * 2\necho double(21)\n";
        assert_eq!(run(src), "42\n");
    }

    #[test]
    fn craft_without_yield_returns_none() {
        let src = "craft noop()\n    spark x = 1\necho noop()\n";
        assert_eq!(run(src), "none\n");
    }

    #[test]
    fn craft_argument_count_is_checked_at_runtime() {
        // Even without a static check, a call with the wrong argument count
        // is rejected when the call is executed.
        let src = "craft add(a int, b int) int\n    yield a + b\necho add(1)\n";
        let err = run_err(src);
        assert_eq!(
            err.msg,
            "runtime error: function 'add' expects 2 argument(s), found 1"
        );
        assert_eq!(err.pos, Pos::new(3, 6));
    }

    #[test]
    fn craft_argument_type_is_checked() {
        let src = "craft add(a int, b int) int\n    yield a + b\necho add(1, 2.0)\n";
        let err = run_err(src);
        assert_eq!(
            err.msg,
            "runtime error: argument 'b' of 'add' expects int, found float"
        );
    }

    #[test]
    fn functions_see_globals_but_not_caller_locals() {
        let src = "core base = 10\ncraft add(x int) int\n    yield x + base\necho add(5)\n";
        assert_eq!(run(src), "15\n");
        // `hidden` is a local of `g`, so the globals-only `f` cannot see it.
        let src = "craft f() int\n    yield hidden\ncraft g() int\n    spark hidden = 1\n    yield f()\necho g()\n";
        let err = run_err(src);
        assert_eq!(err.msg, "runtime error: unknown name 'hidden'");
    }

    #[test]
    fn recursion_works() {
        let src = "craft fib(n int) int\n    when n < 2\n        yield n\n    yield fib(n - 1) + fib(n - 2)\necho fib(10)\n";
        assert_eq!(run(src), "55\n");
    }

    #[test]
    fn yield_escapes_a_loop_inside_a_function() {
        let src = "craft first_even() int\n    each n in range(10)\n        when n % 2 == 0\n            yield n\n    yield -1\necho first_even()\n";
        assert_eq!(run(src), "0\n");
    }

    #[test]
    fn calling_an_unknown_function_is_an_error() {
        let err = run_err("echo nope()\n");
        assert_eq!(err.msg, "runtime error: unknown function 'nope'");
    }
}
