# Architecture and design decisions

Decisions taken during the MVP implementation. Each entry records what
was decided and why.

## D0 — Implementation language and toolchain

- **Rust, edition 2021, stable toolchain.** Chosen by the project owner.

## D1 — No LLVM in MVP

- The MVP is a **tree-walking interpreter**. LLVM codegen will be added
  later behind a cargo feature flag `llvm` (the flag is declared but
  does nothing yet). Rationale: get a working language core fast, then
  swap the backend.

## D2 — Hand-written lexer and parser

- No parser generators (`pest`, `lalrpop`, …). The lexer is a hand
  written scanner; expressions are parsed with a **Pratt parser**
  (precedence climbing), statements with **recursive descent**.
  Rationale: full control over error positions and over the
  indentation-sensitive grammar, which generator-based approaches
  handle poorly.

## D3 — Indentation rules

- Blocks are delimited by **4-space indents**. Tabs are a lexer error.
- The lexer emits `INDENT` / `DEDENT` / `NEWLINE` tokens.
- Empty lines and comment-only lines do not affect the indent stack.
- A statement that requires a block (`when`, `each`, `while`, `craft`)
  must be followed by an indented block.

## D4 — MVP keyword set

- Only these keywords are implemented: `spark core craft yield when
  otherwise each in while stop next echo true false and or not`
  plus the primitive type names `int float bool string` where types
  are expected.
- All other words from the specification (140+ keywords: `forge`,
  `quest`, `mind`, `rush`, …) are **not implemented** in MVP. See
  `docs/OPEN_QUESTIONS.md`.

## D5 — Diagnostics language

- Compiler/interpreter diagnostics (errors, warnings) are written in
  **English**, because identifiers and most of the spec are English.
  Chosen to keep messages greppable and consistent with tool output.

## D6 — `core` immutability

- `core name = value` declares an immutable binding. Assignment to a
  `core` variable is a **runtime error** (the interpreter checks the
  binding kind at assignment time).

## D7 — Functions and closures

- `craft name(params) rettype` defines a function. `yield expr`
  returns a value; reaching the end of the body without `yield`
  returns `none` (represented internally as unit/void).
- Closures capture **global names only** for MVP; nested function
  definitions are not supported yet (recorded in OPEN_QUESTIONS).

## D8 — Type checking level

- Type annotations are parsed and stored in the AST but checking is
  minimal: initializer/assignment type mismatch, argument count
  mismatch, and `core` reassignment are errors. Full semantic
  analysis is a later phase.

## D9 — Dependencies

- Allowed deps only: `clap` (derive), `colored`, `rustyline 14`,
  `thiserror`, `anyhow`; `criterion` as dev-dependency.
- No `tokio`, `reqwest`, `serde`, `anthropic`, `inkwell`, `pest`.

## D10 — Built-in functions

- `range(n)` → list-like iterable of ints `0..n`; `range(a, b)` →
  `a..b` (exclusive of `b`); optional step `range(a, b, step)`.
  Implemented as a builtin to support `each i in range(n)`.

## D11 — Identifiers are ASCII only

- An identifier is `[A-Za-z_][A-Za-z0-9_]*`; **Cyrillic and any other
  non-ASCII letters are not valid inside identifiers** in the MVP.
  `spark имя = 1` is a lexer error.
- Cyrillic is still allowed inside string literals and comments.
- Rationale: keeps the identifier alphabet trivial and unambiguous for
  the MVP; Unicode identifiers require normalisation rules (NFC/NFKC)
  that are out of scope for now and are recorded in
  `docs/OPEN_QUESTIONS.md`.

## D12 — Spec words outside the MVP keyword set are identifiers

- Only the keywords listed in D4 are reserved. Every other word from
  the full specification (`text`, `image`, `model`, `forge`, `mind`,
  …) is lexed as a plain **identifier** and is therefore a legal
  variable/function name.
- Rationale: the MVP implements a small core; reserving 140+ words
  would reject perfectly good names for features that do not exist
  yet. When a feature is implemented its keyword is added to the
  reserved set, which is a (deliberate) breaking change tracked in
  `docs/OPEN_QUESTIONS.md`.

## D13 — `spark`/`core`: optional type, mandatory initializer

- `spark x = 42` and `spark x int = 42` are both accepted; the type
  annotation is optional. The initializer (`= expression`) is
  **mandatory** — `spark x` is a parse error.
- Rationale: matches the task's MVP form and keeps declarations always
  bound to a value, so M3 never has to reason about "declared but
  uninitialised" state. The specification also shows bare declarations
  (`spark name string`) inside `forge`; that form is out of MVP scope
  and its discrepancy is recorded in `docs/OPEN_QUESTIONS.md`.

