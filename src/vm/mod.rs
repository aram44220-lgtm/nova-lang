//! Stack-based bytecode virtual machine.
//!
//! The VM executes the flat instruction stream produced by
//! [`crate::compiler`]. It keeps three parallel storages:
//!
//! * a **value stack** of [`Value`]s, where expressions leave their
//!   results;
//! * a **frame stack** with one activation record per `craft` call, holding
//!   that call's locals (a plain `Vec`, so a local is read by index rather
//!   than by a hash lookup);
//! * an **iterator stack** for the `each` loops.
//!
//! All values and diagnostics come from [`crate::runtime`] and
//! [`crate::value`], shared with the tree-walking interpreter, so the two
//! engines are interchangeable: same output, same `runtime error: … at
//! line:col` messages.

use std::io::Write;

use crate::compiler::{Compiled, Instr, Op};
use crate::error::{NovaError, Pos};
use crate::parser::BinaryOp;
use crate::runtime::{self, IntRange};
use crate::value::Value;

/// Runs a compiled program, writing `echo` output to `out`.
pub fn run(compiled: &Compiled, out: &mut dyn Write) -> Result<(), NovaError> {
    Vm::new(compiled).run(out)
}

/// One activation record: where to return to and where this call's local
/// slots begin in the VM's flat locals arena.
struct Frame {
    /// Instruction to resume in the caller.
    return_pc: usize,
    /// Where the caller's value stack ends.
    stack_base: usize,
    /// How many iterators were live before this call.
    iter_base: usize,
    /// First index of this call's locals in [`Vm::locals`].
    locals_base: usize,
}

/// The sequence an `each` statement walks: an int range or the Unicode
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

struct Vm<'a> {
    compiled: &'a Compiled,
    stack: Vec<Value>,
    iters: Vec<Iterable>,
    globals: Vec<Value>,
    global_defined: Vec<bool>,
    global_mutable: Vec<bool>,
    frames: Vec<Frame>,
    /// Flat arena holding every live frame's local slots. A call appends
    /// `num_locals` entries and a return truncates back, so calls allocate
    /// no memory of their own.
    locals: Vec<Value>,
    /// Parallel to [`Vm::locals`]: whether a slot may be reassigned.
    local_mutable: Vec<bool>,
    pc: usize,
}

impl<'a> Vm<'a> {
    fn new(compiled: &'a Compiled) -> Self {
        let globals = compiled.global_names.len();
        let main_locals = compiled.main_locals as usize;
        Vm {
            compiled,
            stack: Vec::new(),
            iters: Vec::new(),
            globals: vec![Value::None; globals],
            global_defined: vec![false; globals],
            global_mutable: vec![false; globals],
            frames: vec![Frame {
                return_pc: compiled.code.len(),
                stack_base: 0,
                iter_base: 0,
                locals_base: 0,
            }],
            locals: vec![Value::None; main_locals],
            local_mutable: vec![false; main_locals],
            pc: 0,
        }
    }

    fn run(&mut self, out: &mut dyn Write) -> Result<(), NovaError> {
        while self.pc < self.compiled.code.len() {
            let Instr { op, pos } = self.compiled.code[self.pc];
            self.pc += 1;
            self.step(op, pos, out)?;
        }
        Ok(())
    }

