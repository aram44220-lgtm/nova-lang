# Open questions and out-of-scope items

Everything in the full specification that is **not** part of the MVP,
plus ambiguities that need the spec author's decision.

## Keywords reserved by the spec but not implemented in MVP

Per the task constraints, none of these are implemented yet. They are
listed here so future phases can pick them up:

- Declarations: `forge`, `shape`, `realm`, `link`
- Control flow: `flow`, `quest`
- AI/ML: `mind`, `oracle`, `learn`, `vision`, `dream`, `scan`,
  `recall`, `reason`, `embed`, `predict`, `train`, `infer`, `rank`,
  `cluster`, `evolve`, `tune`, `explain`, `sense`
- Parallelism: `rush`, `pulse`, `sync`, `wait`, `signal`, `barrier`,
  `lock`, `release`, `queue`, `throttle`, `batch`, `pipeline`
- GPU: `gpu`, `compute`, `accelerate`, `shader`, `kernel`, …
- Security: `secure`, `shield`, `vault`, `mask`, `audit`, …
- Data: `find`, `insert`, `update`, `delete`, `query`, `index`, …
- Network/UI/Files/Logging/Testing: `server`, `route`, `fetch`,
  `screen`, `view`, `button`, `file`, `read`, `write`, `log`, `test`, …
- Special: `try`, `catch`, `finally`, `throw`, `defer`, `panic`,
  `recover`, `match`

## Spec ambiguities needing author input

1. **Type annotation syntax.** The spec shows both
   `spark count int = 42` (task MVP form) and
   `spark name string` (no initializer, inside `forge`).
   Should bare declarations without initializer be allowed at
   top level? MVP currently requires `= expr` for `spark`/`core`.
2. **`craft` return type.** Spec examples show `craft add(a, b)`
   without return type and `craft greet(name string)` without
   annotation on the parameter but `craft add(a int, b int) int`.
   MVP grammar: parameters are `name type` pairs; return type is
   optional. Is a parameter without a type annotation allowed?
   (MVP: no — every parameter must have a type annotation.)
3. **String syntax.** Spec uses double quotes only. Are single
   quotes for `char`/strings planned? MVP: only `"..."` strings.
4. **Numbers.** Are hex (`0xFF`), underscores (`1_000`), exponents
   (`1e6`) in scope? MVP: decimal ints and floats only.
5. **Lists/maps/tuples.** Spec heavily uses `[1,2,3]`, `{"a": 1}`,
   `(a, b)`. MVP has no composite literals — they are out of scope.
   When should they be added?
6. **Nested functions / closures.** MVP allows function calls to
   resolve globals only. Does the language intend first-class
   closures?
7. **`echo` semantics.** Does `echo` add a newline (assumed yes),
   and can it take multiple arguments or only one expression?
8. **`range` semantics.** Spec doesn't define `range`; MVP chose
   Python-like `range(stop)` / `range(start, stop[, step])`
   (stop-exclusive). Confirm.
9. **Operator set.** Spec section on operators wasn't found in the
   parts read; MVP supports `+ - * / %`, comparisons, `and or not`,
   unary `-`. Are bitwise/string operators (`//`, `**`, `&`, `|`)
   planned? String `+` concatenation is assumed.
10. **Comments.** MVP supports `//` line comments only. Does the
    spec intend block comments (`/* */`) or doc comments?
11. **Unicode identifiers.** MVP restricts identifiers to ASCII
    `[A-Za-z_][A-Za-z0-9_]*` (see DECISIONS D11); Cyrillic names such
    as `имя` are a lexer error, while Cyrillic inside strings and
    comments is allowed. Should a future phase allow Unicode
    identifiers, and if so with which normalisation (NFC/NFKC/NFD)?