## D14 — `craft` parameters need a type, the return type is optional

- Every parameter is written `name type`; a missing type is a parse
  error (`craft f(a)` is rejected). The return type annotation is
  optional: `craft f() int` and `craft f()` are both valid.
- Rationale: parameter types are what let M3 type-check calls; the
  return type can be inferred by the MVP and is therefore optional.

## D15 — `echo` takes exactly one expression and prints it with a newline

- `echo expression` prints the value followed by a **newline**. Multiple
  arguments (`echo a, b`) are not part of the MVP grammar.
- Rationale: keeps the statement unambiguous; the trailing newline is
  the behaviour fixed for M3–M4. Separators and a possible separate
  `print` are deferred to a later phase; recorded in
  `docs/OPEN_QUESTIONS.md`.

## D16 — Logical operators: precedence and fixity

- `and`/`or` are left-associative infix operators that bind **looser
  than comparisons**; `not` is a prefix operator that binds looser than
  comparisons but tighter than `and`. So `a == b and c < d` is
  `(a == b) and (c < d)` and `not a == b` is `not (a == b)`.
- Rationale: this is the Python-like ordering users expect from a
  Python-like language; it makes `not x == y` mean the natural
  `not (x == y)`.

## D17 — Full expression precedence

- Loosest to tightest: `or` < `and` < `not` < comparisons < `+ -` <
  `* / %` < unary `-` < call/parentheses.
- `not` may only appear where a `not_expr` is grammatically allowed
  (top level, or as an operand of `and`/`or`/`not`). It is **not** a
  valid arithmetic operand, so `1 + not a` is a parse error.
- Rationale: one table, documented once in `docs/MVP_GRAMMAR.md`, makes
  the Pratt binding powers (D2) self-evident and keeps the EBNF and the
  implementation in one-to-one correspondence.

## D18 — Comparisons are non-associative

- `a < b < c` (and any other chain of `== != < > <= >=`) is a parse
  error: `comparison operators cannot be chained; add parentheses`.
  Parenthesising one link (`(a < b) == c`) is allowed.
- Rationale: Python's chained comparison has "and"-like semantics that
  the MVP does not implement; silently producing `(a < b) < c` would be
  a booleans-vs-numbers mistake, so it is rejected.

## D19 — Assignment is a statement, not an expression

- The target is a bare name: `name = expression`. Assignment is a
  statement and has no value; it cannot appear inside an expression
  (`spark x = (y = 1)` is a parse error). No `+=`, no chained `a = b = 1`
  and no destructuring in the MVP.
- Rationale: keeps the expression grammar free of side effects and
  keeps M3's evaluation order simple, matching the specification's
  statement-oriented style.

## D20 — `core` reassignment is not a parse error

- The parser accepts `core_name = value` like any other assignment;
  whether the target is immutable (`core`) or undeclared is a semantic
  question handled in M3, not by the parser.
- Rationale: the binding kind is symbol-table information, not syntax;
  the parser cannot decide it locally (a `core` declared elsewhere may
  be assigned in another block).

## D21 — Control flow uses signals, not panics

- `stop`, `next` and `yield` are represented as a `Flow` value
  (`Normal | Stop | Next | Yield(Value)`) that propagates up the
  statement tree. No panic (`panic!`, `unreachable!`) is used for
  control flow or for user errors.
- Rationale: a panic cannot be caught cleanly per statement, would
  abort the REPL and would make error positions harder to attach.
  Signals keep `stop`/`next`/`yield` ordinary return values.

## D22 — `range` is an iterable builtin; strings iterate by Unicode scalar value

- `range(...)` is **not** a first-class value: it is only recognised as
  the iterable of an `each` statement. Using it anywhere else
  (`echo range(3)`, `spark r = range(3)`) is a runtime error.
- `each` also accepts a string and walks its **Unicode scalar values**
  (Rust `char`s), one per iteration — `each c in "но"` runs twice and
  binds `"н"` then `"о"`.
- Rationale: the MVP value set is fixed (`int/float/bool/string/none`),
  so a range cannot be stored without inventing list types. Iterating
  by scalar value is the only encoding that does not split multi-byte
  characters.

## D23 — The static checker reports every error it can prove

- `src/check.rs` collects **all** statically provable problems in one
  pass instead of stopping at the first, so a single `nova check` shows
  the complete list. The lexer and parser still stop at their first
  error (recovering from a syntax error is a separate problem).
- Rationale: the checks are simple, independent tree walks, so
  accumulating errors is barely more code than bailing out, and it is
  far more useful to the user.

## D24 — Runtime error format

- A runtime error is rendered as `runtime error: <message> at
  <line>:<col>`, with the position taken from the AST node that caused
  it. The `runtime error: ` prefix is added by a single helper in the
  interpreter, so every message carries it exactly once.
