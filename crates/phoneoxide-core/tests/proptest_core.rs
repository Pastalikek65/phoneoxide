//! Property-based, exhaustive round-trip, and linear-time `ReDoS` tests for `phoneoxide-core`.

use std::time::Instant;

use proptest::prelude::*;

use phoneoxide_core::as_you_type::AsYouTypeFormatter;
use phoneoxide_core::batch::{
    format_strings_batch, parse_batch_lenient, validate_strings_batch, FormatErrorMode,
};
use phoneoxide_core::consts::{
    extract_possible_number, is_viable_phone_number, maybe_strip_extension, normalize_digits_only,
};
use phoneoxide_core::formatter::format_number;
use phoneoxide_core::matcher::{
    PhoneNumberMatcher, DEFAULT_MAX_TRIES, DEFAULT_MIN_CANDIDATE_LENGTH,
};
use phoneoxide_core::metadata::{all_territories, NON_GEO_INDEX, REGION_INDEX};
use phoneoxide_core::parser::parse;
use phoneoxide_core::types::{Leniency, MatchType, PhoneNumberFormat};
use phoneoxide_core::validator::{
    example_number, example_number_for_non_geo_entity, is_number_match, is_valid_number,
};

#[test]
fn all_geo_and_non_geo_examples_round_trip_all_formats() {
    let mut geo_checked = 0usize;
    for &(_, idx) in REGION_INDEX {
        let terr = &all_territories()[usize::from(idx)];
        let Some(ex) = example_number(terr.id) else {
            continue;
        };
        geo_checked += 1;
        assert!(is_valid_number(&ex), "geo example invalid for {}", terr.id);

        for fmt in [
            PhoneNumberFormat::E164,
            PhoneNumberFormat::International,
            PhoneNumberFormat::National,
            PhoneNumberFormat::Rfc3966,
        ] {
            let formatted = format_number(&ex, fmt);
            let default_region = if fmt == PhoneNumberFormat::National {
                Some(terr.id)
            } else {
                None
            };
            let reparsed = parse(&formatted, default_region).unwrap_or_else(|err| {
                panic!(
                    "failed round-trip for {} ({fmt:?}): `{formatted}` -> {err}",
                    terr.id
                )
            });
            assert!(
                is_valid_number(&reparsed),
                "reparsed invalid for {} ({fmt:?}): `{formatted}`",
                terr.id
            );
            assert_eq!(
                is_number_match(&ex, &reparsed),
                MatchType::ExactMatch,
                "mismatch for {} ({fmt:?}): `{formatted}`",
                terr.id
            );
        }
    }
    assert!(
        geo_checked >= 240,
        "expected >=240 geo examples, got {geo_checked}"
    );

    let mut non_geo_checked = 0usize;
    for &(cc, _) in NON_GEO_INDEX {
        if let Some(ex) = example_number_for_non_geo_entity(i32::from(cc)) {
            non_geo_checked += 1;
            assert!(is_valid_number(&ex), "non-geo +{cc} example invalid");
            for fmt in [
                PhoneNumberFormat::E164,
                PhoneNumberFormat::International,
                PhoneNumberFormat::Rfc3966,
            ] {
                let formatted = format_number(&ex, fmt);
                let reparsed = parse(&formatted, None).unwrap_or_else(|err| {
                    panic!("failed non-geo round-trip +{cc} ({fmt:?}): `{formatted}` -> {err}")
                });
                assert!(is_valid_number(&reparsed));
                assert_eq!(is_number_match(&ex, &reparsed), MatchType::ExactMatch);
            }
        }
    }
    assert_eq!(non_geo_checked, NON_GEO_INDEX.len());
}

