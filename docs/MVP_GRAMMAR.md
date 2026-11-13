# Nova MVP grammar

**Status: FINAL for MVP.** The EBNF below describes exactly what
`src/lexer/` and `src/parser/` accept. It covers only the MVP core (see
`docs/DECISIONS.md` D4 for the keyword set); everything else is listed
under "Out of MVP scope" at the end and in `docs/OPEN_QUESTIONS.md`.

Terminals in `SCREAMING_CASE` are lexer tokens; `'...'` are literal
tokens/characters. `NEWLINE`, `INDENT` and `DEDENT` are emitted by the
lexer (see `docs/DECISIONS.md` D3); a block is *always* an `INDENT`
… `DEDENT` pair, so no statement may be followed by an unindented
block.

The sections below also name the decisions from `docs/DECISIONS.md`
that fix each disputed point.

```ebnf
program         = { statement } EOF ;

(* A block is always delimited by INDENT/DEDENT. *)
block           = INDENT { statement } DEDENT ;

statement       = simple_statement NEWLINE
                | craft_decl
                | when_stmt
                | while_stmt
                | each_stmt ;

simple_statement = var_decl
                 | assignment
                 | call_stmt
                 | yield_stmt
                 | echo_stmt
                 | stop_stmt
                 | next_stmt ;

(* --- declarations ------------------------------------------------- *)

(* Type annotation optional, initializer mandatory (D13). *)
var_decl        = ( 'spark' | 'core' ) IDENT [ type ] '=' expression ;
type            = 'int' | 'float' | 'bool' | 'string' ;

(* Parameter types are mandatory, return type optional (D14). *)
craft_decl      = 'craft' IDENT '(' [ param { ',' param } ] ')' [ type ] block ;
param           = IDENT type ;

(* --- statements --------------------------------------------------- *)

(* Assignment is a statement, not an expression; the target is a bare
   name (D19). Whether the target is mutable (`spark`) or not (`core`)
   is checked in M3, not here. *)
assignment      = IDENT '=' expression ;

call_stmt       = IDENT '(' [ expression { ',' expression } ] ')' ;

yield_stmt      = 'yield' expression ;
echo_stmt       = 'echo' expression ;   (* exactly one expression, D15 *)
stop_stmt       = 'stop' ;
next_stmt       = 'next' ;

when_stmt       = 'when' expression block
                  { 'otherwise' 'when' expression block }
                  [ 'otherwise' block ] ;

while_stmt      = 'while' expression block ;
each_stmt       = 'each' IDENT 'in' expression block ;

(* --- expressions (Pratt parser, see D2) ---------------------------- *)
(* Precedence, loosest first:
      or  <  and  <  not  <  comparisons  <  + -  <  * / %  <  unary -  <  call/()
   `or`/`and` are left associative; comparisons are non-associative:
   `a < b < c` is a parse error (D18); assignment is a statement, not
   an expression (D19). `not` binds looser than comparisons and tighter
   than `and` (D16). `not` is only valid where a `not_expr` may appear,
   so e.g. `1 + not a` is a parse error (D17).                         *)

expression      = or_expr ;
or_expr         = and_expr { 'or' and_expr } ;
and_expr        = not_expr { 'and' not_expr } ;
not_expr        = { 'not' } comparison ;
comparison      = additive [ ( '==' | '!=' | '<' | '>' | '<=' | '>=' ) additive ] ;
additive        = multiplicative { ( '+' | '-' ) multiplicative } ;
multiplicative  = unary { ( '*' | '/' | '%' ) unary } ;
unary           = [ '-' ] postfix ;
postfix         = primary [ '(' [ expression { ',' expression } ] ')' ] ;

primary         = IDENT
                | INT
                | FLOAT
                | STRING
                | 'true'
                | 'false'
                | '(' expression ')' ;
```

## Lexical rules (MVP)

- Identifiers: `[A-Za-z_][A-Za-z0-9_]*`. ASCII only — Cyrillic
  identifiers are not supported (see `docs/DECISIONS.md`).
- Numbers: decimal `42`, `3.14`, `0.5`. No hex, `_` separators or
  exponents (see OPEN_QUESTIONS 4). `1.` and `.5` are errors.
- Strings: double quotes only, escapes `\n` `\t` `\"` `\\`. An
  unterminated string or a raw newline inside a string is an error.
- Comments: `//` to end of line only.
- Indentation: 4 spaces per level; tabs are an error; a non-multiple
  of 4 indent is an error; a jump of more than one level is an error;
  dedenting to a level that is not on the stack is an error
  (`inconsistent dedent`).

## Out of MVP scope

Not parsed, not checked, not executed in this phase:

- classes/objects (`forge`), interfaces (`shape`), modules
  (`realm`/`link`);
- `flow` (infinite loop), `try`/`catch`/`finally`, `match`/`case`;
- the AI/ML, GPU, network, UI, database, security and testing
  vocabulary listed in `docs/OPEN_QUESTIONS.md`;
- composite literals: lists `[1, 2]`, maps `{ "a": 1 }`, tuples
  `(a, b)`; `range(n)` stays a built-in *call*, not syntax;
- member access (`.`) on values (`this.name`, `err.message`);
- indexing (`a[i]`), bitwise/identity operators (`&`, `|`, `!`, `=>`,
  `->`), string interpolation, block comments;
- multiple return values, default arguments, variadics;
- nested `craft` definitions inside a block.