- Rationale: one uniform prefix makes runtime failures greppable and
  distinguishable from static (`check`) diagnostics, which have no
  prefix.

## D25 — Arithmetic and comparison semantics

- `+` on two ints, floats or strings; `+` on a string and a non-string
  is a runtime error (no implicit conversion).
- `int / int` is **integer division truncated toward zero**
  (`-7 / 2 == -3`). Division or modulo **by zero** is a runtime error.
- `%` is defined for `int` only; `%` on a float is a runtime error.
- Mixing `int` and `float` in `- * / %`-free arithmetic (`+`, `-`, `*`,
  `/`) promotes the result to `float`. `%` does **not** mix.
- Comparisons (`== != < > <= >=`) are allowed between two numbers
  (`int`/`float` in any combination); comparing unrelated types is a
  runtime error. There is no `==`/`!=` restriction beyond "same kind or
  two numbers": string/string and bool/bool compare.
- `and`/`or` short-circuit and require `bool` operands; `not` requires a
  `bool`.
- Rationale: Python-like behaviour (truncating integer division,
  promotion) without Python's implicit string/int coercion, which
  hides bugs. The float/int promotion rule is written down here because
  the task left it open.

## D26 — `core` reassignment: static when provable, runtime otherwise

- Extends D6. During the static check, an assignment to a `core`
  binding that is **visible in the same scope or an enclosing one** is
  reported as `cannot assign to core variable '<name>'`. When the
  checker cannot see the declaration (for example a `core` first bound
  on a previous REPL line, or through an alias the checker does not
  track), the interpreter still rejects the assignment at runtime with
  `runtime error: cannot assign to core variable '<name>'`.
- Rationale: catching the common case before execution gives a better
  message and avoids running a broken program; keeping the runtime
  check guarantees safety when static proof is impossible.

## D27 — Binary diagnostics point at the left operand

- The position of a binary expression is the position of its **left
  operand**, as produced by the parser. Consequently a runtime error
  for `1 / 0` is reported at the column of `1`, not of `/`.
- Rationale: the parser records one position per expression node and
  the left operand's token is where the sub-expression begins; this is
  consistent with how the checker reports initializer mismatches.

## D28 — Library entry points shared by CLI and tests

- `src/lib.rs` exposes `check_source(source)` and `run_source(source,
  out)` (plus `eval_in(interpreter, source, out)` for the REPL). Each
  runs the same pipeline: lex → parse → static check → execute. The
  CLI (`src/main.rs`) and the integration tests call these functions,
  so they cannot drift apart.
- Rationale: one code path means the tests exercise exactly what the
  binary runs.

## D29 — REPL behaviour

- `nova repl` reads line by line with `rustyline`. The interpreter is
  created once and reused, so global variables and functions persist
  between inputs. A line ending in `:` opens a multi-line block that is
  submitted on the first empty line. Errors are printed to stderr and
  never end the session; `exit`, Ctrl-D or an unrecoverable read error
  ends it. Ctrl-C clears the pending input.
- Rationale: this is the behaviour the task specified; a persistent
  interpreter is what makes a REPL useful, and non-fatal errors keep
  the loop usable.

## D30 — Example programs are executable tests

- `examples/*.nova` are runnable programs; each has a checked-in
  `.expected` file with its exact stdout (`core_error` has
  `.expected_err` for stderr). `tests/examples.rs` runs each example
  through the compiled binary **and** through `run_source`, comparing
  the bytes exactly.
- Rationale: examples double as documentation and as a smoke test of
  the whole pipeline, and pinning the exact bytes catches accidental
  formatting changes.

## D31 — Integer overflow is a runtime error

- All `int` arithmetic (`+ - * / %`, unary `-`) uses checked operations
  (`checked_add`, `checked_neg`, …). A result that does not fit in `i64`
  raises `runtime error: integer overflow` at the operand's position
  instead of wrapping or saturating.
- Rationale: silent wrapping is a classic source of wrong results; the
  MVP has no wrapping operator, so failing loudly is the safer default.
  (Saturation and explicit wrapping operators are left to a later phase.)

## D32 — Float formatting in `echo`

- A `float` is printed by Rust's shortest round-trip formatting
  (`f64::to_string`). A finite value whose text has no `.` and no
  exponent gets a trailing `.0`, so `6.0 / 2.0` prints `3.0` and not
  `3` (which would be indistinguishable from an `int`). Non-finite
  values (`inf`, `-inf`, `NaN`) print as Rust spells them.
- Rationale: round-trip formatting never invents digits; the `.0` suffix
  keeps `int` and `float` visibly distinct, which matters for a
  language with static numeric annotations.