#[test]
fn linear_time_redos_adversarial_100kb_inputs() {
    // Pathological inputs designed to trigger exponential catastrophic backtracking in Python `re`:
    let payloads = [
        format!("+1 {}", "(1-".repeat(34_000)),
        format!("+1{}", "-1".repeat(50_000)),
        format!("{}{}", "(".repeat(50_000), ")".repeat(50_000)),
        format!("+44 20 8366 1177 ext. {}!", " ".repeat(100_000)),
        format!(
            "{}1234567890{}",
            " -./()~".repeat(15_000),
            " ext. ".repeat(1_000)
        ),
        "1234567890,".repeat(10_000),
    ];

    // Unoptimized debug builds run PikeVM ~10x slower than release; enforce tight bounds in both.
    let budget_ms: u128 = if cfg!(debug_assertions) { 2_000 } else { 200 };

    for (idx, payload) in payloads.iter().enumerate() {
        assert!(payload.len() >= 100_000, "payload {idx} shorter than 100KB");
        let start = Instant::now();

        let _ = extract_possible_number(payload);
        let _ = is_viable_phone_number(payload);
        let _ = normalize_digits_only(payload);
        let mut ext_copy = payload.clone();
        let _ = maybe_strip_extension(&mut ext_copy);
        let _ = parse(payload, Some("US"));

        let elapsed = start.elapsed();
        assert!(
            elapsed.as_millis() < budget_ms,
            "adversarial payload {idx} took {elapsed:?} (expected strictly linear-time < {budget_ms}ms)",
        );
    }

    // Also feed a 10KB pathological digit/punctuation stream into AsYouTypeFormatter.
    let start = Instant::now();
    let mut ayt = AsYouTypeFormatter::new("US");
    for ch in "+1 (650)-253-0000".chars().cycle().take(10_000) {
        let _ = ayt.input_digit(ch);
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_millis() < 500,
        "AsYouTypeFormatter 10KB stream took {elapsed:?}",
    );

    // And scan a 100KB adversarial bracket/punctuation/digit payload with PhoneNumberMatcher.
    let matcher_bomb = format!("{} call +1 650-253-0000", "(1-".repeat(34_000));
    let start = Instant::now();
    let matches: Vec<_> = PhoneNumberMatcher::new(
        &matcher_bomb,
        Some("US"),
        Leniency::Valid,
        DEFAULT_MAX_TRIES,
        DEFAULT_MIN_CANDIDATE_LENGTH,
    )
    .collect();
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_millis() < 500,
        "PhoneNumberMatcher 100KB bomb took {elapsed:?}",
    );
    assert_eq!(matches.len(), 1);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn arbitrary_unicode_and_control_chars_never_panic_core_pipeline(
        input in "[\\x00-\\x1F0-9a-zA-Z+\\-(). /;,ext#*\u{FF0B}\u{FF10}-\u{FF19}\u{0660}-\u{0669}\u{200B}\u{0434}\u{043E}\u{0431}\u{1F4DE}]{0,320}",
        region in prop::option::of("[A-Za-z0-9]{0,4}")
    ) {
        let reg = region.as_deref();
        if let Ok(num) = parse(&input, reg) {
            let _ = is_valid_number(&num);
            let _ = format_number(&num, PhoneNumberFormat::E164);
            let _ = format_number(&num, PhoneNumberFormat::International);
            let _ = format_number(&num, PhoneNumberFormat::National);
            let _ = format_number(&num, PhoneNumberFormat::Rfc3966);
        }

        let mut ayt = AsYouTypeFormatter::new(reg.unwrap_or("US"));
        for (idx, ch) in input.chars().take(64).enumerate() {
            if idx % 7 == 0 {
                let _ = ayt.input_digit_and_remember_position(ch);
                let _ = ayt.get_remembered_position();
            } else {
                let _ = ayt.input_digit(ch);
            }
        }

        let char_len = input.chars().count();
        for m in PhoneNumberMatcher::new(&input, reg, Leniency::Valid, 32, 1) {
            prop_assert!(m.start <= m.end);
            prop_assert!(m.end <= char_len);
            let extracted: String = input.chars().skip(m.start).take(m.end - m.start).collect();
            prop_assert_eq!(extracted, m.raw_string);
        }
    }

    #[test]
    fn batch_pipeline_never_panics_and_preserves_length(
        inputs in prop::collection::vec(prop::option::of("\\PC{0,80}"), 0..40),
        region in prop::option::of("[A-Z]{2}")
    ) {
        let refs: Vec<Option<&str>> = inputs.iter().map(Option::as_deref).collect();
        let reg = region.as_deref();

        let parsed = parse_batch_lenient(&refs, reg, false);
        prop_assert_eq!(parsed.len(), refs.len());

        let valid = validate_strings_batch(&refs, reg);
        prop_assert_eq!(valid.len(), refs.len());

        let formatted = format_strings_batch(
            &refs,
            PhoneNumberFormat::E164,
            reg,
            FormatErrorMode::Original,
        )
        .expect("Original mode never errors");
        prop_assert_eq!(formatted.len(), refs.len());
    }

    #[test]
    fn random_region_example_round_trip_matches_exact(
        region_idx in 0usize..REGION_INDEX.len(),
        fmt_idx in 0u8..4u8
    ) {
        let terr = &all_territories()[usize::from(REGION_INDEX[region_idx].1)];
        if let Some(ex) = example_number(terr.id) {
            let fmt = match fmt_idx {
                0 => PhoneNumberFormat::E164,
                1 => PhoneNumberFormat::International,
                2 => PhoneNumberFormat::National,
                _ => PhoneNumberFormat::Rfc3966,
            };
            let formatted = format_number(&ex, fmt);
            let default_region = if fmt == PhoneNumberFormat::National {
                Some(terr.id)
            } else {
                None
            };
            let reparsed = parse(&formatted, default_region).expect("valid example round-trip");
            prop_assert!(is_valid_number(&reparsed));
            prop_assert_eq!(is_number_match(&ex, &reparsed), MatchType::ExactMatch);
        }
    }
}
