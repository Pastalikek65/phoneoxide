#![forbid(unsafe_code)]
//! Zero-ReDoS, low-memory Rust telephony engine grounded on Google `libphonenumber` metadata.

pub mod as_you_type;
pub mod batch;
pub mod consts;
pub mod error;
pub mod formatter;
pub mod matcher;
pub mod metadata;
pub mod parser;
pub mod regex_cache;
pub mod types;
pub mod validator;

pub use as_you_type::AsYouTypeFormatter;
pub use batch::{
    format_numbers_batch, format_strings_batch, parse_batch, parse_batch_lenient,
    parse_batch_strict, validate_numbers_batch, validate_strings_batch, BatchErrorMode,
    FormatErrorMode, PARALLEL_THRESHOLD,
};
pub use consts::{
    convert_alpha_characters_in_number, country_mobile_token, normalize_diallable_chars_only,
    normalize_digits, normalize_digits_only, REGION_CODE_FOR_NON_GEO_ENTITY, UNKNOWN_REGION,
};
pub use error::NumberParseError;
pub use formatter::{
    choose_formatting_pattern_for_number, format_by_pattern, format_in_original_format,
    format_national_number_with_carrier_code, format_national_number_with_preferred_carrier_code,
    format_nsn, format_nsn_using_pattern, format_number, format_number_for_mobile_dialing,
    format_out_of_country_calling_number, format_out_of_country_keeping_alpha_chars,
    length_of_geographical_area_code, length_of_national_destination_code, ndd_prefix_for_region,
};
pub use matcher::{PhoneNumberMatcher, DEFAULT_MAX_TRIES, DEFAULT_MIN_CANDIDATE_LENGTH};
pub use metadata::{
    all_territories, alt_formats_by_country_code, country_code_for_region, non_geo_territory,
    pattern_count, region_code_for_country_code, region_codes_for_country_code, supported_regions,
    territories_by_country_code, territory_by_region, IntlFormat, NumberFormat, PhoneNumberDesc,
    TerritoryMetadata, METADATA_VERSION, NO_PATTERN,
};
pub use parser::{
    extract_country_code, is_possible_number_string, maybe_extract_country_code,
    maybe_strip_national_prefix_and_carrier_code, parse, parse_into, parse_with_options,
};
pub use types::{
    CountryCodeSource, Leniency, MatchType, PhoneNumber, PhoneNumberFormat, PhoneNumberMatch,
    PhoneNumberType, ValidationResult,
};
pub use validator::{
    can_be_internationally_dialled, example_number, example_number_anywhere_for_type,
    example_number_for_non_geo_entity, example_number_for_type,
    get_metadata_for_region_or_calling_code, invalid_example_number, is_alpha_number,
    is_mobile_number_portable_region, is_nanpa_country, is_number_geographical, is_number_match,
    is_number_match_mixed, is_number_match_str, is_number_type_geographical, is_possible_number,
    is_possible_number_for_type, is_possible_number_for_type_with_reason,
    is_possible_number_with_reason, is_valid_number, is_valid_number_for_region,
    is_valid_region_code, number_type, number_type_helper, region_code_for_number,
    supported_types_for_non_geo_entity, supported_types_for_region, test_number_length,
    test_number_length_for_type, truncate_too_long_number,
};

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use crate::error::NumberParseError;
    use crate::formatter::{
        format_in_original_format, format_national_number_with_preferred_carrier_code,
        format_number, format_out_of_country_calling_number,
    };
    use crate::metadata::{
        all_territories, alt_formats_by_country_code, country_code_for_region, non_geo_territory,
        pattern_count, pattern_needs_captures, pattern_str, region_code_for_country_code,
        region_codes_for_country_code, supported_regions, territories_by_country_code,
        territory_by_region, IntlFormat, ALT_FORMATS_INDEX, COUNTRY_CODE_INDEX, METADATA_VERSION,
        NON_GEO_INDEX, NO_PATTERN, REGION_CODE_FOR_NON_GEO_ENTITY, REGION_INDEX, UNKNOWN_REGION,
    };
    use crate::parser::{is_possible_number_string, parse, parse_into, parse_with_options};
    use crate::regex_cache::{
        captures_full, captures_prefix, find_prefix_end, is_full_match, is_prefix_match,
        replace_full,
    };
    use crate::types::{
        CountryCodeSource, MatchType, PhoneNumber, PhoneNumberFormat, PhoneNumberType,
    };
    use crate::validator::{
        example_number, is_number_match, is_valid_number, is_valid_number_for_region, number_type,
        region_code_for_number,
    };

    #[test]
    fn metadata_counts_match_v9_0_45() {
        assert_eq!(METADATA_VERSION, "9.0.45");
        assert_eq!(all_territories().len(), 254);
        assert_eq!(REGION_INDEX.len(), 245);
        assert_eq!(supported_regions().len(), 245);
        assert_eq!(NON_GEO_INDEX.len(), 9);
        assert_eq!(COUNTRY_CODE_INDEX.len(), 215);
        assert_eq!(ALT_FORMATS_INDEX.len(), 46);
        assert!(pattern_count() > 2000 && pattern_count() < usize::from(NO_PATTERN));
    }

    #[test]
    fn lookup_tables_sorted_and_main_country_first() {
        assert!(REGION_INDEX.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(COUNTRY_CODE_INDEX.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(NON_GEO_INDEX.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(ALT_FORMATS_INDEX.windows(2).all(|w| w[0].0 < w[1].0));

        assert_eq!(region_code_for_country_code(1), "US");
        let nanpa: Vec<&str> = region_codes_for_country_code(1).collect();
        assert_eq!(nanpa[0], "US");
        assert!(nanpa.contains(&"CA"));
        assert!(nanpa.len() >= 25);

        assert_eq!(region_code_for_country_code(44), "GB");
        let cc44: Vec<&str> = region_codes_for_country_code(44).collect();
        assert_eq!(cc44[0], "GB");
        assert!(cc44.contains(&"JE"));

        let cc7: Vec<&str> = region_codes_for_country_code(7).collect();
        assert_eq!(cc7, vec!["RU", "KZ"]);

        assert_eq!(
            region_code_for_country_code(800),
            REGION_CODE_FOR_NON_GEO_ENTITY
        );
        assert_eq!(
            region_codes_for_country_code(800).collect::<Vec<_>>(),
            vec!["001"]
        );
        assert!(non_geo_territory(800).is_some());
        assert!(non_geo_territory(800).unwrap().is_non_geo());
        assert!(territory_by_region("001").is_none());

        assert_eq!(region_code_for_country_code(999), UNKNOWN_REGION);
        assert_eq!(region_codes_for_country_code(999).len(), 0);
        assert_eq!(country_code_for_region("ZZ"), 0);
        assert_eq!(country_code_for_region("us"), 1);
        assert_eq!(country_code_for_region("GB"), 44);
        assert_eq!(country_code_for_region("TR"), 90);
    }

    #[test]
    fn key_territories_metadata_and_rules() {
        let us = territory_by_region("US").expect("US metadata");
        assert_eq!(us.country_code, 1);
        assert!(us.main_country_for_code);
        assert!(us.same_mobile_and_fixed_line_pattern);
        assert_eq!(us.national_prefix, Some("1"));
        assert_eq!(
            pattern_str(us.national_prefix_for_parsing_pattern_id),
            Some("1")
        );
        assert!(us.general_desc.is_possible_length(10));
        assert!(us.general_desc.is_possible_local_only_length(7));
        assert!(!us.general_desc.is_possible_length(7));
        assert!(us.mobile.unwrap().is_possible_length(10));

        let gb = territory_by_region("GB").expect("GB metadata");
        assert_eq!(gb.country_code, 44);
        assert_eq!(gb.national_prefix, Some("0"));
        assert!(!gb.same_mobile_and_fixed_line_pattern);
        assert!(gb
            .number_formats
            .iter()
            .any(|nf| nf.national_prefix_formatting_rule == Some("0$1")));
        assert_ne!(alt_formats_by_country_code(44), []);

        let tr = territory_by_region("TR").expect("TR metadata");
        assert_eq!(tr.country_code, 90);
        assert_eq!(tr.national_prefix, Some("0"));
        assert!(tr.general_desc.is_possible_length(10));
        assert_ne!(alt_formats_by_country_code(90), []);

        let de = territory_by_region("DE").expect("DE metadata");
        assert_eq!(de.country_code, 49);
        assert_eq!(de.national_prefix, Some("0"));
        assert_ne!(alt_formats_by_country_code(49), []);

        let br = territory_by_region("BR").expect("BR metadata");
        assert_eq!(br.country_code, 55);
        assert_eq!(br.national_prefix_transform_rule, Some("$2"));
        assert!(pattern_needs_captures(
            br.national_prefix_for_parsing_pattern_id
        ));
        let br_caps = captures_prefix(br.national_prefix_for_parsing_pattern_id, "01511987654321")
            .expect("BR national prefix with carrier code should match");
        assert_eq!(br_caps.group(1, "01511987654321"), Some("15"));
        assert_eq!(br_caps.group(2, "01511987654321"), Some("11987654321"));
        assert_eq!(
            br_caps.expand_template("$2", "01511987654321"),
            "11987654321"
        );
        assert!(br.number_formats.iter().any(|nf| {
            nf.domestic_carrier_code_formatting_rule
                .is_some_and(|r| r.contains("$CC") && r.contains("$1"))
        }));

        let ar = territory_by_region("AR").expect("AR metadata");
        assert_eq!(ar.country_code, 54);
        assert_eq!(ar.national_prefix_transform_rule, Some("9$1"));
        let ar_caps = captures_prefix(ar.national_prefix_for_parsing_pattern_id, "0111512345678")
            .expect("AR mobile prefix should match");
        assert_eq!(ar_caps.group(1, "0111512345678"), Some("11"));
        assert_eq!(ar_caps.expand_template("9$1", "0111512345678"), "911");
        assert_eq!(ar_caps.full_end(), 5);

        let it = territory_by_region("IT").expect("IT metadata");
        assert_eq!(it.country_code, 39);
        assert_eq!(it.national_prefix, None);
        assert_eq!(it.national_prefix_for_parsing_pattern_id, NO_PATTERN);
        assert!(is_full_match(
            it.fixed_line.unwrap().pattern_id,
            it.fixed_line.unwrap().example_number.unwrap()
        ));

        let jp = territory_by_region("JP").expect("JP metadata");
        assert_eq!(jp.country_code, 81);
        assert_eq!(jp.national_prefix, Some("0"));
        assert_ne!(alt_formats_by_country_code(81), []);

        let ind = territory_by_region("IN").expect("IN metadata");
        assert_eq!(ind.country_code, 91);
        assert_eq!(ind.national_prefix, Some("0"));
        assert!(ind.has_intl_number_formats || !ind.number_formats.is_empty());

        let mut has_suppress = false;
        let mut has_custom = false;
        for terr in all_territories() {
            for nf in terr.number_formats {
                match nf.intl_format {
                    IntlFormat::Suppress => has_suppress = true,
                    IntlFormat::Custom(_) => has_custom = true,
                    IntlFormat::Inherit => {}
                }
            }
        }
        assert!(has_suppress);
        assert!(has_custom);
    }

    #[test]
    fn all_patterns_compile_and_all_examples_match() {
        let total = pattern_count();
        for id in 0..total {
            let pid = u16::try_from(id).unwrap();
            let _ = is_full_match(pid, "");
            let _ = is_prefix_match(pid, "");
            if pattern_needs_captures(pid) {
                let _ = captures_prefix(pid, "");
                let _ = captures_full(pid, "");
            }
        }

        let mut examples_checked = 0usize;
        for terr in all_territories() {
            let descs = [
                terr.fixed_line,
                terr.mobile,
                terr.toll_free,
                terr.premium_rate,
                terr.shared_cost,
                terr.personal_number,
                terr.voip,
                terr.pager,
                terr.uan,
                terr.voicemail,
            ];
            for desc in descs.into_iter().flatten() {
                if let Some(ex) = desc.example_number {
                    examples_checked += 1;
                    assert!(desc.is_possible_length(ex.len()));
                    assert!(terr.general_desc.is_possible_length(ex.len()));
                    assert!(is_full_match(desc.pattern_id, ex));
                    assert!(is_full_match(terr.general_desc.pattern_id, ex));
                }
            }
        }
        assert!(examples_checked >= 1100);
    }

    #[test]
    fn regex_cache_prefix_end_and_formatting_replace() {
        let us = territory_by_region("US").unwrap();
        assert_eq!(
            find_prefix_end(us.international_prefix_pattern_id, "011442083661177"),
            Some(3)
        );
        assert_eq!(
            find_prefix_end(us.international_prefix_pattern_id, "00442083661177"),
            None
        );

        let us_10 = us
            .number_formats
            .iter()
            .find(|nf| is_full_match(nf.pattern_id, "6502530000"))
            .expect("US 10-digit format");
        let formatted_nat =
            replace_full(us_10.pattern_id, "6502530000", us_10.format).expect("formatted US nat");
        assert_eq!(formatted_nat, "(650) 253-0000");
        assert_eq!(us_10.intl_format, IntlFormat::Custom("$1-$2-$3"));
        if let IntlFormat::Custom(intl_tpl) = us_10.intl_format {
            let formatted_intl =
                replace_full(us_10.pattern_id, "6502530000", intl_tpl).expect("formatted US intl");
            assert_eq!(formatted_intl, "650-253-0000");
        }

        assert_eq!(territories_by_country_code(44).len(), 4);
    }

    #[test]
    fn parse_validate_and_format_end_to_end() {
        // US vanity + extension + keep_raw_input
        let us = parse_with_options("1-800-GOOG-411 ext. 42", Some("US"), true, true).unwrap();
        assert_eq!(us.country_code, Some(1));
        assert_eq!(us.national_number, Some(8_004_664_411));
        assert_eq!(us.extension.as_deref(), Some("42"));
        assert_eq!(
            us.country_code_source,
            CountryCodeSource::FromNumberWithoutPlusSign
        );
        assert!(is_valid_number(&us));
        assert_eq!(number_type(&us), PhoneNumberType::TollFree);
        assert_eq!(format_number(&us, PhoneNumberFormat::E164), "+18004664411");
        assert_eq!(
            format_number(&us, PhoneNumberFormat::International),
            "+1 800-466-4411 ext. 42"
        );
        assert_eq!(
            format_number(&us, PhoneNumberFormat::Rfc3966),
            "tel:+1-800-466-4411;ext=42"
        );

        // GB via US IDD (including "+011 ..." retry branch)
        let gb_idd = parse("+011 44 20 8366 1177", Some("US")).unwrap();
        assert_eq!(gb_idd.country_code, Some(44));
        assert_eq!(gb_idd.national_number, Some(20_8366_1177));
        assert!(is_valid_number_for_region(&gb_idd, Some("GB")));
        assert_eq!(region_code_for_number(&gb_idd), Some("GB"));
        assert_eq!(
            format_out_of_country_calling_number(&gb_idd, "US"),
            "011 44 20 8366 1177"
        );

        // Italy leading zero preservation
        let it = parse("+39 02 3661 8300", None).unwrap();
        assert_eq!(it.country_code, Some(39));
        assert_eq!(it.national_number, Some(236_618_300));
        assert_eq!(it.italian_leading_zero, Some(true));
        assert_eq!(it.number_of_leading_zeros, None);
        assert!(is_valid_number(&it));
        assert_eq!(format_number(&it, PhoneNumberFormat::E164), "+390236618300");

        // Multiple leading zeros
        let multi_z = parse("0001234", Some("IT")).unwrap();
        assert_eq!(multi_z.italian_leading_zero, Some(true));
        assert_eq!(multi_z.number_of_leading_zeros, Some(3));
        assert_eq!(multi_z.national_number, Some(1234));
        assert_eq!(multi_z.national_significant_number(), "0001234");

        // Brazil carrier code & $2 transform rule
        let br = parse_with_options("015 11 98765-4321", Some("BR"), true, true).unwrap();
        assert_eq!(br.country_code, Some(55));
        assert_eq!(br.national_number, Some(11_987_654_321));
        assert_eq!(br.preferred_domestic_carrier_code.as_deref(), Some("15"));
        assert!(is_valid_number(&br));
        assert_eq!(format_in_original_format(&br, "BR"), "015 11 98765-4321");
        assert_eq!(
            format_national_number_with_preferred_carrier_code(&br, ""),
            "0 15 (11) 98765-4321"
        );

        // Argentina mobile transform rule ("9$1")
        let ar = parse("011 15 2345 6789", Some("AR")).unwrap();
        assert_eq!(ar.country_code, Some(54));
        assert_eq!(ar.national_number, Some(91_123_456_789));
        assert!(is_valid_number(&ar));

        // RFC 3966 phone-context (global-number-digits, domainname, isub, invalid)
        let rfc_global = parse("tel:253-0000;phone-context=+1-650", None).unwrap();
        assert_eq!(rfc_global.country_code, Some(1));
        assert_eq!(rfc_global.national_number, Some(6_502_530_000));

        let rfc_dom = parse(
            "tel:650-253-0000;isub=123;phone-context=example.com",
            Some("US"),
        )
        .unwrap();
        assert_eq!(rfc_dom.country_code, Some(1));
        assert_eq!(rfc_dom.national_number, Some(6_502_530_000));

        let rfc_bad = parse("tel:650-253-0000;phone-context=", Some("US")).unwrap_err();
        assert_eq!(rfc_bad, NumberParseError::invalid_phone_context());
    }

    #[test]
    fn parse_error_codes_and_in_place_mutation() {
        // Error branches
        assert_eq!(
            parse("650-253-0000", None).unwrap_err().error_type_code(),
            NumberParseError::INVALID_COUNTRY_CODE
        );
        assert_eq!(
            parse("+999 123 4567", None).unwrap_err().error_type_code(),
            NumberParseError::INVALID_COUNTRY_CODE
        );
        assert_eq!(
            parse("abc", Some("US")).unwrap_err().error_type_code(),
            NumberParseError::NOT_A_NUMBER
        );
        assert_eq!(
            parse("+12", None).unwrap_err().error_type_code(),
            NumberParseError::NOT_A_NUMBER
        );
        assert_eq!(
            parse("011 12", Some("US")).unwrap_err().error_type_code(),
            NumberParseError::TOO_SHORT_AFTER_IDD
        );
        assert_eq!(
            parse("+44 1", None).unwrap_err().error_type_code(),
            NumberParseError::TOO_SHORT_NSN
        );
        assert_eq!(
            parse(&"1".repeat(251), Some("US"))
                .unwrap_err()
                .error_type_code(),
            NumberParseError::TOO_LONG
        );
        assert_eq!(
            parse("223456789012345678", Some("US"))
                .unwrap_err()
                .error_type_code(),
            NumberParseError::TOO_LONG
        );

        // parse_into mutates in-place & is_possible_number_string
        let mut target = PhoneNumber::new();
        parse_into("+90 532 123 45 67", None, false, true, &mut target).unwrap();
        assert_eq!(target.country_code, Some(90));
        assert_eq!(target.national_number, Some(5_321_234_567));
        assert!(is_possible_number_string("650-253-0000", "US"));
        assert!(!is_possible_number_string("not a phone", "US"));
    }

    #[test]
    fn all_supported_region_examples_round_trip() {
        let mut count = 0usize;
        for region in supported_regions() {
            if let Some(ex) = example_number(region) {
                count += 1;
                assert!(is_valid_number(&ex), "example for {region} invalid");
                let e164 = format_number(&ex, PhoneNumberFormat::E164);
                let reparsed = parse(&e164, None)
                    .unwrap_or_else(|e| panic!("failed to reparse {e164} ({region}): {e}"));
                assert_eq!(is_number_match(&ex, &reparsed), MatchType::ExactMatch);
            }
        }
        assert!(count >= 240);
    }

    proptest! {
        #[test]
        fn parse_never_panics_on_arbitrary_utf8(
            input in "\\PC{0,300}",
            region in prop::option::of("[A-Za-z0-9]{0,4}")
        ) {
            let _ = parse(&input, region.as_deref());
        }

        #[test]
        fn valid_e164_formatting_round_trips(
            region_idx in 0usize..REGION_INDEX.len(),
            fmt_idx in 0u8..4u8
        ) {
            let terr = &crate::metadata::TERRITORIES[usize::from(REGION_INDEX[region_idx].1)];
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
                if let Ok(parsed) = parse(&formatted, default_region) {
                    prop_assert_eq!(is_number_match(&ex, &parsed), MatchType::ExactMatch);
                }
            }
        }
    }
}
