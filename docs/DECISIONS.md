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
