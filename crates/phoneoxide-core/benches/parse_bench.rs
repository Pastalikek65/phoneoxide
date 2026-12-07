use criterion::{black_box, criterion_group, criterion_main, Criterion};
use phoneoxide_core::{
    format_number, is_valid_number, parse, parse_batch_lenient, validate_strings_batch,
    AsYouTypeFormatter, Leniency, PhoneNumberFormat, PhoneNumberMatcher,
};

fn bench_phoneoxide_core(c: &mut Criterion) {
    let parsed_us = parse("+1 650 253 0000", None).expect("valid US number");
    let parsed_ar = parse("+54 9 11 2345 6789", None).expect("valid AR mobile");
    let redos_payload = format!("{} +1 650 253 0000", "(1-".repeat(2_000));
    let matcher_text = "Contact US HQ at +1 650-253-0000, Istanbul office +90 212 555 12 34, \
                        or London +44 20 7946 0000 (not 2026-12-07 14:30).";

    let batch_inputs: Vec<Option<&str>> = [
        Some("+1 650 253 0000"),
        Some("+44 20 7946 0000"),
        Some("+90 532 123 45 67"),
        Some("+49 30 12345678"),
        Some("+54 9 11 2345 6789"),
        Some("+81 3-3580-3311"),
        Some("not-a-phone-number"),
        None,
    ]
    .into_iter()
    .cycle()
    .take(1_000)
    .collect();

    c.bench_function("parse_international_us", |b| {
        b.iter(|| parse(black_box("+1 650 253 0000"), None));
    });

    c.bench_function("parse_national_tr", |b| {
        b.iter(|| parse(black_box("0532 123 45 67"), Some("TR")));
    });

    c.bench_function("is_valid_number_us", |b| {
        b.iter(|| is_valid_number(black_box(&parsed_us)));
    });

    c.bench_function("format_number_e164_us", |b| {
        b.iter(|| format_number(black_box(&parsed_us), PhoneNumberFormat::E164));
    });

    c.bench_function("format_number_national_ar_mobile", |b| {
        b.iter(|| format_number(black_box(&parsed_ar), PhoneNumberFormat::National));
    });

    c.bench_function("matcher_multilingual_valid", |b| {
        b.iter(|| {
            PhoneNumberMatcher::new(
                black_box(matcher_text),
                Some("US"),
                Leniency::Valid,
                65_535,
                1,
            )
            .count()
        });
    });

    c.bench_function("as_you_type_us_10_digits", |b| {
        b.iter(|| {
            let mut aytf = AsYouTypeFormatter::new("US");
            let mut out = String::new();
            for ch in black_box("6502530000").chars() {
                out = aytf.input_digit(ch);
            }
            out
        });
    });

    c.bench_function("redos_6kb_prefix_bomb", |b| {
        b.iter(|| parse(black_box(&redos_payload), Some("US")));
    });

    c.bench_function("parse_batch_lenient_1000", |b| {
        b.iter(|| parse_batch_lenient(black_box(&batch_inputs), Some("US"), false));
    });

    c.bench_function("validate_strings_batch_1000", |b| {
        b.iter(|| validate_strings_batch(black_box(&batch_inputs), Some("US")));
    });
}

criterion_group!(benches, bench_phoneoxide_core);
criterion_main!(benches);
