//! Bytecode compiler: lowers the AST into stack-machine instructions.
//!
//! The compiler resolves every name while it walks the tree, so the
//! virtual machine ([`crate::vm`]) never has to look a name up in a hash
//! map while a program runs:
//!
//! * a `spark`/`core` declared at the top level becomes a **global slot**;
//! * a declaration inside a block, loop or `craft` becomes a **local
//!   slot** of the enclosing frame;
//! * `stop`/`next` become plain jumps to the loop's exit/next labels.
//!
//! Everything the compiler cannot decide (types, arithmetic, unknown
//! names) is emitted as an instruction that raises the very same
//! [`crate::runtime`] diagnostic the tree-walking interpreter would
//! produce, so both engines stay interchangeable.

use std::collections::HashMap;

use crate::error::Pos;
use crate::parser::{
    Assign, AssignTarget, BinaryOp, Binding, Each, Expr, ExprKind, FuncDecl, Param, Program, Stmt,
    StmtKind, TypeName, UnaryOp, VarDecl, When, While,
};
use crate::value::Value;

/// One instruction: an operation plus the source position it reports in
/// diagnostics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instr {
    pub op: Op,
    pub pos: Pos,
}

/// The instruction set of the stack machine.
///
/// Values are pushed and popped on a single value stack; the arithmetic,
/// comparison and negation ops each pop their operands and push one
/// result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    /// Push `constants[i]`.
    Const(u32),
    /// Discard the top of the stack.
    Pop,

    /// Bind the top of the stack to a global slot.
    DefineGlobal {
        slot: u32,
        mutable: bool,
    },
    /// Push global `slot`; fails with `unknown name` when not yet defined.
    LoadGlobal {
        slot: u32,
        name: u32,
    },
    /// Assign the top of the stack to global `slot`.
    StoreGlobal {
        slot: u32,
        name: u32,
    },
    /// Bind the top of the stack to a local slot of the current frame.
    DefineLocal {
        slot: u32,
        mutable: bool,
    },
    /// Push local `slot` of the current frame.
    LoadLocal(u32),
    /// Assign the top of the stack to local `slot`.
    StoreLocal {
        slot: u32,
        name: u32,
    },
    /// Read a name the compiler could not resolve; fails at run time.
    LoadUnknown(u32),
    /// Assign a name the compiler could not resolve; fails at run time.
    StoreUnknown(u32),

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
    Neg,
    Not,

    /// Replace the top of the stack with its `bool` value, or fail with
    /// the message in `strings[i]`.
    CheckBool(u32),
    /// Fail when the top does not match the declaration's annotation.
    CheckDecl {
        name: u32,
        ty: TypeName,
    },
    /// Fail when the top does not match parameter `param` of `func`.
    CheckArg {
        func: u32,
        param: u32,
    },

    /// Jump to an absolute instruction index.
    Jump(u32),
    /// Pop a `bool` and jump when it is false.
    JumpIfFalse(u32),
    /// Jump keeping the value when it is false, otherwise pop and fall
    /// through (short-circuit of `and`).
    JumpIfFalseOrPop(u32),
    /// Jump keeping the value when it is true, otherwise pop and fall
    /// through (short-circuit of `or`).
    JumpIfTrueOrPop(u32),

    /// Pop a value and print it followed by a newline.
    Echo,

    /// Invoke user function `func` with `argc` arguments already on the
    /// stack.
    Call {
        func: u32,
        argc: u32,
    },
    /// Call a name that is not a known function; fails at run time.
    CallUnknown(u32),
    /// Return the top of the stack from the current function.
    Return,
    /// Return `none` (falling off the end of a `craft`).
    ReturnNone,

    /// Pop `argc` values and build a list from them.
    MakeList(u32),
    /// Pop an index and a container, push the indexed value.
    IndexGet,
    /// Pop a value, an index and a container, write the value at the index.
    IndexSet,
    /// Pop a list or string and push its length as an int.
    Len,
    /// Pop a value and a list, append the value and push `none`.
    Push,

    /// Pop `argc` values and start an int-range iterator.
    MakeRangeIter(u32),
    /// Pop a string and start a character iterator.
    MakeStrIter,
    /// Advance the innermost iterator, or jump when it is exhausted.
    IterNext(u32),
    /// Discard the innermost iterator.
    PopIter,

    /// Fail with the static message in `strings[i]`.
    Raise(u32),
}

