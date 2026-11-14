# Nova — Language Implementation Notes

Nova is a Python-like language with indentation-based blocks, static
type annotations, and an ambition for Rust/C++-level speed with
Python/Go-level simplicity. See `docs/spec/Nova_Версия1.md` for the
full (aspirational) language specification and `docs/spec/План.md`
for the development plan.

## Current status: MVP implemented (M0–M4)

The MVP is a **tree-walking interpreter**. The pipeline is complete:
lexer → parser (AST) → static checker → interpreter, wired to a CLI and
a REPL.

What is implemented:

- variables: `spark` (mutable), `core` (immutable; reassignment is an
  error)
- functions: `craft` / `yield` (recursion works; parameters and return
  type are typed, the return type is optional)
- control flow: `when` / `otherwise when` / `otherwise`, `while`,
  `each ... in ...`, `stop`, `next`
- output: `echo` (one expression, prints with a newline)
- types: `int`, `float`, `bool`, `string` (+ the internal `none`)
- built-in functions: `range()` (three forms), `echo`
- static checks (`nova check`): `stop`/`next` outside a loop, `yield`
  outside a `craft`, assignment to a visible `core`, wrong argument
  count for a `craft` in the same file, and initializer/annotation type
  mismatch — **all** reported at once
- REPL with persistent globals and multi-line blocks

No LLVM backend yet — the interpreter is a simple tree-walker.
The `llvm` cargo feature is reserved for a later phase.

See `docs/PROGRESS.md` for a dated journal, `docs/DECISIONS.md` for the
design decisions (D0–D32) and `docs/OPEN_QUESTIONS.md` for what is still
open.

## Building

```sh
cargo build --release
```

> **Windows/OneDrive note:** if the linker fails with
> `cannot find ... .rcgu.o` errors, the Cyrillic/space path breaks the
> MSYS2 linker. Build with an ASCII target dir instead:
> `CARGO_TARGET_DIR=C:/nova-target cargo build`

## Usage

```sh
nova run examples/hello.nova    # parse, check and run a program
nova check examples/hello.nova  # parse + static checks, no execution
nova repl                       # interactive REPL
```

`nova run` exits with code `0` on success and `1` on any error. Program
output goes to stdout; diagnostics go to stderr. In the REPL, a line
ending in `:` continues until an empty line; `exit` or Ctrl-D quits, and
errors never end the session.

## Examples

Each `examples/*.nova` has a checked-in `.expected` file with its exact
stdout (the failing example has `.expected_err`):

| file | shows |
| --- | --- |
| `hello.nova` | `echo` a string |
| `arith.nova` | int/float arithmetic, division, `%`, mixing |
| `fib.nova` | recursive Fibonacci |
| `loops.nova` | `while`, `each`, `stop`, `next` |
| `scope.nova` | block scoping and `core` |
| `strings.nova` | string concatenation and `each` over a string |
| `core_error.nova` | assigning to a `core` (fails, exit code 1) |


## Repository layout

```
src/lexer/      tokenizer (manual)
src/parser/     Pratt parser + AST (manual)
src/check.rs    static checker (all errors in one pass)
src/interp/     tree-walking interpreter (values, env, builtins)
src/lib.rs      shared pipeline (check_source / run_source / eval_in)
src/repl.rs     interactive REPL
src/main.rs     CLI (clap): run / check / repl
examples/       sample .nova programs with .expected output
tests/          integration tests (including examples)
benches/        criterion benchmarks (lexer)
docs/           specification, plan, decisions, open questions, progress
```