    fn step(&mut self, op: Op, pos: Pos, out: &mut dyn Write) -> Result<(), NovaError> {
        match op {
            Op::Const(index) => {
                let value = self.compiled.constants[index as usize].clone();
                self.stack.push(value);
            }
            Op::Pop => {
                self.stack.pop();
            }

            Op::DefineGlobal { slot, mutable } => {
                let value = self.pop();
                let slot = slot as usize;
                self.globals[slot] = value;
                self.global_defined[slot] = true;
                self.global_mutable[slot] = mutable;
            }
            Op::LoadGlobal { slot, name } => {
                let slot = slot as usize;
                if self.global_defined[slot] {
                    let value = self.globals[slot].clone();
                    self.stack.push(value);
                } else {
                    return Err(self.unknown_name(name, pos));
                }
            }
            Op::StoreGlobal { slot, name } => {
                let value = self.pop();
                let slot = slot as usize;
                if !self.global_defined[slot] {
                    return Err(self.unknown_name(name, pos));
                }
                if !self.global_mutable[slot] {
                    return Err(self.core_error(name, pos));
                }
                self.globals[slot] = value;
            }
            Op::DefineLocal { slot, mutable } => {
                let value = self.pop();
                let index = self.local_index(slot);
                self.locals[index] = value;
                self.local_mutable[index] = mutable;
            }
            Op::LoadLocal(slot) => {
                let index = self.local_index(slot);
                let value = self.locals[index].clone();
                self.stack.push(value);
            }
            Op::StoreLocal { slot, name } => {
                let value = self.pop();
                let index = self.local_index(slot);
                if !self.local_mutable[index] {
                    return Err(self.core_error(name, pos));
                }
                self.locals[index] = value;
            }
            Op::LoadUnknown(name) => return Err(self.unknown_name(name, pos)),
            Op::StoreUnknown(name) => return Err(self.unknown_name(name, pos)),

            Op::Add => self.apply(BinaryOp::Add, pos)?,
            Op::Sub => self.apply(BinaryOp::Sub, pos)?,
            Op::Mul => self.apply(BinaryOp::Mul, pos)?,
            Op::Div => self.apply(BinaryOp::Div, pos)?,
            Op::Rem => self.apply(BinaryOp::Rem, pos)?,
            Op::Eq => self.apply(BinaryOp::Eq, pos)?,
            Op::Ne => self.apply(BinaryOp::Ne, pos)?,
            Op::Lt => self.apply(BinaryOp::Lt, pos)?,
            Op::Gt => self.apply(BinaryOp::Gt, pos)?,
            Op::Le => self.apply(BinaryOp::Le, pos)?,
            Op::Ge => self.apply(BinaryOp::Ge, pos)?,
            Op::Neg => {
                let value = self.pop();
                let result = runtime::negate(value, pos)?;
                self.stack.push(result);
            }
            Op::Not => {
                let value = self.pop();
                let result = runtime::logical_not(value, pos)?;
                self.stack.push(result);
            }

            Op::CheckBool(message) => {
                let value = self.pop();
                let flag = runtime::require_bool(value, pos, self.text(message))?;
                self.stack.push(Value::Bool(flag));
            }
            Op::CheckDecl { name, ty } => {
                let value = self.stack.last().expect("a value must be on the stack");
                if !value.matches_type(ty) {
                    let found = value.type_name();
                    let message = format!(
                        "'{}' is declared as {} but initialized with {}",
                        self.text(name),
                        ty.as_str(),
                        found
                    );
                    return Err(runtime::runtime(pos, message));
                }
            }
            Op::CheckArg { func, param } => {
                let info = &self.compiled.functions[func as usize];
                let expected = &info.params[param as usize];
                let value = self.stack.last().expect("a value must be on the stack");
                if !value.matches_type(expected.ty) {
                    let message = format!(
                        "argument '{}' of '{}' expects {}, found {}",
                        expected.name,
                        info.name,
                        expected.ty.as_str(),
                        value.type_name()
                    );
                    return Err(runtime::runtime(pos, message));
                }
            }

            Op::Jump(target) => self.pc = target as usize,
            Op::JumpIfFalse(target) => {
                let value = self.pop();
                if matches!(value, Value::Bool(false)) {
                    self.pc = target as usize;
                }
            }
            Op::JumpIfFalseOrPop(target) => {
                if matches!(self.stack.last(), Some(Value::Bool(false))) {
                    self.pc = target as usize;
                } else {
                    self.stack.pop();
                }
            }
            Op::JumpIfTrueOrPop(target) => {
                if matches!(self.stack.last(), Some(Value::Bool(true))) {
                    self.pc = target as usize;
                } else {
                    self.stack.pop();
                }
            }

            Op::Echo => {
                let value = self.pop();
                writeln!(out, "{value}")
                    .map_err(|err| runtime::runtime(pos, format!("cannot write output: {err}")))?;
            }

            Op::Call { func, argc } => self.call(func, argc),
            Op::CallUnknown(name) => {
                let message = format!("unknown function '{}'", self.text(name));
                return Err(runtime::runtime(pos, message));
            }
            Op::Return | Op::ReturnNone => {
                let value = if op == Op::Return {
                    self.pop()
                } else {
                    Value::None
                };
                let frame = self.frames.pop().expect("a frame must be active");
                self.stack.truncate(frame.stack_base);
                self.iters.truncate(frame.iter_base);
                self.locals.truncate(frame.locals_base);
                self.local_mutable.truncate(frame.locals_base);
                self.pc = frame.return_pc;
                if self.frames.is_empty() {
                    // The top-level frame returned: the program is done.
                    self.pc = self.compiled.code.len();
                } else {
                    self.stack.push(value);
                }
            }

            Op::MakeList(count) => {
                let count = count as usize;
                let base = self.stack.len() - count;
                let items = self.stack.split_off(base);
                self.stack.push(Value::list(items));
            }
            Op::IndexGet => {
                let index = self.pop();
                let container = self.pop();
                let value = runtime::index_get(&container, &index, pos)?;
                self.stack.push(value);
            }
            Op::IndexSet => {
                let value = self.pop();
                let index = self.pop();
                let container = self.pop();
                runtime::index_set(&container, &index, value, pos)?;
            }
            Op::Len => {
                let value = self.pop();
                let result = runtime::length(&value, pos)?;
                self.stack.push(result);
            }
            Op::Push => {
                let value = self.pop();
                let list = self.pop();
                let result = runtime::push(&list, value, pos)?;
                self.stack.push(result);
            }

            Op::MakeRangeIter(argc) => {
                let argc = argc as usize;
                let base = self.stack.len() - argc;
                let args = self.stack.split_off(base);
                let range = runtime::range_from_args(&args, pos)
                    .map_err(|err| runtime::runtime(pos, err.msg))?;
                self.iters.push(Iterable::Range(range));
            }
            Op::MakeStrIter => {
                let value = self.pop();
                match value {
                    Value::Str(text) => self.iters.push(Iterable::Chars {
                        chars: text.chars().collect(),
                        index: 0,
                    }),
                    other => {
                        let message = format!("cannot iterate over {}", other.type_name());
                        return Err(runtime::runtime(pos, message));
                    }
                }
            }
            Op::IterNext(target) => {
                let next = match self.iters.last_mut() {
                    Some(iter) => iter.next_value(),
                    None => return Err(runtime::runtime(pos, "no iterator to advance")),
                };
                match next {
                    Some(value) => self.stack.push(value),
                    None => self.pc = target as usize,
                }
            }
            Op::PopIter => {
                self.iters.pop();
            }

            Op::Raise(message) => {
                let text = self.text(message).to_string();
                return Err(runtime::runtime(pos, text));
            }
        }
        Ok(())
    }