/// A compiled `craft`: where its code starts and how many locals its frame
/// needs.
#[derive(Debug, Clone, PartialEq)]
pub struct FuncInfo {
    pub name: String,
    pub entry: u32,
    pub params: Vec<Param>,
    pub num_locals: u32,
}

/// A whole compiled program, ready for [`crate::vm::run`].
#[derive(Debug, Clone, Default)]
pub struct Compiled {
    pub code: Vec<Instr>,
    pub constants: Vec<Value>,
    /// String table: names and fixed diagnostic messages, referenced by
    /// index from the instructions.
    pub strings: Vec<String>,
    pub functions: Vec<FuncInfo>,
    /// Global slot names, in slot order.
    pub global_names: Vec<String>,
    /// How many local slots the top-level frame needs.
    pub main_locals: u32,
}

/// Compiles `program` into bytecode.
pub fn compile(program: &Program) -> Compiled {
    Compiler::default().run(program)
}

/// Open loops while their bodies are being compiled, so that `stop` and
/// `next` can record jumps to patch once the labels are known.
#[derive(Default)]
struct LoopContext {
    continues: Vec<usize>,
    breaks: Vec<usize>,
}

#[derive(Default)]
struct Compiler {
    code: Vec<Instr>,
    constants: Vec<Value>,
    strings: Vec<String>,
    string_ids: HashMap<String, u32>,
    funcs: Vec<FuncDecl>,
    func_index: HashMap<String, u32>,
    entries: Vec<u32>,
    func_locals: Vec<u32>,
    global_slots: HashMap<String, u32>,
    global_names: Vec<String>,
    scopes: Vec<HashMap<String, u32>>,
    local_counter: u32,
    loops: Vec<LoopContext>,
}

impl Compiler {
    fn run(mut self, program: &Program) -> Compiled {
        self.collect_globals(&program.stmts);
        self.collect_functions(&program.stmts);

        // Top-level code: `self.scopes` is empty, so declarations become
        // globals. The trailing `ReturnNone` ends the program so control
        // never falls through into the function bodies that follow.
        self.local_counter = 0;
        self.block(&program.stmts);
        self.emit(Op::ReturnNone, Pos::new(1, 1));
        let main_locals = self.local_counter;

        for index in 0..self.funcs.len() {
            self.compile_function(index as u32);
        }

        let functions = self
            .funcs
            .iter()
            .enumerate()
            .map(|(index, decl)| FuncInfo {
                name: decl.name.clone(),
                entry: self.entries[index],
                params: decl.params.clone(),
                num_locals: self.func_locals[index],
            })
            .collect();

        Compiled {
            code: self.code,
            constants: self.constants,
            strings: self.strings,
            functions,
            global_names: self.global_names,
            main_locals,
        }
    }

    // --- collection passes ---------------------------------------------

