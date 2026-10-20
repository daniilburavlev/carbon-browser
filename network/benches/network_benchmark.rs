use criterion::{Criterion, criterion_group, criterion_main};
use network::url::Url;

fn bench_url_parse(c: &mut Criterion) {
    c.bench_function("URL schema", |b| {
        b.iter(|| {
            Url::parse("http").unwrap();
            Url::parse("https").unwrap();
            Url::parse("file").unwrap();
        })
    });
}

criterion_group!(benches, bench_url_parse);
criterion_main!(benches);
