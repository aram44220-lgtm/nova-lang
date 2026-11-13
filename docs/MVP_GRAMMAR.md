# Nova MVP grammar (draft)

**Status: DRAFT.** Written in M0, finalized in M2 together with
`src/lexer/` and `src/parser/`. The EBNF below covers only the MVP
core (see `docs/DECISIONS.md` D4 for the keyword set and
`docs/OPEN_QUESTIONS.md` for everything that is out of scope).

Terminals in `SCREAMING_CASE` are lexer tokens; `'...'` are literal
tokens/characters. `NEWLINE`, `INDENT` and `DEDENT` are emitted by the
lexer (see D3).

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

var_decl        = ( 'spark' | 'core' ) IDENT [ type ] '=' expression ;
type            = 'int' | 'float' | 'bool' | 'string' ;

craft_decl      = 'craft' IDENT '(' [ param { ',' param } ] ')' [ type ] block ;
param           = IDENT type ;

(* --- statements --------------------------------------------------- *)

assignment      = IDENT '=' expression ;

call_stmt       = IDENT '(' [ expression { ',' expression } ] ')' ;

yield_stmt      = 'yield' expression ;
echo_stmt       = 'echo' expression ;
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
   Comparisons are non-associative: `a < b < c` is a parse error.
   Assignment is a statement, not an expression.                        *)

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