    /// Reserves a global slot for every top-level `spark`/`core` so that a
    /// name may be resolved before its declaration is reached.
    fn collect_globals(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            if let StmtKind::VarDecl(decl) = &stmt.kind {
                self.global_slot(&decl.name);
            }
        }
    }

    /// Registers every `craft`, in every block, so a call resolves to a
    /// function index regardless of where the declaration appears.
    fn collect_functions(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            match &stmt.kind {
                StmtKind::FuncDecl(decl) => {
                    let index = self.funcs.len() as u32;
                    self.func_index.insert(decl.name.clone(), index);
                    self.funcs.push(decl.clone());
                    self.entries.push(0);
                    self.func_locals.push(0);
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

    /// Compiles one `craft` body as a fresh function: the scope stack is
    /// reset so the body sees only its parameters and the globals.
    fn compile_function(&mut self, index: u32) {
        let decl = self.funcs[index as usize].clone();
        self.entries[index as usize] = self.code.len() as u32;
        self.scopes.clear();
        self.loops.clear();
        self.local_counter = 0;
        self.scopes.push(HashMap::new());
        for param in &decl.params {
            self.new_local(&param.name);
        }
        self.block(&decl.body);
        self.emit(Op::ReturnNone, Pos::new(1, 1));
        self.func_locals[index as usize] = self.local_counter;
        self.scopes.clear();
    }

    // --- statements ----------------------------------------------------

    fn block(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            self.stmt(stmt);
        }
    }

    /// Runs a statement list in a fresh local scope (`when`, `while` and
    /// `otherwise` bodies).
    fn scoped_block(&mut self, stmts: &[Stmt]) {
        self.scopes.push(HashMap::new());
        self.block(stmts);
        self.scopes.pop();
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::VarDecl(decl) => self.var_decl(decl, stmt.pos),
            // Functions are collected up front and compiled separately.
            StmtKind::FuncDecl(_) => {}
            StmtKind::Assign(assign) => self.assign(assign, stmt.pos),
            StmtKind::Call(expr) => {
                self.expr(expr);
                self.emit(Op::Pop, expr.pos);
            }
            StmtKind::Yield(expr) => {
                self.expr(expr);
                self.emit(Op::Return, stmt.pos);
            }
            StmtKind::Echo(expr) => {
                self.expr(expr);
                self.emit(Op::Echo, stmt.pos);
            }
            StmtKind::When(when) => self.when(when),
            StmtKind::While(while_stmt) => self.while_stmt(while_stmt),
            StmtKind::Each(each) => self.each(each, stmt.pos),
            StmtKind::Stop => self.stop(stmt.pos),
            StmtKind::Next => self.next(stmt.pos),
        }
    }

    fn var_decl(&mut self, decl: &VarDecl, pos: Pos) {
        self.expr(&decl.value);
        if let Some(ty) = decl.ty {
            let name = self.string_id(&decl.name);
            self.emit(Op::CheckDecl { name, ty }, pos);
        }
        let mutable = decl.binding == Binding::Spark;
        if self.scopes.is_empty() {
            let slot = self.global_slot(&decl.name);
            self.emit(Op::DefineGlobal { slot, mutable }, pos);
        } else {
            let slot = self.new_local(&decl.name);
            self.emit(Op::DefineLocal { slot, mutable }, pos);
        }
    }

    fn assign(&mut self, assign: &Assign, pos: Pos) {
        match &assign.target {
            AssignTarget::Name(name) => {
                self.expr(&assign.value);
                let id = self.string_id(name);
                if let Some(slot) = self.resolve_local(name) {
                    self.emit(Op::StoreLocal { slot, name: id }, pos);
                } else if let Some(&slot) = self.global_slots.get(name) {
                    self.emit(Op::StoreGlobal { slot, name: id }, pos);
                } else {
                    self.emit(Op::StoreUnknown(id), pos);
                }
            }
            AssignTarget::Index { target, index } => {
                self.expr(target);
                self.expr(index);
                self.expr(&assign.value);
                self.emit(Op::IndexSet, pos);
            }
        }
    }

    fn when(&mut self, when: &When) {
        let mut ends = Vec::new();
        for branch in &when.branches {
            self.expr(&branch.cond);
            let message = self.string_id("when condition");
            self.emit(Op::CheckBool(message), branch.cond.pos);
            let next_branch = self.emit(Op::JumpIfFalse(0), branch.cond.pos);
            self.scoped_block(&branch.body);
            ends.push(self.emit(Op::Jump(0), branch.cond.pos));
            self.patch_here(next_branch);
        }
        if let Some(body) = &when.otherwise {
            self.scoped_block(body);
        }
        for end in ends {
            self.patch_here(end);
        }
    }

    fn while_stmt(&mut self, while_stmt: &While) {
        let top = self.code.len() as u32;
        self.loops.push(LoopContext::default());

        self.expr(&while_stmt.cond);
        let message = self.string_id("while condition");
        self.emit(Op::CheckBool(message), while_stmt.cond.pos);
        let exit = self.emit(Op::JumpIfFalse(0), while_stmt.cond.pos);

        self.scoped_block(&while_stmt.body);
        let back = self.emit(Op::Jump(0), while_stmt.cond.pos);
        self.patch(back, top);

        self.patch_here(exit);
        let end = self.code.len() as u32;
        let context = self.loops.pop().expect("a loop context must be open");
        for jump in context.continues {
            self.patch(jump, top);
        }
        for jump in context.breaks {
            self.patch(jump, end);
        }
    }

    fn each(&mut self, each: &Each, pos: Pos) {
        self.compile_iterable(&each.iter);

        // The loop variable and the body share one scope, exactly like the
        // interpreter's `exec_each`.
        self.scopes.push(HashMap::new());
        let slot = self.new_local(&each.name);

        let top = self.code.len() as u32;
        self.loops.push(LoopContext::default());
        let exhausted = self.emit(Op::IterNext(0), each.iter.pos);
        self.emit(
            Op::DefineLocal {
                slot,
                mutable: true,
            },
            pos,
        );

        self.block(&each.body);
        let back = self.emit(Op::Jump(0), pos);
        self.patch(back, top);

        // When the iterator runs out, control lands here to discard it.
        let drain = self.code.len() as u32;
        self.patch(exhausted, drain);
        self.emit(Op::PopIter, each.iter.pos);

        let context = self.loops.pop().expect("a loop context must be open");
        for jump in context.continues {
            self.patch(jump, top);
        }
        // `stop` must also discard the iterator, so it targets the drain.
        for jump in context.breaks {
            self.patch(jump, drain);
        }
        self.scopes.pop();
    }

    /// Leaves an iterator on the stack for `each`.
    fn compile_iterable(&mut self, iter: &Expr) {
        if let ExprKind::Call { callee, args } = &iter.kind {
            if matches!(&callee.kind, ExprKind::Name(name) if name == "range") {
                for arg in args {
                    self.expr(arg);
                }
                self.emit(Op::MakeRangeIter(args.len() as u32), iter.pos);
                return;
            }
        }
        self.expr(iter);
        self.emit(Op::MakeStrIter, iter.pos);
    }

    fn stop(&mut self, pos: Pos) {
        if self.loops.is_empty() {
            let message = self.string_id("stop outside of a loop");
            self.emit(Op::Raise(message), pos);
            return;
        }
        let jump = self.emit(Op::Jump(0), pos);
        self.loops.last_mut().expect("loop").breaks.push(jump);
    }

    fn next(&mut self, pos: Pos) {
        if self.loops.is_empty() {
            let message = self.string_id("next outside of a loop");
            self.emit(Op::Raise(message), pos);
            return;
        }
        let jump = self.emit(Op::Jump(0), pos);
        self.loops.last_mut().expect("loop").continues.push(jump);
    }

    // --- expressions ---------------------------------------------------

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int(value) => self.constant(Value::Int(*value), expr.pos),
            ExprKind::Float(value) => self.constant(Value::Float(*value), expr.pos),
            ExprKind::Str(value) => self.constant(Value::Str(value.clone()), expr.pos),
            ExprKind::Bool(value) => self.constant(Value::Bool(*value), expr.pos),
            ExprKind::Name(name) => self.load_name(name, expr.pos),
            ExprKind::Unary { op, operand } => self.unary(*op, operand, expr.pos),
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, expr.pos),
            ExprKind::Call { callee, args } => self.call(callee, args, expr.pos),
            ExprKind::List(items) => {
                for item in items {
                    self.expr(item);
                }
                self.emit(Op::MakeList(items.len() as u32), expr.pos);
            }
            ExprKind::Index { target, index } => {
                self.expr(target);
                self.expr(index);
                self.emit(Op::IndexGet, expr.pos);
            }
        }
    }

    fn constant(&mut self, value: Value, pos: Pos) {
        let index = self.const_value(value);
        self.emit(Op::Const(index), pos);
    }

    fn load_name(&mut self, name: &str, pos: Pos) {
        if let Some(slot) = self.resolve_local(name) {
            self.emit(Op::LoadLocal(slot), pos);
        } else if let Some(&slot) = self.global_slots.get(name) {
            let id = self.string_id(name);
            self.emit(Op::LoadGlobal { slot, name: id }, pos);
        } else {
            let id = self.string_id(name);
            self.emit(Op::LoadUnknown(id), pos);
        }
    }

    fn unary(&mut self, op: UnaryOp, operand: &Expr, pos: Pos) {
        self.expr(operand);
        let instruction = match op {
            UnaryOp::Neg => Op::Neg,
            UnaryOp::Not => Op::Not,
        };
        self.emit(instruction, pos);
    }

    fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr, pos: Pos) {
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            self.logical(op, left, right, pos);
            return;
        }
        self.expr(left);
        self.expr(right);
        let instruction = match op {
            BinaryOp::Add => Op::Add,
            BinaryOp::Sub => Op::Sub,
            BinaryOp::Mul => Op::Mul,
            BinaryOp::Div => Op::Div,
            BinaryOp::Rem => Op::Rem,
            BinaryOp::Eq => Op::Eq,
            BinaryOp::Ne => Op::Ne,
            BinaryOp::Lt => Op::Lt,
            BinaryOp::Gt => Op::Gt,
            BinaryOp::Le => Op::Le,
            BinaryOp::Ge => Op::Ge,
            BinaryOp::And | BinaryOp::Or => unreachable!("handled by logical()"),
        };
        self.emit(instruction, pos);
    }

    /// `and`/`or` with short-circuit jumps; both operands must be `bool`.
    fn logical(&mut self, op: BinaryOp, left: &Expr, right: &Expr, pos: Pos) {
        let message = self.string_id(&format!("operand of '{}'", op.as_str()));
        self.expr(left);
        self.emit(Op::CheckBool(message), left.pos);
        let short = if op == BinaryOp::Or {
            self.emit(Op::JumpIfTrueOrPop(0), pos)
        } else {
            self.emit(Op::JumpIfFalseOrPop(0), pos)
        };
        self.expr(right);
        self.emit(Op::CheckBool(message), right.pos);
        let end = self.emit(Op::Jump(0), pos);
        self.patch_here(short);
        self.patch_here(end);
    }

    fn call(&mut self, callee: &Expr, args: &[Expr], pos: Pos) {
        let name = match &callee.kind {
            ExprKind::Name(name) => name.clone(),
            _ => {
                let message = self.string_id("this expression is not callable");
                self.emit(Op::Raise(message), callee.pos);
                return;
            }
        };
        if name == "range" {
            let message = self.string_id("'range' can only be used as the iterable of 'each'");
            self.emit(Op::Raise(message), pos);
            return;
        }
        let index = match self.func_index.get(&name) {
            Some(&index) => index,
            // A user `craft` always wins over a built-in of the same name.
            None => {
                self.call_builtin(&name, args, pos);
                return;
            }
        };
        let param_count = self.funcs[index as usize].params.len();
        if args.len() != param_count {
            let message = self.string_id(&format!(
                "function '{}' expects {} argument(s), found {}",
                name,
                param_count,
                args.len()
            ));
            self.emit(Op::Raise(message), pos);
            return;
        }
        for (position, arg) in args.iter().enumerate() {
            self.expr(arg);
            self.emit(
                Op::CheckArg {
                    func: index,
                    param: position as u32,
                },
                pos,
            );
        }
        self.emit(
            Op::Call {
                func: index,
                argc: args.len() as u32,
            },
            pos,
        );
    }

    /// Compiles a call to a built-in (`len`, `push`) or an unknown name.
    /// A user `craft` of the same name is handled by the caller.
    fn call_builtin(&mut self, name: &str, args: &[Expr], pos: Pos) {
        match name {
            "len" => {
                if args.len() != 1 {
                    let message =
                        self.string_id(&format!("len() expects 1 argument, found {}", args.len()));
                    self.emit(Op::Raise(message), pos);
                    return;
                }
                self.expr(&args[0]);
                self.emit(Op::Len, pos);
            }
            "push" => {
                if args.len() != 2 {
                    let message = self
                        .string_id(&format!("push() expects 2 arguments, found {}", args.len()));
                    self.emit(Op::Raise(message), pos);
                    return;
                }
                self.expr(&args[0]);
                self.expr(&args[1]);
                self.emit(Op::Push, pos);
            }
            _ => {
                let message = self.string_id(name);
                self.emit(Op::CallUnknown(message), pos);
            }
        }
    }

    // --- names and slots -----------------------------------------------

    /// Returns the slot of `name` in the innermost scope that declares it.
    fn resolve_local(&self, name: &str) -> Option<u32> {
        for scope in self.scopes.iter().rev() {
            if let Some(&slot) = scope.get(name) {
                return Some(slot);
            }
        }
        None
    }

    /// Declares `name` in the innermost scope and returns its fresh slot.
    fn new_local(&mut self, name: &str) -> u32 {
        let slot = self.local_counter;
        self.local_counter += 1;
        self.scopes
            .last_mut()
            .expect("a local needs an open scope")
            .insert(name.to_string(), slot);
        slot
    }

    /// Returns the global slot of `name`, reserving one on first use.
    fn global_slot(&mut self, name: &str) -> u32 {
        if let Some(&slot) = self.global_slots.get(name) {
            return slot;
        }
        let slot = self.global_names.len() as u32;
        self.global_names.push(name.to_string());
        self.global_slots.insert(name.to_string(), slot);
        slot
    }

    fn const_value(&mut self, value: Value) -> u32 {
        self.constants.push(value);
        (self.constants.len() - 1) as u32
    }

    fn string_id(&mut self, text: &str) -> u32 {
        if let Some(&id) = self.string_ids.get(text) {
            return id;
        }
        let id = self.strings.len() as u32;
        self.strings.push(text.to_string());
        self.string_ids.insert(text.to_string(), id);
        id
    }

    // --- instruction stream --------------------------------------------

    fn emit(&mut self, op: Op, pos: Pos) -> usize {
        self.code.push(Instr { op, pos });
        self.code.len() - 1
    }

    fn patch(&mut self, index: usize, target: u32) {
        self.code[index].op = match self.code[index].op {
            Op::Jump(_) => Op::Jump(target),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
            Op::JumpIfFalseOrPop(_) => Op::JumpIfFalseOrPop(target),
            Op::JumpIfTrueOrPop(_) => Op::JumpIfTrueOrPop(target),
            Op::IterNext(_) => Op::IterNext(target),
            other => panic!("cannot patch a {other:?} instruction"),
        };
    }

    fn patch_here(&mut self, index: usize) {
        let target = self.code.len() as u32;
        self.patch(index, target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenize;
    use crate::parser::parse;

    fn compile_src(src: &str) -> Compiled {
        let tokens = tokenize(src).expect("lexer should succeed");
        let program = parse(&tokens).expect("parser should succeed");
        compile(&program)
    }

    #[test]
    fn a_trivial_program_compiles() {
        let compiled = compile_src("echo 1\n");
        assert!(!compiled.code.is_empty());
    }

    #[test]
    fn top_level_bindings_become_globals() {
        let compiled = compile_src("spark x = 1\necho x\n");
        assert_eq!(compiled.global_names, vec!["x".to_string()]);
        assert_eq!(compiled.main_locals, 0);
    }

    #[test]
    fn block_bindings_become_locals() {
        let compiled = compile_src("when true\n    spark x = 1\n");
        assert!(compiled.global_names.is_empty());
        assert_eq!(compiled.main_locals, 1);
    }

    #[test]
    fn functions_get_an_entry_point() {
        let compiled = compile_src("craft double(n int) int\n    yield n * 2\n");
        assert_eq!(compiled.functions.len(), 1);
        assert_eq!(compiled.functions[0].name, "double");
        assert_eq!(compiled.functions[0].num_locals, 1);
    }

    #[test]
    fn a_list_literal_emits_make_list() {
        let compiled = compile_src("spark xs = [1, 2, 3]\n");
        assert!(compiled
            .code
            .iter()
            .any(|instr| instr.op == Op::MakeList(3)));
    }

    #[test]
    fn indexing_and_builtins_emit_their_instructions() {
        let compiled = compile_src("spark xs = [1]\necho xs[0]\npush(xs, 2)\necho len(xs)\n");
        let ops: Vec<Op> = compiled.code.iter().map(|instr| instr.op).collect();
        assert!(ops.contains(&Op::IndexGet));
        assert!(ops.contains(&Op::Push));
        assert!(ops.contains(&Op::Len));
    }
}
