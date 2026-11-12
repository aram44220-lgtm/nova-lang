use criterion::{criterion_group, criterion_main, Criterion};

fn bench_lex(c: &mut Criterion) {
    // Placeholder benchmark — wired to the real lexer in milestone M1.
    let src = "spark x = 42\n";
    c.bench_function("lex_placeholder", |b| {
        b.iter(|| std::hint::black_box(src.len()));
    });
}

criterion_group!(benches, bench_lex);
criterion_main!(benches);
