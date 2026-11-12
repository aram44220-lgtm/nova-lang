# Nova — Language Implementation Notes

Nova is a Python-like language with indentation-based blocks, static
type annotations, and an ambition for Rust/C++-level speed with
Python/Go-level simplicity. See `docs/spec/Nova__Версия1.md` for the
full (aspirational) language specification and `docs/spec/План.md`
for the development plan.

## Current status: MVP (tree-walking interpreter)

The MVP implements only a small core of the language:

- variables: `spark` (mutable), `core` (immutable)
- functions: `craft` / `yield`
- control flow: `when` / `otherwise when` / `otherwise`, `while`,
  `each ... in ...`, `stop`, `next`
- output: `echo`
- types: `int`, `float`, `bool`, `string`
- built-in functions: `range()`

No LLVM backend yet — the interpreter is a simple tree-walker.
The `llvm` cargo feature is reserved for a later phase.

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
nova run examples/hello.nova    # run a program (M4)
nova check examples/hello.nova  # parse + minimal checks (M4)
nova repl                       # interactive REPL (M4)
```

## Repository layout

```
src/lexer/      tokenizer (manual)
src/parser/     Pratt parser + AST (manual)
src/interp/     tree-walking interpreter
src/repl.rs     interactive REPL
examples/       sample .nova programs with .expected output
tests/          integration tests
benches/        criterion benchmarks (lexer)
docs/           specification, plan, decisions, open questions
```
