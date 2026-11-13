//! Criterion benchmark for the Nova lexer.
//!
//! The input is a generated, syntactically valid Nova program of roughly
//! 10 000 lines that exercises identifiers, numbers, strings, comments,
//! operators and nested indentation.

use criterion::{criterion_group, criterion_main, Criterion};
use nova_lang::lexer::tokenize;

/// One self-contained block of Nova code, 18 lines long.
const UNIT: &str = r#"core PI = 3.14
spark counter = 0

craft scale(value int, factor int) int
    yield value * factor

spark total = 0
each i in range(5)
    total = total + i
    when total > 10
        echo "big"
    otherwise
        echo "small"

while counter < 3
    counter = counter + 1
    when counter == 2
        next
"#;

/// Repeats [`UNIT`] until at least `lines` lines of source were produced.
fn sample_source(lines: usize) -> String {
    let unit_lines = UNIT.lines().count();
    let repeats = lines.div_ceil(unit_lines);
    UNIT.repeat(repeats)
}

fn bench_lex(c: &mut Criterion) {
    let src = sample_source(10_000);
    c.bench_function("lexer_10k_lines", |b| {
        b.iter(|| {
            let tokens = tokenize(std::hint::black_box(&src)).expect("sample source must lex");
            std::hint::black_box(tokens.len())
        });
    });
}

criterion_group!(benches, bench_lex);
criterion_main!(benches);
