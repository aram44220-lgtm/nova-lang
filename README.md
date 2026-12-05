# Nova

> **The simplicity of Python/Go with the speed ambition of Rust/C++.**
>
> Nova is an imperative, block-structured programming language with
> Python-like indentation, static type annotations, and a small, focused
> feature set. It is implemented in Rust and ships with a bytecode virtual
> machine (the fast path) and a tree-walking interpreter (the reference
> engine), both sharing one copy of the runtime semantics.

**Languages:** [English](README.md) · [Русский](README.ru.md) · [简体中文](README.zh.md)

[![build](https://img.shields.io/badge/build-passing-brightgreen.svg)]()
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](./LICENSE)
[![version](https://img.shields.io/badge/version-0.1.0-orange.svg)]()
[![language](https://img.shields.io/badge/language-Rust%202021-93450a.svg)]()

---

## Table of Contents

1. [What is Nova?](#what-is-nova)
2. [Why Nova — Design Goals](#why-nova--design-goals)
3. [Features](#features)
4. [Non-Features — What Is Not Here](#non-features--what-is-not-here)
5. [Requirements](#requirements)
6. [Installation & Building](#installation--building)
7. [Quick Start](#quick-start)
8. [Language Basics](#language-basics)
9. [Data Types](#data-types)
10. [Operators](#operators)
11. [Strings](#strings)
12. [Lists](#lists)
13. [Control Flow](#control-flow)
14. [Functions](#functions)
15. [Built-In Functions](#built-in-functions)
16. [Error Handling Philosophy](#error-handling-philosophy)
17. [Static Checking](#static-checking)
18. [Command-Line Interface](#command-line-interface)
19. [REPL Guide](#repl-guide)
20. [Architecture](#architecture)
21. [Examples Gallery](#examples-gallery)
22. [Roadmap](#roadmap)
23. [FAQ](#faq)
24. [Contributing](#contributing)
25. [License](#license)

---

## What is Nova?

Nova is a young, imperative, block-structured programming language. It
combines the readability of Python — indentation-based blocks, a clean
keyword set, and a small core — with the explicit, statically-typed
discipline of Go and the performance aspirations of Rust and C++.

The language is built around a few deliberate choices:

- **Indentation is syntax.** Blocks are delimited by exactly four spaces.
  There are no braces and no semicolons. Tabs are rejected by the lexer.
- **Types are explicit where they matter.** Function parameters carry type
  annotations; variable annotations are optional and inferred from the
  initializer. This gives you Go-style clarity without the verbosity of
  full type inference everywhere.
- **Two engines, one semantics.** A bytecode compiler + stack VM is the
  fast execution path used by `nova run`, while a tree-walking interpreter
  is the reference engine used by the REPL. Both run on top of the *same*
  shared runtime semantics (`src/value.rs` + `src/runtime.rs`), so a
  program prints byte-identical output and reports identical diagnostics
  no matter which engine executes it.
- **Static checks before execution.** `nova check` (and the check phase
  inside `nova run`) reports every problem it can prove statically — all
  at once — so you fix a batch of errors instead of one at a time.

Nova is currently in its MVP phase. The pipeline is complete (lexer →
parser → static checker → engine), the CLI and REPL work, and the example
programs in [`examples/`](./examples) all run. There is no native codegen
yet — execution goes through the bytecode VM — so the language is fast for
a VM but not yet at Rust/C++ speed. The `llvm` cargo feature is reserved
for a later phase.

---

## Why Nova — Design Goals

| Goal | How Nova achieves it |
| --- | --- |
| Readability | Python-style indentation (4 spaces), a tiny keyword set, no braces, no semicolons. |
| Simplicity | Only five value types (`int`, `float`, `bool`, `string`, `list`) plus the internal `none`. A small operator set. No generics, no classes, no macros. |
| Type safety at the boundaries | Function parameters and return types are annotated; the checker verifies argument counts and initializer/annotation matches. |
| Performance ambition | A bytecode VM for fast execution; native codegen (LLVM/Cranelift) planned. Integer overflow is a runtime error, not silent wraparound. |
| Predictable semantics | One shared runtime module (`src/runtime.rs`) used by both engines. No two interpretations of the same operation. |
| Friendly errors | Every diagnostic carries a 1-based `line:column` position. Runtime errors are prefixed with `runtime error: `. Output goes to stdout, diagnostics to stderr. |
| Fast feedback | `nova check` runs only the static checks; `nova repl` lets you experiment with persistent state. |
| Honest scope | The roadmap lists what is *not* implemented. No hidden or half-working features. |

---

## Features

- **Variables.** `spark` (mutable) and `core` (immutable) bindings, with
  optional type annotations and mandatory initializers. Inner scopes may
  shadow outer names.
- **Functions.** `craft` declarations with typed parameters, an optional
  return type, and `yield` for return values. Recursion works. Functions
  see their parameters and the globals, but never their caller's local
  variables.
- **Control flow.** `when` / `otherwise when` / `otherwise` conditionals,
  `while` loops, `each ... in ...` loops, and `stop` / `next` loop
  control.
- **Output.** `echo expression` prints the value followed by a newline.
- **Types.** `int` (64-bit), `float` (64-bit), `bool`, `string` (Unicode),
  and `list` (a shared, mutable vector). The internal type `none` is the
  result of a function that returns nothing.
- **Lists.** Literals `[1, 2, 3]`, indexed reads `xs[i]`, indexed writes
  `xs[i] = value`, `len`, and `push`. Lists are reference values.
- **Built-in functions.** `range` (one, two, or three arguments), `len`,
  and `push`. A user `craft` with the same name shadows the built-in.
- **Static checking.** Five checks reported all at once: `stop`/`next`
  outside a loop, `yield` outside a `craft`, assignment to a visible
  `core`, wrong argument count for a same-file `craft`, and
  initializer/annotation type mismatch.
- **Two interchangeable engines.** Bytecode VM (`nova run`) and tree-walking
  interpreter (REPL), sharing one copy of the semantics.
- **REPL.** Persistent globals and functions across inputs, multi-line
  blocks, line editing, and history.
- **CLI.** `nova run`, `nova check`, `nova repl`, and `nova --help`.
- **Strict indentation.** Exactly four spaces per level; tabs and other
  indentation widths are errors.

---

## Non-Features — What Is Not Here

Nova is intentionally small. The following are **not** implemented and are
listed honestly so you know what to expect:

- Map / dictionary type
- File I/O, reading from stdin, or command-line arguments
- Modules or imports (every program is a single file)
- Error handling (`try`/`catch`/`throw`, `defer`, `panic`/`recover`)
- `match` / pattern matching
- Closures or first-class functions (functions cannot be passed or
  returned)
- Classes, objects, or interfaces
- `char`, `byte`, or `enum` types
- Bitwise operators, `**` (power), or `//` (floor division)
- Negative list indices or list slicing
- Package manager, code formatter, or LSP
- Native code generation (LLVM/Cranelift) — execution is bytecode

See [Roadmap](#roadmap) for where these fit in the plan.

---

## Requirements

- **Rust toolchain** — edition 2021 or later. Install from
  <https://rustup.rs/>.
- A C linker (the Rust toolchain provides one on most platforms; on
  Windows the MSVC or GNU toolchain works).

Nova has no system dependencies beyond what `cargo` fetches. The build
uses these crates: `clap` (CLI), `rustyline` (REPL line editing),
`thiserror`, and `criterion` (dev, benchmarks).

---

## Installation & Building

Clone the repository and build the release binary:

```sh
git clone https://github.com/aram44220/nova.git
cd nova
cargo build --release
```

The binary is written to `target/release/nova`. You can run it directly:

```sh
./target/release/nova --help
```

Or install it into your Cargo binary directory:

```sh
cargo install --path .
nova --help
```

### Windows / Cyrillic-path note

If the repository lives under a path containing non-ASCII characters
(OneDrive folders with Cyrillic names, for example), the MSYS2/GNU linker
may fail with errors such as `cannot find ... .rcgu.o`. This is a linker
limitation, not a Nova bug. Work around it by pointing `CARGO_TARGET_DIR`
at an ASCII path:

```powershell
$env:CARGO_TARGET_DIR = "C:\nova-target"
cargo build --release
```

On Windows the built binary will be at
`C:\nova-target\release\nova.exe`.

---

## Quick Start

Create a file named `hello.nova`:

```nova
// The simplest possible Nova program.
echo "Hello, Nova"
```

Run it:

```sh
nova run hello.nova
```

Output:

```text
Hello, Nova
```

Check it for static errors without running:

```sh
nova check hello.nova
```

Start the interactive REPL:

```sh
nova repl
```

```text
Nova REPL — type `exit` or press Ctrl-D to quit.
nova> echo 1 + 2
3
nova> exit
```

---

## Language Basics

### Hello world

The whole program is a single statement that prints a string:

```nova
echo "Hello, world"
```

`echo` takes exactly one expression, evaluates it, and prints it followed
by a newline. Strings are printed **without** surrounding quotes:

```nova
echo "Nova"
```

prints:

```text
Nova
```

Numbers, booleans, lists, and the special `none` value print as you would
expect from their source form:

```nova
echo 42
echo 3.5
echo true
echo [1, 2, 3]
echo 1 == 1
```

Output:

```text
42
3.5
true
[1, 2, 3]
true
```

### Comments

Comments start with `//` and run to the end of the line. There are no
block comments.

```nova
// This is a comment.
echo 1 + 2  // trailing comment after a statement
```

A line that contains only a comment (or only whitespace and a comment)
produces no token, so it does not interrupt a block:

```nova
when true
    echo "inside"
    // a comment-only line inside a block is fine
    echo "still inside"
```

### Variables: `spark` vs `core`

Nova has two binding keywords:

- **`spark`** declares a **mutable** variable. You can reassign it later.
- **`core`** declares an **immutable** variable. Reassigning it is an
  error (caught statically when the binding is visible, and at runtime
  otherwise).

Every variable declaration requires an initializer; the type annotation is
optional.

```nova
spark name = "Nova"          // mutable, type inferred as string
spark count int = 0          // mutable, explicitly int
core PI = 3.14               // immutable, type inferred as float
core greeting string = "hi"  // immutable, explicitly string
```

Reassigning a `spark` is fine:

```nova
spark x = 1
x = x + 1
echo x
```

Output:

```text
2
```

Reassigning a `core` is an error:

```nova
core answer = 42
answer = 43
```

Running this produces:

```text
cannot assign to core variable 'answer' at 2:1
```

The check phase also catches the same mistake (see
[Static Checking](#static-checking)).

### Type annotations

Type annotations go between the name and the `=`:

```nova
spark n int = 5
spark f float = 1.5
spark ok bool = true
spark s string = "text"
spark xs list = [1, 2, 3]
```

If an annotation is present but the initializer has a different statically
known type, the checker reports it:

```nova
spark n int = 1.0
```

```text
'n' is declared as int but initialized with float at 1:11
```

When the initializer's type is not statically known (for example, a call
to a `craft` without a return annotation), the check is deferred to
runtime, where the same message is emitted as a `runtime error:`.

### Scope and shadowing

A block (`when`, `while`, `each`, or `craft` body) opens a new scope.
Variables declared inside a block are local to that block and disappear
when the block ends. An inner declaration **shadows** an outer one with the
same name; the outer binding is unchanged.

```nova
spark x = 1
when true
    spark x = 10        // shadows the outer x inside this block
    echo x
echo x                  // the outer x is still 1
```

Output:

```text
10
1
```

Loop bodies also get their own scope:

```nova
each i in range(2)
    spark doubled int = i * 2
    echo doubled
```

Output:

```text
0
2
```

`craft` bodies have their own scoping rule (see
[Functions — scope rules](#scope-rules)).

---

## Data Types

Nova has five value types plus the internal `none`.

| Type | Description | Literal example |
| --- | --- | --- |
| `int` | 64-bit signed integer (`i64`) | `42`, `-7`, `0` |
| `float` | 64-bit floating point (`f64`) | `3.14`, `0.5`, `-2.0` |
| `bool` | Boolean | `true`, `false` |
| `string` | Unicode string | `"Nova"`, `"нова"` |
| `list` | Shared, mutable vector of values | `[1, 2, 3]`, `[]` |
| `none` | The result of a function that returns nothing | (no literal) |

### `int`

Integers are 64-bit signed values. Integer arithmetic:

```nova
echo 7 + 3     // 10
echo 7 - 3     // 4
echo 7 * 3     // 21
echo 7 / 2     // 3  (truncates toward zero)
echo 7 % 3     // 1  (remainder)
```

Truncation toward zero means the result is rounded toward zero, not toward
negative infinity:

```nova
echo -7 / 2    // -3
echo 7 / -2    // -3
echo -7 % 3    // -1  (sign follows the dividend)
```

`%` (remainder) is defined only for `int`. Using it with floats is a
runtime error.

Integer overflow is a runtime error (Nova does not silently wrap):

```nova
echo 9223372036854775807 + 1
```

```text
runtime error: integer overflow at 1:6
```

### `float`

Floats are 64-bit IEEE-754 doubles. Float arithmetic keeps the fractional
part. Whole-valued floats print with a `.0` suffix so they stay
distinguishable from integers:

```nova
echo 7.0 / 2.0    // 3.5
echo 1.5 + 2.5    // 4.0
echo 6.0 / 2.0    // 3.0  (not "3")
```

Float literals **must** have a digit on both sides of the decimal point:
`0.5` is valid, but `.5` and `1.` are rejected by the lexer.

### `bool`

Booleans are `true` and `false`. They are produced by comparison and
logical operators, and consumed by `when`/`while` conditions and `and` /
`or` / `not`:

```nova
echo 1 < 2          // true
echo true and false // false
echo not true       // false
```

A `when` condition must be a `bool`; passing any other type is a runtime
error:

```nova
when 1
    echo "no"
```

```text
runtime error: when condition must be bool, found int at 1:6
```

### `string`

Strings are sequences of Unicode characters. See the dedicated
[Strings](#strings) section for full details. Quick examples:

```nova
echo "Hello, " + "Nova"   // Hello, Nova
echo len("нова")          // 4
```

### `list`

Lists are ordered, mutable collections of values. See the dedicated
[Lists](#lists) section for full details. Quick examples:

```nova
spark xs = [1, 2, 3]
echo xs[0]       // 1
push(xs, 4)
echo len(xs)     // 4
```

### `none`

`none` is the value produced by a function that reaches the end of its
body without a `yield`, or by `push` (which mutates in place). It is not a
type you can annotate, and it has no literal — you cannot write `none` in
source. It shows up in output:

```nova
craft greet()
    echo "hi"
echo greet()
```

Output:

```text
hi
none
```

`push` returns `none`:

```nova
spark xs = []
echo push(xs, 1)
```

Output:

```text
none
```

---

## Operators

### Arithmetic

| Operator | Meaning | Applies to |
| --- | --- | --- |
| `+` | Addition | `int`, `float`, `string` (concatenation) |
| `-` | Subtraction | `int`, `float` |
| `*` | Multiplication | `int`, `float` |
| `/` | Division | `int`, `float` |
| `%` | Remainder | `int` only |

All arithmetic operators are left-associative. `*`, `/`, `%` bind tighter
than `+`, `-`.

Mixing `int` and `float` produces a `float`:

```nova
echo 3 + 0.5    // 3.5
echo 3 * 1.5    // 4.5
echo 3.0 - 1    // 2.0
```

`int / int` returns an `int` (truncated toward zero); `float / float`
returns a `float`. Dividing by zero (integer or float) is a runtime error.

Unary `-` negates a number:

```nova
echo -5        // -5
echo -2.5      // -2.5
echo -(3 + 4)  // -7
```

Negating a non-number is a runtime error:

```nova
echo -"a"
```

```text
runtime error: cannot negate string at 1:6
```

### Comparison

| Operator | Meaning |
| --- | --- |
| `==` | Equal |
| `!=` | Not equal |
| `<` | Less than |
| `>` | Greater than |
| `<=` | Less than or equal |
| `>=` | Greater than or equal |

Comparisons may **not** be chained. Use parentheses to combine:

```nova
spark x = 5
when (x > 0) and (x < 10)
    echo "in range"
```

Attempting to chain is a parse error:

```nova
spark x = 0 < 5 < 10
```

```text
comparison operators cannot be chained; add parentheses at 1:17
```

`int` and `float` may be compared numerically:

```nova
echo 1 < 1.5     // true
echo 2.0 == 2    // true
echo 3 >= 3.0    // true
```

Comparing values of unrelated types is a runtime error:

```nova
echo 1 == "a"
```

```text
runtime error: cannot compare int with string at 1:6
```

Lists may be compared with `==` and `!=` (by deep contents) but **not**
with `<`, `>`, `<=`, `>=`. See [Lists — equality](#equality).

Strings compare lexicographically by Unicode scalar value:

```nova
echo "abc" < "abd"   // true
echo "a" < "ab"      // true
```

### Logical

| Operator | Meaning | Operands |
| --- | --- | --- |
| `and` | Short-circuit conjunction | both must be `bool` |
| `or` | Short-circuit disjunction | both must be `bool` |
| `not` | Prefix negation | operand must be `bool` |

`and` evaluates its right operand only if the left is `true`. `or`
evaluates its right operand only if the left is `false`. This short-circuit
behavior means a failing right operand is never evaluated:

```nova
echo false and (1 / 0 == 0)   // false — no division by zero
echo true or (1 / 0 == 0)     // true
```

Both operands of `and`/`or` must be `bool`:

```nova
echo 1 and true
```

```text
runtime error: operand of 'and' must be bool, found int at 1:6
```

`not` is a prefix operator. It binds looser than comparisons but tighter
than `and`:

```nova
echo not (1 == 2)   // true
echo not true       // false
echo not not true   // true
```

`not` may not be used as the operand of an arithmetic operator; `1 + not a`
is a parse error.

### String operators

`+` concatenates strings. Comparison operators compare strings
lexicographically:

```nova
echo "ab" + "cd"      // abcd
echo "abc" < "abd"    // true
echo "abc" == "abc"   // true
```

Adding a string to a number is a runtime error:

```nova
echo "a" + 1
```

```text
runtime error: cannot apply '+' to string and int at 1:8
```

### Precedence

From lowest to highest binding power:

| Precedence | Operator(s) | Associativity |
| --- | --- | --- |
| 1 (lowest) | `or` | left |
| 2 | `and` | left |
| 3 | `==` `!=` `<` `>` `<=` `>=` | non-associative (no chaining) |
| 4 | `+` `-` | left |
| 5 | `*` `/` `%` | left |
| 6 | unary `-` | prefix |
| 7 (highest) | call `f(...)`, index `a[i]` | postfix |

`not` sits between comparison and `and`: it binds tighter than `and` but
looser than the comparison operators. Examples:

```nova
1 + 2 * 3            // 7       (multiplication first)
(1 + 2) * 3          // 9
a == b and c < d or e   // ((a == b) and (c < d)) or e
not a == b           // not (a == b)
not a and b          // (not a) and b
-a * b               // (-a) * b
f(1) + g(2)          // calls bind tightest
xs[0] + ys[1]        // indexing binds tightest
```

---

## Strings

String literals are enclosed in double quotes. They may contain any
Unicode character except a raw newline or a raw tab (use `\n` and `\t`
instead).

```nova
echo "Hello, Nova"
echo "нова"
```

### Escape sequences

Only these four escape sequences are recognized; any other backslash
sequence is a lexer error.

| Escape | Produces |
| --- | --- |
| `\n` | newline |
| `\t` | tab |
| `\"` | double quote |
| `\\` | backslash |

```nova
echo "line1\nline2"
echo "tab\there"
echo "quote: \"hi\""
echo "backslash: \\"
```

Unknown escapes are rejected:

```nova
echo "a\qb"
```

```text
unknown escape sequence '\q' at 1:4
```

A raw newline inside a string literal makes it unterminated:

```nova
echo "a
b"
```

```text
unterminated string literal at 1:6
```

### Concatenation

`+` concatenates two strings:

```nova
spark who = "Nova"
echo "Hello, " + who
```

Output:

```text
Hello, Nova
```

You can build longer strings by repeated concatenation (there is no
string interpolation):

```nova
echo "a" + "b" + "c"
```

### Comparison

Strings compare lexicographically by Unicode scalar value:

```nova
echo "apple" < "banana"   // true
echo "abc" == "abc"       // true
echo "a" != "b"           // true
```

### `len`

`len` returns the number of Unicode characters (scalar values) in a
string, as an `int`:

```nova
echo len("Nova")    // 4
echo len("нова")    // 4
echo len("")        // 0
```

### Iterating over characters

`each` iterates over the Unicode characters of a string. Each character is
a single-character string:

```nova
each c in "но"
    echo c
```

Output:

```text
н
о
```

This makes it easy to process text character by character:

```nova
spark count int = 0
each c in "hello"
    when c == "l"
        count = count + 1
echo count
```

Output:

```text
2
```

---

## Lists

Lists are ordered, mutable collections of values. They are reference
values: assigning a list to another variable does **not** copy it.

### Literals

A list literal is a comma-separated sequence of expressions inside square
brackets. There must be **no trailing comma**.

```nova
spark numbers = [3, 1, 4, 1, 5]
spark empty = []
spark mixed = ["a", 1, true]
spark nested = [[1, 2], [3, 4]]
```

A trailing comma is a parse error:

```nova
spark xs = [1, 2,]
```

```text
expected an expression, found ']' at 1:18
```

### Indexing (read)

Read an element with `xs[i]`. Indexes are zero-based and must be `int`:

```nova
spark xs = [10, 20, 30]
echo xs[0]   // 10
echo xs[2]   // 30
```

Indexes out of range, negative indexes, and non-int indexes are runtime
errors:

```nova
echo xs[5]
```

```text
runtime error: list index 5 is out of range (length 3) at 1:8
```

```nova
echo xs[-1]
```

```text
runtime error: list index -1 is out of range (length 3) at 1:8
```

```nova
echo xs["a"]
```

```text
runtime error: list index must be int, found string at 1:8
```

Only a `list` can be indexed. Indexing any other type is an error.

### Indexing (write)

Write an element with `xs[i] = value`. The target must be a bare name (not
a general expression):

```nova
spark xs = [1, 2, 3]
xs[0] = 9
echo xs
```

Output:

```text
[9, 2, 3]
```

The index is checked the same way as for reads.

You can mutate elements of a `core`-bound list, because `core` protects
the binding (the variable cannot be reassigned) but the list itself is
still mutable:

```nova
core xs = [1, 2, 3]
xs[0] = 9        // OK: mutates the list, not the binding
echo xs          // [9, 2, 3]
```

What you **cannot** do is reassign `xs` itself:

```nova
core xs = [1, 2]
xs = [3, 4]      // error
```

### `len`

`len` returns the number of elements in a list:

```nova
spark xs = [3, 1, 4, 1, 5]
echo len(xs)     // 5
echo len([])     // 0
```

### `push`

`push(list, value)` appends `value` to the list **in place** and returns
`none`:

```nova
spark xs = [1, 2]
push(xs, 3)
push(xs, 4)
echo xs          // [1, 2, 3, 4]
```

The first argument must be a list:

```nova
push(1, 2)
```

```text
runtime error: push() expects a list as its first argument, found int at 1:1
```

### Reference semantics

A list is a reference (shared, mutable) value. Assigning a list variable
to another variable makes both names point at the **same** list; mutations
through one are visible through the other:

```nova
spark xs = [1, 2]
spark ys = xs
push(ys, 3)
echo xs          // [1, 2, 3]
echo ys          // [1, 2, 3]
```

Likewise, indexed writes propagate:

```nova
spark a = [1, 2]
spark b = a
b[0] = 99
echo a           // [99, 2]
```

There is no built-in copy operation. To duplicate a list, you must build a
new one element by element:

```nova
spark original = [1, 2, 3]
spark copy = []
each v in original
    push(copy, v)
copy[0] = 99
echo original    // [1, 2, 3]
echo copy        // [99, 2, 3]
```

(This works because `each` can iterate over a list — each iteration binds
`v` to the next element.)

### Nested lists

Lists may contain other lists. Indexing chains work for reads:

```nova
spark grid = [[1, 2], [3, 4]]
echo grid[1][1]   // 4
```

### Equality

`==` and `!=` compare lists by **deep contents**:

```nova
echo [1, 2] == [1, 2]   // true
echo [1, 2] == [2, 1]   // false
echo [1, 2] != [1, 2]   // false
```

Two distinct list objects with the same contents are equal:

```nova
spark a = [1, 2]
spark b = [1, 2]
echo a == b      // true
```

The ordering operators `<`, `>`, `<=`, `>=` reject lists:

```nova
echo [1] < [2]
```

```text
runtime error: cannot compare list with list at 1:8
```

### Iterating over a list

`each` iterates over the elements of a list:

```nova
spark sum int = 0
each n in [1, 2, 3, 4]
    sum = sum + n
echo sum
```

Output:

```text
10
```

---

## Control Flow

### `when` / `otherwise when` / `otherwise`

Conditionals use `when`, `otherwise when`, and `otherwise`. There is
**no** `else` keyword:

```nova
spark score int = 85
when score >= 90
    echo "A"
otherwise when score >= 80
    echo "B"
otherwise when score >= 70
    echo "C"
otherwise
    echo "F"
```

Output:

```text
B
```

The `otherwise` branch is optional. A `when` may stand alone:

```nova
spark x = 5
when x > 0
    echo "positive"
```

Conditions must be `bool`. Exactly one branch's body runs.

### `while`

`while cond` repeats its body as long as `cond` evaluates to `true`:

```nova
spark i int = 0
while i < 3
    echo i
    i = i + 1
```

Output:

```text
0
1
2
```

The condition is checked before each iteration, so a `while` whose
condition is initially `false` never runs.

### `each` + `range`

`each name in iterable` runs the body once per item, binding `name` to the
current item. The loop variable is a fresh binding in its own scope each
iteration.

`range` is the built-in way to produce integer sequences, and it works
**only** as the iterable of an `each` (using `range` elsewhere is a runtime
error). It has three forms:

| Form | Produces |
| --- | --- |
| `range(n)` | `0, 1, …, n-1` |
| `range(start, end)` | `start, start+1, …, end-1` |
| `range(start, end, step)` | `start, start+step, …` while below `end` (step may be negative) |

`step` may not be zero, and all arguments must be `int`.

One-argument form:

```nova
each i in range(4)
    echo i
```

Output:

```text
0
1
2
3
```

Two-argument form:

```nova
each i in range(2, 5)
    echo i
```

Output:

```text
2
3
4
```

Three-argument form with a positive step:

```nova
each i in range(0, 10, 3)
    echo i
```

Output:

```text
0
3
6
9
```

Three-argument form with a negative step counts down:

```nova
each i in range(5, 0, -2)
    echo i
```

Output:

```text
5
3
1
```

`range(0, 3, 0)` is rejected:

```text
runtime error: range() step cannot be zero
```

You can also iterate over a string (characters) or a list (elements) with
`each`:

```nova
each c in "abc"
    echo c

each n in [10, 20, 30]
    echo n
```

### `stop` and `next`

`stop` exits the innermost loop immediately. `next` skips the rest of the
current iteration and continues with the next one.

```nova
spark i int = 0
while i < 10
    i = i + 1
    when i % 2 == 0
        next
    when i > 7
        stop
    echo i
```

Output:

```text
1
3
5
7
```

`stop` and `next` outside any loop are errors (caught statically by
`nova check` and at runtime otherwise):

```nova
stop
```

```text
stop outside of a loop at 1:1
```

---

## Functions

Functions are declared with `craft`. They take typed parameters, may
declare a return type, and return values with `yield`.

### Declaration

```nova
craft name(param1 type1, param2 type2, ...) rettype
    body
```

- The parameter list is comma-separated.
- **Every parameter requires a type annotation.**
- The return type annotation is optional; omit it when the function
  returns nothing or when you do not want to annotate.
- The body is an indented block.
- `yield expression` returns the value of the expression.

A simple function:

```nova
craft double(n int) int
    yield n * 2

echo double(21)
```

Output:

```text
42
```

A function without a return type:

```nova
craft greet(name string)
    echo "Hello, " + name

greet("Nova")
```

Output:

```text
Hello, Nova
```

### Returning a value: `yield`

`yield expression` evaluates the expression and returns it from the
function. Execution of the function body stops at the first `yield`
reached:

```nova
craft absolute(n int) int
    when n < 0
        yield -n
    yield n

echo absolute(-5)   // 5
echo absolute(5)    // 5
```

A function that reaches the end of its body without a `yield` returns
`none`:

```nova
craft noop()
    spark x = 1

echo noop()
```

Output:

```text
none
```

`yield` outside a `craft` is an error (static and runtime):

```nova
yield 1
```

```text
yield outside of a craft at 1:1
```

### Parameters

Parameters are passed by value for scalar types (`int`, `float`, `bool`,
`string`) and by reference for `list` (because lists are reference values
— mutating a list parameter is visible to the caller).

Parameter types are checked at both static and runtime. A wrong argument
count is reported by the checker for functions declared in the same file;
a wrong argument type is reported at runtime.

```nova
craft add(a int, b int) int
    yield a + b

echo add(2, 3)      // 5
echo add(2, 3.0)    // runtime error: argument 'b' of 'add' expects int, found float
```

### Recursion

Functions may call themselves:

```nova
craft fib(n int) int
    when n < 2
        yield n
    yield fib(n - 1) + fib(n - 2)

spark i int = 0
while i < 10
    echo fib(i)
    i = i + 1
```

Output:

```text
0
1
1
2
3
5
8
13
21
34
```

Functions may also call functions declared later in the file, because all
top-level `craft` declarations are registered before execution begins.

### Scope rules

A `craft` body sees:

- its own parameters,
- the **globals** (top-level `spark` and `core` variables and other
  `craft` declarations),
- variables declared inside its own body.

It does **not** see the local variables of its caller:

```nova
core base int = 10
craft add(x int) int
    yield x + base      // base is a global — visible

echo add(5)             // 15
```

```nova
craft f() int
    yield hidden        // hidden is a local of g — not visible

craft g() int
    spark hidden int = 1
    yield f()

echo g()
```

```text
runtime error: unknown name 'hidden' at 2:11
```

This is intentional: functions are pure with respect to their caller's
locals, which makes reasoning about them easier.

### Returning from inside a loop

`yield` inside a loop inside a function exits the loop and the function,
returning the yielded value:

```nova
craft first_even() int
    each n in range(10)
        when n % 2 == 0
            yield n
    yield -1

echo first_even()
```

Output:

```text
0
```

---

## Built-In Functions

Nova provides three built-in functions: `range`, `len`, and `push`. A user
`craft` with the same name shadows the built-in.

### `range`

`range` produces an arithmetic progression of integers. It works **only**
as the iterable of an `each`; using it anywhere else (e.g., as an argument
to `echo`) is a runtime error.

| Form | Result |
| --- | --- |
| `range(n)` | `0, 1, …, n-1` |
| `range(start, end)` | `start, start+1, …, end-1` |
| `range(start, end, step)` | `start, start+step, …` while below `end` (or above, if step is negative) |

Rules:

- All arguments must be `int`.
- `step` may not be `0`.
- With a positive step, values are produced while `current < end`.
- With a negative step, values are produced while `current > end`.

```nova
each i in range(3)          // 0, 1, 2
each i in range(1, 4)       // 1, 2, 3
each i in range(0, 6, 2)    // 0, 2, 4
each i in range(5, 0, -1)   // 5, 4, 3, 2, 1
```

Using `range` outside `each`:

```nova
echo range(3)
```

```text
runtime error: 'range' can only be used as the iterable of 'each' at 1:6
```

### `len`

`len(x)` returns the length of `x` as an `int`:

- for a `list`, the number of elements;
- for a `string`, the number of Unicode characters.

```nova
echo len([1, 2, 3])    // 3
echo len("Nova")       // 4
echo len([])           // 0
echo len("")           // 0
```

`len` of any other type is a runtime error:

```nova
echo len(42)
```

```text
runtime error: len() expects a list or string, found int at 1:5
```

### `push`

`push(list, value)` appends `value` to `list` in place and returns `none`.
The first argument must be a list.

```nova
spark xs = [1, 2]
push(xs, 3)
echo xs            // [1, 2, 3]
```

Because lists are reference values, pushing through any reference to the
list is visible through all of them (see [Lists — reference
semantics](#reference-semantics)).

### Shadowing built-ins

A user `craft` named `len`, `push`, or `range` takes precedence over the
built-in of the same name:

```nova
craft len(x string) int
    yield 99

echo len("anything")
```

Output:

```text
99
```

---

## Error Handling Philosophy

Nova does not have exceptions, `try`/`catch`, or result types. Instead,
errors are reported as diagnostics and the program terminates. This keeps
the language small and predictable: every operation either succeeds or
stops the program with a clear message.

### Message format

Every error is printed as:

```text
<message> at <line>:<col>
```

`line` and `col` are 1-based and point at the token that caused the
problem. For example:

```text
cannot assign to core variable 'x' at 2:1
runtime error: division by zero at 1:6
```

### Runtime errors

Errors discovered while the program runs are prefixed with
`runtime error: `. Examples:

- `runtime error: division by zero`
- `runtime error: integer overflow`
- `runtime error: unknown name 'x'`
- `runtime error: list index 5 is out of range (length 3)`
- `runtime error: cannot apply '+' to string and int`

### Exit codes

- `nova run <file>` exits with code **0** on success and **1** on any
  error (lexer, parser, static check, or runtime).
- `nova check <file>` exits with code **0** if the program passes the
  static checks and **1** otherwise.

### Streams

- Program output (from `echo`) goes to **stdout**.
- Diagnostics (errors) go to **stderr**.

This makes it safe to pipe `nova run` output into another program:

```sh
nova run program.nova | wc -l
```

### Static vs. runtime errors

The static checker runs before execution and reports everything it can
prove. Anything the checker cannot prove (for example, the type returned by
a `craft` without a return annotation) is left to the runtime, which
repeats the checks with concrete values. So a program that passes
`nova check` may still fail at run time — for instance, with a division by
zero or an out-of-range list index.

---

## Static Checking

`nova check <file>` parses the program and runs the static checker
without executing it. The checker reports **all** errors it finds in a
single pass, rather than stopping at the first one. This lets you fix a
batch of issues at once.

The five checks are:

| # | Check | Example error |
| --- | --- | --- |
| 1 | `stop` outside a loop | `stop outside of a loop at 1:1` |
| 2 | `next` outside a loop | `next outside of a loop at 1:1` |
| 3 | `yield` outside a `craft` | `yield outside of a craft at 1:1` |
| 4 | Assignment to a visible `core` | `cannot assign to core variable 'x' at 2:1` |
| 5 | Wrong argument count for a same-file `craft` | `function 'add' expects 2 argument(s), found 1 at 3:6` |
| 6 | Initializer type does not match its annotation | `'x' is declared as int but initialized with float at 1:11` |

> Note: there are actually six checks if you count the
> initializer/annotation mismatch separately; the list above numbers them
> for clarity.

### "All errors at once"

A program with multiple violations reports every one of them:

```nova
stop
yield 1
next
```

```text
stop outside of a loop at 1:1
yield outside of a craft at 2:1
next outside of a loop at 3:1
```

### What the checker does not catch

The checker only reports what it can prove statically. It does **not**:

- run the program,
- track values (only types, and only when known),
- check argument **types** at call sites (only counts),
- check list index bounds,
- detect division by zero or integer overflow,
- check that a `when`/`while` condition is `bool` (that is runtime),
- verify the type returned by `yield` against a return annotation.

All of these are checked at runtime instead.

### Assignment to `core`

Assigning to a `core` variable that is statically visible is reported:

```nova
core x = 1
x = 2
```

```text
cannot assign to core variable 'x' at 2:1
```

This also applies from nested blocks and from inside a `craft`:

```nova
core x = 1
when true
    x = 2
```

```text
cannot assign to core variable 'x' at 3:5
```

A parameter with the same name as a `core` global shadows it, so assigning
to the parameter is allowed:

```nova
core x = 1
craft f(x int) int
    x = 2
    yield x
```

### Wrong argument count

For a `craft` declared in the same file, the checker verifies that every
call has the right number of arguments:

```nova
craft add(a int, b int) int
    yield a + b

echo add(1)
```

```text
function 'add' expects 2 argument(s), found 1 at 3:6
```

This works even when the call appears before the declaration, because the
checker collects all function signatures first:

```nova
echo f()
craft f(a int) int
    yield a
```

```text
function 'f' expects 1 argument(s), found 0 at 1:6
```

Calls to unknown names (built-ins or names only known at runtime) are left
to the runtime.

### Initializer/annotation mismatch

When both a type annotation and a statically known initializer type are
present and differ, the checker reports it:

```nova
spark x int = 1.0
```

```text
'x' is declared as int but initialized with float at 1:11
```

```nova
spark s bool = "hi"
```

```text
's' is declared as bool but initialized with string at 1:12
```

```nova
spark xs list = 1
```

```text
'xs' is declared as list but initialized with int at 1:17
```

When the initializer type is not statically known (e.g., a call to a
`craft` without a return annotation), the check is deferred to runtime.

---

## Command-Line Interface

The `nova` binary provides these subcommands:

| Command | Description |
| --- | --- |
| `nova run <file>` | Parse, statically check, and execute a file. |
| `nova check <file>` | Parse and run the static checks; do not execute. |
| `nova repl` | Start the interactive REPL. |
| `nova --help` | Print help and exit. |

With no subcommand, `nova` prints help and exits with code 0.

### `nova run <file>`

Runs a Nova program. Exits `0` on success, `1` on any error.

```sh
nova run examples/hello.nova
```

### `nova check <file>`

Runs the static checks without executing. Exits `0` if clean, `1` if any
check (or parse) fails.

```sh
nova check examples/hello.nova
```

### `nova repl`

Starts the interactive REPL. See [REPL Guide](#repl-guide).

### `nova --help`

Prints usage information.

---

## REPL Guide

The REPL lets you experiment with Nova interactively. Start it with:

```sh
nova repl
```

It prints a one-line banner (to stderr, so piped sessions only see program
output on stdout):

```text
Nova REPL — type `exit` or press Ctrl-D to quit.
nova>
```

### Persistent state

Globals and `craft` declarations persist across inputs. You can define a
function in one line and call it later:

```text
nova> craft double(n int) int
    yield n * 2

nova> echo double(21)
42
```

### Multi-line blocks

A line that ends with `:` starts a multi-line block. The REPL switches to a
continuation prompt (`...> `) and keeps reading until you enter a blank
line, at which point the whole block is submitted:

```text
nova> craft fib(n int) int
...>     when n < 2
...>         yield n
...>     yield fib(n - 1) + fib(n - 2)
...>
nova> echo fib(10)
55
```

### Quitting

- Type `exit` (on its own line) and press Enter.
- Or press **Ctrl-D**.

### Canceling input

Press **Ctrl-C** to discard the current input (including any partial
multi-line block) and return to a fresh prompt. The session continues.

### Errors in the REPL

Errors are printed and do **not** end the session. You can keep typing:

```text
nova> echo 1 / 0
runtime error: division by zero at 1:6
nova>
```

---

## Architecture

Nova's execution pipeline is a classic compiler front-end followed by one
of two interchangeable back-ends.

### Pipeline

```text
source text
    │
    ▼
┌──────────┐    tokens    ┌──────────┐    AST     ┌──────────┐
│  lexer   │ ───────────► │  parser  │ ─────────► │  static  │
│ (manual) │              │ (Pratt + │            │ checker  │
│          │              │   rec.   │            │          │
└──────────┘              │ descent) │            └────┬─────┘
                          └──────────┘                 │
                                                       │ errors?
                                                       ▼
                                          ┌────────────────────────┐
                                          │       execute          │
                                          │  ┌──────────────────┐  │
                                          │  │ compiler → VM    │  │  ← nova run
                                          │  │   (bytecode)     │  │
                                          │  └──────────────────┘  │
                                          │  ┌──────────────────┐  │
                                          │  │ tree-walking     │  │  ← nova repl
                                          │  │ interpreter      │  │
                                          │  └──────────────────┘  │
                                          └────────────┬───────────┘
                                                       │
                                                       ▼
                                                  output / errors
```

### Components

| Component | Location | Responsibility |
| --- | --- | --- |
| Lexer | `src/lexer/` | Splits source into tokens, handles indentation, rejects tabs. |
| Parser | `src/parser/` | Builds the AST with a Pratt expression parser and recursive-descent statements. |
| Checker | `src/check.rs` | Runs the five/six static checks, reports all errors at once. |
| Value | `src/value.rs` | The `Value` type (`int`, `float`, `bool`, `string`, `list`, `none`) and its `Display`. |
| Runtime | `src/runtime.rs` | Shared semantics: arithmetic, comparison, indexing, `len`, `push`, `range`, diagnostics. |
| Interpreter | `src/interp/` | Tree-walking evaluator (reference engine; used by the REPL). |
| Compiler | `src/compiler/` | Compiles the AST to bytecode. |
| VM | `src/vm/` | Stack virtual machine that runs the bytecode (used by `nova run`). |
| REPL | `src/repl.rs` | Interactive loop with persistent state and multi-line input. |
| CLI | `src/main.rs` | `run` / `check` / `repl` subcommands via `clap`. |

### Two engines, one semantics

The key design decision is that **both** engines run on top of the same
`src/runtime.rs` and `src/value.rs` modules. This means:

- A given program produces byte-identical output under both engines.
- A given program reports identical diagnostics (same messages, same
  positions) under both engines.
- There is exactly one definition of what `+`, `/`, `==`, indexing, etc.
  mean.

The bytecode VM is faster because it compiles the AST once into flat
instructions instead of re-walking the AST for every step. The
tree-walking interpreter is the reference implementation and is what the
REPL uses (so that globals/functions persist naturally).

### No native codegen yet

Execution is bytecode, not machine code. The `llvm` cargo feature exists
but is empty and reserved for a later phase.

---

## Examples Gallery

Each example below is a complete, runnable Nova program with its expected
output.

### 1. Hello

```nova
// The simplest possible Nova program.
echo "Hello, Nova"
```

```text
Hello, Nova
```

### 2. Fibonacci (recursive)

```nova
// Recursive Fibonacci: the first ten numbers.

craft fib(n int) int
    when n < 2
        yield n
    yield fib(n - 1) + fib(n - 2)

spark i int = 0
while i < 10
    echo fib(i)
    i = i + 1
```

```text
0
1
1
2
3
5
8
13
21
34
```

### 3. Sum of a range

```nova
// Sum the integers from 1 to 10 using each and range.

spark total int = 0
each n in range(1, 11)
    total = total + n
echo total
```

```text
55
```

### 4. List statistics

```nova
// Compute the length, sum, and average of a list of numbers.

spark numbers = [3, 1, 4, 1, 5, 9, 2, 6]

spark length int = len(numbers)
spark sum int = 0
each n in numbers
    sum = sum + n

spark average float = sum / length

echo length
echo sum
echo average
```

```text
8
31
3.875
```

### 5. FizzBuzz

```nova
// Classic FizzBuzz for 1 through 15.

each n in range(1, 16)
    when n % 15 == 0
        echo "FizzBuzz"
    otherwise when n % 3 == 0
        echo "Fizz"
    otherwise when n % 5 == 0
        echo "Buzz"
    otherwise
        echo n
```

```text
1
2
Fizz
4
Buzz
Fizz
7
8
Fizz
Buzz
11
Fizz
13
14
FizzBuzz
```

### 6. Nested lists and reference semantics

```nova
// Build a small matrix, mutate it, and observe reference aliasing.

spark grid = [[1, 2], [3, 4]]
echo grid[0][0]
echo grid[1][1]

// Mutate an element.
grid[0][0] = 99
echo grid

// Aliasing: alias and grid share the same list of rows.
spark alias = grid
alias[1][1] = 100
echo grid
```

```text
1
4
[[99, 2], [3, 4]]
[[99, 2], [3, 100]]
```

### 7. Scope and shadowing

```nova
// Demonstrate block scoping, shadowing, and craft scope rules.

spark x int = 1

when true
    spark x int = 2        // shadows the outer x inside this block
    echo x

echo x                      // outer x is unchanged

craft readGlobal() int
    yield x                 // sees the global x

echo readGlobal()
```

```text
2
1
1
```

### 8. Counting characters in a string

```nova
// Count how many times each vowel appears in a string.

spark text string = "the quick brown fox"

spark a int = 0
spark e int = 0
spark i int = 0
spark o int = 0
spark u int = 0

each c in text
    when c == "a"
        a = a + 1
    otherwise when c == "e"
        e = e + 1
    otherwise when c == "i"
        i = i + 1
    otherwise when c == "o"
        o = o + 1
    otherwise when c == "u"
        u = u + 1

echo a
echo e
echo i
echo o
echo u
```

```text
0
1
1
1
1
```

---

## Syntax Quick Reference

A compact cheat-sheet for the whole language.

### Declarations

| Construct | Syntax |
| --- | --- |
| Mutable variable | `spark name [type] = value` |
| Immutable variable | `core name [type] = value` |
| Function | `craft name(param type, ...) [rettype]` + indented body |
| Return value | `yield expression` |

### Statements

| Construct | Syntax |
| --- | --- |
| Print | `echo expression` |
| Assignment | `name = expression` |
| Indexed assignment | `name[index] = expression` |
| Conditional | `when cond` / `otherwise when cond` / `otherwise` |
| While loop | `while cond` |
| For-each loop | `each name in iterable` |
| Break loop | `stop` |
| Continue loop | `next` |
| Call for effect | `name(args)` |

### Expressions

| Construct | Syntax |
| --- | --- |
| Integer literal | `42`, `-7` |
| Float literal | `3.14`, `0.5` |
| String literal | `"text"`, `"\n"` |
| Bool literal | `true`, `false` |
| List literal | `[1, 2, 3]`, `[]` |
| Variable | `name` |
| Arithmetic | `+ - * / %` |
| Comparison | `== != < > <= >=` |
| Logical | `and or not` |
| Unary minus | `-value` |
| Call | `name(args)` |
| Index | `value[index]` |
| Grouping | `(expression)` |

### Type names (annotations)

`int`, `float`, `bool`, `string`, `list`.

### Keywords

The complete set of reserved words:

```text
spark  core  craft  yield  when  otherwise  each  in
while  stop  next  echo  true  false  and  or  not
```

`int`, `float`, `bool`, `string`, and `list` are type names (recognized
only in annotation positions), not general keywords.

---

## Common Mistakes

A list of errors that trip up newcomers, with explanations.

### 1. Using `else` instead of `otherwise`

Nova has no `else`. Use `otherwise` (and `otherwise when`):

```nova
when x > 0
    echo "positive"
otherwise
    echo "non-positive"
```

Using `else` gives: `expected 'otherwise', found identifier 'else'`.

### 2. Chaining comparisons

`a < b < c` is invalid. Use `and`:

```nova
when (a < b) and (b < c)
    echo "in order"
```

### 3. Forgetting the initializer

Every `spark`/`core` declaration needs an initializer:

```nova
spark x        // error: expected '=', found end of line
spark x = 0    // OK
```

### 4. Declaring a function parameter without a type

Parameters require a type annotation:

```nova
craft f(a)        // error
craft f(a int)    // OK
```

### 5. Using tabs or wrong indentation

Blocks use exactly four spaces. Tabs and two-space indents are rejected:

```nova
when true
    echo "OK"     // 4 spaces — OK

when true
  echo "bad"      // 2 spaces — error
```

### 6. Trailing comma in a list

```nova
spark xs = [1, 2,]   // error
spark xs = [1, 2]    // OK
```

### 7. Using `range` outside `each`

```nova
echo range(3)        // error: 'range' can only be used as the iterable of 'each'
each i in range(3)   // OK
    echo i
```

### 8. Negative list indices

```nova
echo xs[-1]          // runtime error: list index -1 is out of range
```

### 9. Expecting `int / int` to be a float

`7 / 2` is `3` (int), not `3.5`. Use a float operand if you want a float
result:

```nova
echo 7 / 2        // 3
echo 7.0 / 2      // 3.5
echo 7 / 2.0      // 3.5
```

### 10. Forgetting that lists are reference values

```nova
spark a = [1, 2]
spark b = a
push(b, 3)
echo a            // [1, 2, 3] — a and b share the same list
```

### 11. Using `yield` outside a function

`yield` may only appear inside a `craft` body.

### 12. Using `stop`/`next` outside a loop

`stop` and `next` may only appear inside a `while` or `each` body.

---

## Edge Cases and Semantics Notes

This section collects subtle behaviors that are easy to miss.

### Integer division truncates toward zero

```nova
echo 7 / 2       // 3
echo -7 / 2      // -3  (not -4)
echo 7 / -2      // -3
echo -7 / -2     // 3
```

### Remainder sign follows the dividend

```nova
echo 7 % 3       // 1
echo -7 % 3      // -1
echo 7 % -3      // 1
echo -7 % -3     // -1
```

### `%` is integer-only

```nova
echo 5.0 % 2.0
```

```text
runtime error: '%' is not defined for float
```

### Whole floats print with `.0`

```nova
echo 6.0 / 2.0   // 3.0  (not "3")
echo 2.0 * 2.0   // 4.0
```

### `none` has no literal

You cannot write `none` in source. It appears only as the output of a
function that returns nothing or of `push`.

### `and`/`or` require bool operands

```nova
echo 1 and true
```

```text
runtime error: operand of 'and' must be bool, found int
```

Unlike many languages, Nova does not treat non-zero integers or non-empty
strings as truthy. Only `true` is truthy.

### `not` cannot be an arithmetic operand

```nova
spark x = 1 + not true    // parse error
```

`not` is a low-precedence prefix operator that may only appear where a
comparison-or-looser expression is expected. Use parentheses:

```nova
spark x = 1 + (not true)  // still a type error at runtime, but parses
```

Actually, `1 + false` is a type error too (`+` does not accept bool).
The point is that `not` must be parenthesized when used inside an
arithmetic expression.

### String concatenation is not arithmetic

`"a" + 1` is a type error, not `"a1"`. Convert manually (there is no
built-in `to_string` yet).

### `each` over a list gives elements, not indices

```nova
each n in [10, 20, 30]
    echo n
```

```text
10
20
30
```

### `push` returns `none`

```nova
spark xs = []
spark result = push(xs, 1)
echo result     // none
echo xs         // [1]
```

### Index assignment target must be a bare name

```nova
xs[0] = 1       // OK
f(x)[0] = 1     // parse error — only a bare name may be assigned through an index
```

### `core` list elements are still mutable

```nova
core xs = [1, 2]
xs[0] = 9       // OK: mutates the list, not the binding
xs = [3, 4]     // error: cannot reassign a core binding
```

### Empty range forms

`range(0)` yields nothing (the range `0..-1` is empty):

```nova
each i in range(0)
    echo i
// prints nothing
```

`range(3, 3)` also yields nothing.

---

## Roadmap

Nova's roadmap is organized into three horizons. None of these are
implemented today.

### Next (near term)

- Map / dictionary type
- Reading from stdin and basic file I/O
- Command-line argument access
- Negative list indices and list slicing
- A standard `craft` library (string/list helpers)
- `**` (power) and `//` (floor division) operators
- Bitwise operators (`&`, `|`, `^`, `~`, `<<`, `>>`)

### Later

- Modules and imports
- Error handling (`try`/`catch`/`throw`, `defer`)
- `char` and `byte` types
- `enum` types
- `match` / pattern matching
- Closures and first-class functions
- A code formatter
- A language server (LSP)

### Far future

- Classes, objects, and interfaces
- A package manager
- Native code generation (LLVM or Cranelift) behind the `llvm` cargo
  feature
- Generics
- Concurrency primitives

---

## FAQ

**Q: Why indentation instead of braces?**
A: Indentation is already the visual structure of most code. Making it
syntax removes the redundancy of braces and the style debates they cause.
Nova fixes the width at exactly four spaces to avoid ambiguity.

**Q: Why can't I chain comparisons like `a < b < c`?**
A: Chained comparisons hide the middle operand's role and complicate the
grammar and type checker. Nova asks you to be explicit:
`(a < b) and (b < c)`.

**Q: Why is `int / int` truncating division instead of floor division?**
A: Truncation toward zero matches C, Go, and Rust's `/` for signed
integers. It is the least surprising default. A floor-division operator
(`//`) is on the roadmap.

**Q: Why no negative list indices?**
A: The MVP keeps indexing simple and avoids the Python-style `xs[-1]`
convention. Negative indices are out of range. Slicing is on the roadmap.

**Q: Why are functions not first-class?**
A: First-class functions (closures) require capturing environments and
complicate the runtime model. Nova focuses on top-level `craft`
declarations that may recurse and call each other. Closures are planned for
later.

**Q: Why does `range` only work inside `each`?**
A: A range is not a value you can store, print, or pass around — it is an
iteration protocol. Restricting it to `each` keeps the type system small
(no "range" type) and the semantics clear.

**Q: What is the difference between `spark` and `core`?**
A: `spark` bindings are mutable; `core` bindings are immutable. Reassigning
a `core` is an error. Both use the same scoping rules. Note that a `core`
binding to a list still lets you mutate the list's elements — `core`
protects the binding, not the referenced object.

**Q: Why does `echo` print strings without quotes?**
A: `echo` is for output, not for serialization. If strings were quoted,
printing a sentence would produce `"Hello, world"` instead of
`Hello, world`. Lists print their elements without quotes around strings
for the same reason.

**Q: How do I read input from the user?**
A: You cannot yet. stdin reading is on the roadmap. Today, Nova programs
are pure: they take no input and produce output via `echo`.

**Q: How do I handle errors?**
A: You don't, in the exception sense. If an operation fails (division by
zero, out-of-range index, wrong type), the program stops with a clear
`runtime error:` message. This is intentional for the MVP; a
`try`/`catch` mechanism is on the roadmap.

**Q: Why is there no `else` keyword?**
A: Nova uses `otherwise` and `otherwise when` for clarity. `else` is a
reserved-ish word: using it where `otherwise` is expected produces a
helpful parse error: `expected 'otherwise', found identifier 'else'`.

**Q: Is Nova fast?**
A: For a bytecode VM, yes — it is substantially faster than the
tree-walking interpreter. It is not yet at native (Rust/C++) speed because
there is no native codegen. The `llvm` feature is reserved for that.

**Q: Can I use tabs for indentation?**
A: No. Tabs are rejected by the lexer with `tab characters are not
allowed, use 4 spaces`. Use exactly four spaces per level.

**Q: What happens if I mix `int` and `float`?**
A: The result is a `float`. `3 + 0.5` is `3.5`. `3 * 2.0` is `6.0`. The
exception is `/`: `int / int` stays `int` (truncating), while any
float operand makes it `float`.

**Q: How do I copy a list?**
A: There is no built-in copy. Build a new list by iterating:

```nova
spark original = [1, 2, 3]
spark copy = []
each v in original
    push(copy, v)
```

---

## Contributing

Nova is an open-source project. Contributions are welcome.

- **Report bugs** by opening an issue with a minimal reproduction: the
  source file, the command you ran, and the full output.
- **Propose features** by opening an issue describing the use case and why
  it fits Nova's philosophy.
- **Submit code** via pull requests. Before opening a PR, make sure:
  - `cargo build` succeeds.
  - `cargo test` passes.
  - `cargo fmt` (if a formatter is configured) has been applied.
  - New behavior has tests.

### Project layout

```text
src/
  lexer/        tokenizer (hand-written)
  parser/       Pratt expression parser + recursive-descent statements
  check.rs      static checker (all errors in one pass)
  value.rs      the Value type, shared by both engines
  runtime.rs    shared runtime semantics (arithmetic, diagnostics)
  interp/       tree-walking interpreter (reference engine; REPL)
  compiler/     AST → bytecode
  vm/           stack virtual machine (fast engine; nova run)
  lib.rs        shared pipeline: check_source / run_source / eval_in
  repl.rs       interactive REPL
  main.rs       CLI (clap): run / check / repl
examples/       sample .nova programs with .expected output
tests/          integration tests (including the examples)
benches/        criterion benchmarks (lexer)
docs/           specification, plan, decisions, open questions, progress
```

### Running the tests

```sh
cargo test
```

The integration tests in `tests/examples.rs` run every
`examples/*.nova` file and compare its stdout (and, for the failing
example, stderr) against the checked-in `.expected`/`.expected_err` files.

### Adding an example

1. Write `examples/<name>.nova`.
2. Run it: `cargo run -- run examples/<name>.nova`.
3. Save the output to `examples/<name>.expected`.
4. Add a corresponding assertion to `tests/examples.rs`.

---

## License

Nova is **dual-licensed**. You may use, modify, and distribute it under the
terms of **either** the [MIT License](./LICENSE-MIT) **or** the
[Apache License 2.0](./LICENSE-APACHE), at your option. This is the same
arrangement used by the Rust programming language.

- [LICENSE-MIT](./LICENSE-MIT) — the full MIT text.
- [LICENSE-APACHE](./LICENSE-APACHE) — the full Apache-2.0 text.
- [LICENSE](./LICENSE) — a single, readable overview of the dual license,
  with both full texts and a plain-language summary of what you may and may
  not do.

The SPDX identifier for this project is `MIT OR Apache-2.0`.

```text
Copyright (c) 2026 Nova Team

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```