    /// Applies a non-logical binary operator to the two top values.
    fn apply(&mut self, op: BinaryOp, pos: Pos) -> Result<(), NovaError> {
        let right = self.pop();
        let left = self.pop();
        let value = runtime::apply_binary(op, left, right, pos)?;
        self.stack.push(value);
        Ok(())
    }

    /// Pushes a fresh frame for `func` and jumps into its body.
    fn call(&mut self, func: u32, argc: u32) {
        let info = &self.compiled.functions[func as usize];
        let num_locals = info.num_locals as usize;
        let entry = info.entry as usize;

        let argc = argc as usize;
        let base = self.stack.len() - argc;

        // The callee's locals are appended to the shared arena: one
        // `resize` for the values and one for the mutability flags, no
        // allocation per call once the arena has grown.
        let locals_base = self.locals.len();
        self.locals.resize(locals_base + num_locals, Value::None);
        self.local_mutable.resize(locals_base + num_locals, false);
        for index in 0..argc {
            self.locals[locals_base + index] = self.stack[base + index].clone();
            self.local_mutable[locals_base + index] = true;
        }

        self.stack.truncate(base);
        self.frames.push(Frame {
            return_pc: self.pc,
            stack_base: base,
            iter_base: self.iters.len(),
            locals_base,
        });
        self.pc = entry;
    }

    /// Absolute arena index of `slot` in the innermost frame.
    fn local_index(&self, slot: u32) -> usize {
        let frame = self.frames.last().expect("a frame must be active");
        frame.locals_base + slot as usize
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().expect("bytecode stack underflow")
    }

    fn text(&self, id: u32) -> &str {
        &self.compiled.strings[id as usize]
    }

    fn unknown_name(&self, name: u32, pos: Pos) -> NovaError {
        runtime::runtime(pos, format!("unknown name '{}'", self.text(name)))
    }

