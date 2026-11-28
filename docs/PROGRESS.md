# Progress journal

Dated log of what was built, what was verified and — just as important —
what was **not** verified. When a step could not be verified, the reason
is recorded instead of an unverified claim.

Format per entry: **date — stage**: done / not done / verified (how) /
not verified (why).

---

## 2026-11-14 — M0–M2 (lexer, parser, AST)

Carried over from the previous phase; recorded here for completeness.

- **Done:** hand-written lexer with `INDENT`/`DEDENT`/`NEWLINE` and
  positions; Pratt parser + recursive descent producing the AST;
  `NovaError { pos, msg }` with `Display = "{msg} at {line}:{col}"`.
- **Verified:** `cargo test --lib` (lexer and parser unit tests) — green.
- **Not verified:** nothing outstanding from this phase.

## 2026-11-14 — M3: values and interpreter core

- **Done:** `src/interp/{value,env,builtins,mod}.rs`. Values
  `Int/Float/Bool/Str/None`; arithmetic and comparison per D25; integer
  overflow is a runtime error (D31); `and`/`or` short-circuit on `bool`;
  `Flow { Normal, Stop, Next, Yield }` signals instead of panics (D21);
  scopes for `when`/`each`/`while`/`craft` bodies; `spark` shadowing;
  `craft` sees parameters + globals; arity/type checks at call time with
  the call's position; recursion; builtins `range` (three forms) and
  `echo`; `each` over `range(...)` and over string scalar values (D22);
  `runtime error: <msg> at <line>:<col>` (D24).
- **Verified:** 176 library unit tests pass (`cargo test --lib`), which
  cover every value type, every operator, division/modulo by zero,
  integer overflow, mixed arithmetic, scopes/`core`, `craft`/`yield`,
  recursion, `range` in all three forms, `each` over a string,
  `stop`/`next` and runtime-error positions.
- **Not verified:** running the compiled `nova` binary and the
  `tests/examples.rs` integration test binary from this environment (see
  the environment note at the bottom).

## 2026-11-14 — M3: static checks

- **Done:** `src/check.rs`. In one pass it reports **all** provable
  problems (D23): `stop`/`next` outside a loop; `yield` outside a
  `craft`; assignment to a visible `core` binding (D26, runtime fallback
  when it cannot be proved); a call to a same-file `craft` with the
  wrong argument count; an initializer whose statically known type does
  not match its annotation.
- **Verified:** checker unit tests pass under `cargo test --lib`,
  including the exact `line:col` of each diagnostic.
- **Not verified:** the end-to-end `nova check <file>` CLI path (binary
  execution blocked; see environment note).

## 2026-11-14 — M4: CLI and REPL

- **Done:** `src/main.rs` with `clap` (`run`, `check`, `repl`; exit code
  `0`/`1`; stdout for output, stderr for diagnostics); `src/lib.rs`
  entry points `check_source` / `run_source` / `eval_in` shared by CLI
  and tests (D28); `src/repl.rs` with `rustyline` 14 — persistent
  globals, multi-line input when a line ends in `:` (submitted on an
  empty line), non-fatal errors, `exit`/Ctrl-D to quit, Ctrl-C clears
  the buffer (D29).
- **Verified:** compiles (`cargo check --all-targets`), clippy clean
  (`cargo clippy --all-targets -- -D warnings`), formatted
  (`cargo fmt --check`).
- **Not verified:** actually driving the REPL or `nova run`/`nova check`
  in a terminal — the environment refuses to execute freshly built
  binaries (see environment note).

## 2026-11-14 — M4: examples and integration tests

- **Done:** `examples/{hello,arith,fib,loops,scope,strings}.nova` each
  with a `.expected` stdout file, and `examples/core_error.nova` with a
  `.expected_err`; `tests/examples.rs` runs every example through the
  compiled binary (`env!("CARGO_BIN_EXE_nova")`) **and** through
  `run_source`, comparing bytes; `core_error` is checked for stderr and
  exit code 1. Examples double as tests (D30).
- **Verified:** the expected outputs were derived from the interpreter
  semantics and cross-checked by hand against the behaviour pinned by
  the 176 unit tests (each example only uses constructs those tests
  cover).
- **Not verified:** `tests/examples.rs` could not be executed here — the
  integration-test binary is refused by the environment. See below.

## 2026-11-14 — Documentation and CI

- **Done:** README updated (status M0–M4, usage, examples table,
  layout); `docs/DECISIONS.md` D21–D32 added; `docs/OPEN_QUESTIONS.md`
  items 7 and 8 marked Resolved (D15, D22) and new items 13–15 added;
  `master` added to the CI push branches in
  `.github/workflows/ci.yml`.
- **Verified:** `cargo fmt --check` clean; `cargo check --all-targets`
  and `cargo clippy --all-targets -- -D warnings` clean.
- **Not verified:** GitHub Actions run (needs a push; not done here).

---

## Environment note (why some checks are marked "not verified")

On this Windows/OneDrive machine an external process (antivirus /
OneDrive) interferes with the build and refuses to execute freshly built
binaries:

- Building with the default `target/` inside the OneDrive path fails at
  the link step with `cannot find ... .rcgu.o` — the intermediate object
  files are moved to the Recycle Bin mid-build. Building with
  `CARGO_TARGET_DIR` pointing at an **ASCII** path without the Cyrillic
  `Документы` segment fixes compilation.

## 2026-11-29 — v1 end-to-end verification (resolves the note above)

The interference described above was worked around by pointing
`CARGO_TARGET_DIR` at an ASCII path:

```powershell
$env:CARGO_TARGET_DIR="$env:TEMP\nova-target"   # %TEMP% is ASCII here
cargo test
cargo build --release
```

With that target directory everything the previous note listed as "not
verified" now runs on this machine:

- **`cargo test`** — 176 library unit tests and 4 integration tests
  (`tests/examples.rs`) all pass, 0 failures.
- **`cargo build --release`** — succeeds; the produced
  `nova.exe run <example>` reproduces every `examples/*.expected`
  byte-for-byte, and `core_error` prints
  `cannot assign to core variable 'answer' at 3:1` on stderr with exit
  code 1.
- **Fixed blocker:** `examples/core_error.expected_err` said the error
  was at `2:1`, but the assignment (`answer = 43`) is on line 3 of
  `examples/core_error.nova`; the fixture was corrected to `3:1`.

Only the interactive REPL is still exercised by hand rather than by an
automated test.