    fn core_error(&self, name: u32, pos: Pos) -> NovaError {
        runtime::runtime(
            pos,
            format!("cannot assign to core variable '{}'", self.text(name)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler;
    use crate::interp::Interpreter;
    use crate::lexer::tokenize;
    use crate::parser::{parse, Program};

    fn parse_program(src: &str) -> Program {
        let tokens = tokenize(src).expect("lexer should succeed");
        parse(&tokens).expect("parser should succeed")
    }

    /// Runs `src` on the tree-walking interpreter, returning what was
    /// printed and any runtime error.
    fn interpreter_run(src: &str) -> (String, Option<NovaError>) {
        let program = parse_program(src);
        let mut out: Vec<u8> = Vec::new();
        let result = Interpreter::new().execute(&program, &mut out);
        (String::from_utf8_lossy(&out).into_owned(), result.err())
    }

    /// Runs `src` on the bytecode virtual machine.
    fn vm_run(src: &str) -> (String, Option<NovaError>) {
        let compiled = compiler::compile(&parse_program(src));
        let mut out: Vec<u8> = Vec::new();
        let result = run(&compiled, &mut out);
        (String::from_utf8_lossy(&out).into_owned(), result.err())
    }

    /// Programs that must behave identically on both engines. Sources that
    /// only the static checker rejects (`stop` outside a loop, `yield`
    /// outside a `craft`) are intentionally absent: they never reach a
    /// running engine.
    const PROGRAMS: &[&str] = &[
        // literals and echo
        "echo 42\n",
        "echo 3.5\n",
        "echo true\n",
        "echo \"hi\"\n",
        "echo 6.0 / 2.0\n",
        // arithmetic
        "echo 7 + 3\n",
        "echo 7 - 3\n",
        "echo 7 * 3\n",
        "echo 7 / 2\n",
        "echo 7 % 3\n",
        "echo -7 / 2\n",
        "echo 7 / -2\n",
        "echo -7 % 3\n",
        "echo 1 + 2.5\n",
        "echo 2.5 + 1\n",
        "echo 3 * 2.0\n",
        "echo 3.0 - 1\n",
        "echo 9223372036854775807 + 1\n",
        // arithmetic errors
        "echo 1 / 0\n",
        "echo 1.0 / 0.0\n",
        "echo 1 % 0\n",
        "echo 5.0 % 2.0\n",
        // strings
        "echo \"ab\" + \"cd\"\n",
        "echo \"a\" + 1\n",
        "echo \"abc\" < \"abd\"\n",
        "echo \"abc\" == \"abc\"\n",
        // comparisons
        "echo 1 < 1.5\n",
        "echo 2.0 == 2\n",
        "echo 3 >= 3.0\n",
        "echo 1 == \"a\"\n",
        "echo true == false\n",
        "echo true != false\n",
        // logic
        "echo false and 1 / 0 == 0\n",
        "echo true or 1 / 0 == 0\n",
        "echo 1 and true\n",
        "echo not true\n",
        "echo not (1 == 2)\n",
        "echo not 1\n",
        "echo -5\n",
        "echo -2.5\n",
        "echo -\"a\"\n",
        // declarations
        "spark x int = 1\necho x\n",
        "craft value()\n    yield 1.5\nspark x int = value()\n",
        "core x = 1\nx = 2\n",
        "x = 1\n",
        "echo nope\n",
        "spark x = 1\nx = x + 1\necho x\n",
        "echo x\nspark x = 1\n",
        // scopes
        "spark x = 1\nwhen true\n    spark x = 10\n    echo x\necho x\n",
        "spark x = 1\nwhen true\n    spark x = 2\n    when true\n        spark x = 3\n        echo x\n    echo x\necho x\n",
        // when
        "spark x = 2\nwhen x == 1\n    echo \"one\"\notherwise when x == 2\n    echo \"two\"\notherwise\n    echo \"other\"\n",
        "spark x = 9\nwhen x == 1\n    echo \"one\"\notherwise\n    echo \"other\"\n",
        "when 1\n    echo 1\n",
        "when false\n    echo 1\n",
        // while, stop, next
        "spark i = 0\nwhile i < 3\n    echo i\n    i = i + 1\n",
        "spark i = 0\nwhile i < 5\n    i = i + 1\n    when i % 2 == 0\n        next\n    when i == 5\n        stop\n    echo i\n",
        "while false\n    echo 1\n",
        // each over ranges
        "each i in range(3)\n    echo i\n",
        "each i in range(1, 4)\n    echo i\n",
        "each i in range(0, 6, 2)\n    echo i\n",
        "each i in range(3)\n    when i == 1\n        next\n    echo i\n",
        "each i in range(5)\n    when i == 2\n        stop\n    echo i\n",
        // each over strings
        "each c in \"нова\"\n    echo c\n",
        "core s = \"ab\"\neach c in s\n    echo c\n",
        // each errors
        "each n in 42\n    echo n\n",
        "each i in range(0, 3, 0)\n    echo i\n",
        "each i in range(1.5)\n    echo i\n",
        "echo range(3)\n",
        // nested loops
        "spark i = 0\nwhile i < 2\n    each c in \"ab\"\n        echo c\n    i = i + 1\n",
        "each i in range(2)\n    each j in range(2)\n        echo i * 10 + j\n",
        // functions
        "craft double(n int) int\n    yield n * 2\necho double(21)\n",
        "craft noop()\n    spark x = 1\necho noop()\n",
        "craft add(a int, b int) int\n    yield a + b\necho add(1)\n",
        "craft add(a int, b int) int\n    yield a + b\necho add(1, 2.0)\n",
        "core base = 10\ncraft add(x int) int\n    yield x + base\necho add(5)\n",
        "craft f() int\n    yield hidden\ncraft g() int\n    spark hidden = 1\n    yield f()\necho g()\n",
        "craft f() int\n    yield x\nspark x = 10\necho f()\n",
        "craft fib(n int) int\n    when n < 2\n        yield n\n    yield fib(n - 1) + fib(n - 2)\necho fib(10)\n",
        "craft first_even() int\n    each n in range(10)\n        when n % 2 == 0\n            yield n\n    yield -1\necho first_even()\n",
        "craft sum(n int) int\n    spark total = 0\n    each i in range(n)\n        total = total + i\n    yield total\necho sum(5)\n",
        "craft count(n int) int\n    spark total = 0\n    spark i = 0\n    while i < n\n        total = total + 2\n        i = i + 1\n    yield total\necho count(4)\n",
        "echo nope()\n",
        // lists
        "echo [1, 2, 3]\n",
        "echo []\n",
        "echo [\"a\", \"b\"]\n",
        "echo [[1], [2, 3]]\n",
        "echo [1, 2] == [1, 2]\n",
        "echo [1, 2] == [2, 1]\n",
        "spark xs = [1, 2, 3]\necho len(xs)\n",
        "echo len(\"нова\")\n",
        "echo len([1, 2])\n",
        "spark xs = []\npush(xs, 1)\npush(xs, 2)\necho xs\n",
        "spark xs = [10, 20, 30]\necho xs[0]\necho xs[2]\n",
        "spark xs = [1, 2, 3]\nxs[1] = 9\necho xs\n",
        "spark xs = [1, 2]\nxs[0] = xs[1]\necho xs\n",
        "spark xs = [1, 2]\nspark ys = xs\npush(ys, 3)\necho xs\n",
        "spark xs = [[1, 2], [3, 4]]\necho xs[1][0]\n",
        "spark xs = [1, 2, 3]\necho xs[1] + xs[2]\n",
        // list errors
        "spark xs = [1]\necho xs[5]\n",
        "spark xs = [1]\necho xs[-1]\n",
        "spark xs = [1]\necho xs[\"a\"]\n",
        "spark xs = [1]\necho xs[1.5]\n",
        "echo 5[0]\n",
        "spark xs = [1]\nxs[5] = 0\n",
        "echo len(5)\n",
        "echo len()\n",
        "echo len(1, 2)\n",
        "push(5, 1)\n",
        "push([1])\n",
        // a user `craft` wins over a built-in of the same name
        "craft len(x int) int\n    yield x + 1\necho len(41)\n",
        "craft push(a int, b int) int\n    yield a + b\necho push(1, 2)\n",
    ];

    #[test]
    fn both_engines_print_the_same_and_fail_the_same_way() {
        for src in PROGRAMS {
            let (interp_out, interp_err) = interpreter_run(src);
            let (vm_out, vm_err) = vm_run(src);
            assert_eq!(interp_out, vm_out, "printed output differs for:\n{src}");
            match (interp_err, vm_err) {
                (None, None) => {}
                (Some(a), Some(b)) => {
                    assert_eq!(a.msg, b.msg, "error message differs for:\n{src}");
                    assert_eq!(a.pos, b.pos, "error position differs for:\n{src}");
                }
                (a, b) => {
                    panic!("engines disagree on failure for:\n{src}\ninterpreter: {a:?}\nvm: {b:?}")
                }
            }
        }
    }

    #[test]
    fn the_vm_executes_the_list_instructions() {
        let (out, err) = vm_run(
            "spark xs = []\npush(xs, 1)\npush(xs, 2)\nxs[0] = xs[1]\necho xs\necho len(xs)\n",
        );
        assert!(err.is_none(), "unexpected error: {err:?}");
        assert_eq!(out, "[2, 2]\n2\n");
    }

    #[test]
    fn the_vm_reports_list_errors() {
        let (_, err) = vm_run("spark xs = [1]\necho xs[3]\n");
        assert_eq!(
            err.expect("out of range must fail").msg,
            "runtime error: list index 3 is out of range (length 1)"
        );
    }
}
