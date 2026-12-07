//! Phone number validation, type classification, region resolution, matching, and example
//! number generation mirroring upstream `phonenumbers==9.0.45`.

use crate::consts::{
    self, is_geo_mobile_country, MAX_INPUT_STRING_LENGTH, MIN_LENGTH_FOR_NSN, NANPA_COUNTRY_CODE,
    REGION_CODE_FOR_NON_GEO_ENTITY, UNKNOWN_REGION,
};
use crate::error::NumberParseError;
use crate::metadata::{self, PhoneNumberDesc, TerritoryMetadata, NO_PATTERN};
use crate::parser;
use crate::regex_cache;
use crate::types::{MatchType, PhoneNumber, PhoneNumberType, ValidationResult};

/// Returns `true` if `region_code` is a supported uppercase 2-letter ISO geographic region code.
///
/// Matches upstream `_is_valid_region_code`: returns `false` for `None`, `"001"`, `"ZZ"`,
/// and lowercase codes like `"us"`.
#[inline]
pub fn is_valid_region_code(region_code: Option<&str>) -> bool {
    let Some(code) = region_code else {
        return false;
    };
    code.len() == 2
        && code.bytes().all(|b| b.is_ascii_uppercase())
        && metadata::territory_by_region(code).is_some()
}

/// Returns `true` if `region_code` is a supported uppercase NANPA region (calling code `1`).
#[inline]
pub fn is_nanpa_country(region_code: Option<&str>) -> bool {
    let Some(code) = region_code else {
        return false;
    };
    if code.len() != 2 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
        return false;
    }
    metadata::territory_by_region(code)
        .is_some_and(|t| i32::from(t.country_code) == NANPA_COUNTRY_CODE)
}

/// Resolves [`TerritoryMetadata`] for either a non-geographical calling code (`region_code == "001"`)
/// or a geographic 2-letter region code.
#[inline]
pub fn get_metadata_for_region_or_calling_code(
    country_calling_code: i32,
    region_code: &str,
) -> Option<&'static TerritoryMetadata> {
    if region_code == REGION_CODE_FOR_NON_GEO_ENTITY {
        u16::try_from(country_calling_code)
            .ok()
            .and_then(metadata::non_geo_territory)
    } else {
        metadata::territory_by_region(region_code)
    }
}

/// Returns the [`PhoneNumberDesc`] corresponding to `num_type` within `metadata`.
#[inline]
fn number_desc_by_type(
    metadata: &TerritoryMetadata,
    num_type: PhoneNumberType,
) -> Option<&PhoneNumberDesc> {
    match num_type {
        PhoneNumberType::PremiumRate => metadata.premium_rate.as_ref(),
        PhoneNumberType::TollFree => metadata.toll_free.as_ref(),
        PhoneNumberType::Mobile => metadata.mobile.as_ref(),
        PhoneNumberType::FixedLine | PhoneNumberType::FixedLineOrMobile => {
            metadata.fixed_line.as_ref()
        }
        PhoneNumberType::SharedCost => metadata.shared_cost.as_ref(),
        PhoneNumberType::Voip => metadata.voip.as_ref(),
        PhoneNumberType::PersonalNumber => metadata.personal_number.as_ref(),
        PhoneNumberType::Pager => metadata.pager.as_ref(),
        PhoneNumberType::Uan => metadata.uan.as_ref(),
        PhoneNumberType::Voicemail => metadata.voicemail.as_ref(),
        PhoneNumberType::Unknown => Some(&metadata.general_desc),
    }
}

/// Returns `true` if `desc` carries valid national possible-length data.
#[inline]
const fn desc_has_possible_number_data(desc: Option<&PhoneNumberDesc>) -> bool {
    match desc {
        Some(d) => d.possible_length_mask != 0,
        None => false,
    }
}

/// Returns `true` if `desc` carries any example, possible-length, or pattern data.
#[inline]
const fn desc_has_data(desc: Option<&PhoneNumberDesc>) -> bool {
    match desc {
        Some(d) => d.example_number.is_some() || d.possible_length_mask != 0 || d.has_pattern(),
        None => false,
    }
}

/// Returns `true` if `national_number` satisfies `desc`'s length bitmask and full regex pattern.
///
/// Performs an `O(1)` bitmask check before touching the lazy ASCII regex cache.
#[inline]
pub fn match_number_desc(national_number: &str, desc: &PhoneNumberDesc) -> bool {
    let actual_len = national_number.len();
    if desc.possible_length_mask != 0 && !desc.is_possible_length(actual_len) {
        return false;
    }
    if !desc.has_pattern() {
        return false;
    }
    regex_cache::is_full_match(desc.pattern_id, national_number)
}

#[inline]
fn match_opt_desc(national_number: &str, desc: Option<&PhoneNumberDesc>) -> bool {
    desc.is_some_and(|d| match_number_desc(national_number, d))
}

/// Evaluates whether `number` has a possible length against `metadata.general_desc`.
#[inline]
pub fn test_number_length(number: &str, metadata: &TerritoryMetadata) -> ValidationResult {
    test_number_length_for_type(number, metadata, PhoneNumberType::Unknown)
}

/// Evaluates whether `number` has a possible length for a specific [`PhoneNumberType`]
/// in `metadata`, matching upstream `_test_number_length`.
pub fn test_number_length_for_type(
    number: &str,
    metadata: &TerritoryMetadata,
    num_type: PhoneNumberType,
) -> ValidationResult {
    let desc_for_type = number_desc_by_type(metadata, num_type);

    let (mut possible_mask, mut local_mask) = match desc_for_type {
        Some(desc) => (
            desc.possible_length_mask,
            desc.possible_length_local_only_mask,
        ),
        None => (metadata.general_desc.possible_length_mask, 0),
    };

    if num_type == PhoneNumberType::FixedLineOrMobile {
        if !desc_has_possible_number_data(metadata.fixed_line.as_ref()) {
            return test_number_length_for_type(number, metadata, PhoneNumberType::Mobile);
        }
        if let Some(mobile_desc) = metadata.mobile.as_ref() {
            if mobile_desc.possible_length_mask != 0 {
                possible_mask |= mobile_desc.possible_length_mask;
                local_mask |= mobile_desc.possible_length_local_only_mask;
            }
        }
    }

    if desc_for_type.is_none() || possible_mask == 0 {
        return ValidationResult::InvalidLength;
    }

    let actual_len = number.len();
    if actual_len < 32 && (local_mask & (1u32 << actual_len)) != 0 {
        return ValidationResult::IsPossibleLocalOnly;
    }

    let min_len = possible_mask.trailing_zeros() as usize;
    let max_len = possible_mask.ilog2() as usize;

    if actual_len == min_len {
        ValidationResult::IsPossible
    } else if actual_len < min_len {
        ValidationResult::TooShort
    } else if actual_len > max_len {
        ValidationResult::TooLong
    } else if actual_len < 32 && (possible_mask & (1u32 << actual_len)) != 0 {
        ValidationResult::IsPossible
    } else {
        ValidationResult::InvalidLength
    }
}

/// Returns `true` if `num` is a possible number (either `IsPossible` or `IsPossibleLocalOnly`).
#[inline]
pub fn is_possible_number(num: &PhoneNumber) -> bool {
    matches!(
        is_possible_number_with_reason(num),
        ValidationResult::IsPossible | ValidationResult::IsPossibleLocalOnly
    )
}

/// Checks whether `num` is a possible number and returns the detailed [`ValidationResult`].
#[inline]
pub fn is_possible_number_with_reason(num: &PhoneNumber) -> ValidationResult {
    is_possible_number_for_type_with_reason(num, PhoneNumberType::Unknown)
}

/// Returns `true` if `num` is a possible number of type `num_type`
/// (`IsPossible` or `IsPossibleLocalOnly`).
#[inline]
pub fn is_possible_number_for_type(num: &PhoneNumber, num_type: PhoneNumberType) -> bool {
    matches!(
        is_possible_number_for_type_with_reason(num, num_type),
        ValidationResult::IsPossible | ValidationResult::IsPossibleLocalOnly
    )
}

/// Checks whether `num` is a possible number for `num_type` and returns the detailed
/// [`ValidationResult`].
pub fn is_possible_number_for_type_with_reason(
    num: &PhoneNumber,
    num_type: PhoneNumberType,
) -> ValidationResult {
    let Some(cc) = num.country_code else {
        return ValidationResult::InvalidCountryCode;
    };
    let Ok(cc_u16) = u16::try_from(cc) else {
        return ValidationResult::InvalidCountryCode;
    };
    let region_code = metadata::region_code_for_country_code(cc_u16);
    if region_code == UNKNOWN_REGION {
        return ValidationResult::InvalidCountryCode;
    }
    let Some(meta) = get_metadata_for_region_or_calling_code(cc, region_code) else {
        return ValidationResult::InvalidCountryCode;
    };
    let nsn = num.national_significant_number();
    test_number_length_for_type(&nsn, meta, num_type)
}

/// Classifies the [`PhoneNumberType`] of `num`, returning [`PhoneNumberType::Unknown`] if invalid.
pub fn number_type(num: &PhoneNumber) -> PhoneNumberType {
    let Some(cc) = num.country_code else {
        return PhoneNumberType::Unknown;
    };
    let Some(region_code) = region_code_for_number(num) else {
        return PhoneNumberType::Unknown;
    };
    let Some(meta) = get_metadata_for_region_or_calling_code(cc, region_code) else {
        return PhoneNumberType::Unknown;
    };
    let nsn = num.national_significant_number();
    number_type_helper(&nsn, meta)
}

/// Classifies `national_number` against `metadata` following exact upstream precedence.
pub fn number_type_helper(national_number: &str, metadata: &TerritoryMetadata) -> PhoneNumberType {
    if !match_number_desc(national_number, &metadata.general_desc) {
        return PhoneNumberType::Unknown;
    }
    if match_opt_desc(national_number, metadata.premium_rate.as_ref()) {
        return PhoneNumberType::PremiumRate;
    }
    if match_opt_desc(national_number, metadata.toll_free.as_ref()) {
        return PhoneNumberType::TollFree;
    }
    if match_opt_desc(national_number, metadata.shared_cost.as_ref()) {
        return PhoneNumberType::SharedCost;
    }
    if match_opt_desc(national_number, metadata.voip.as_ref()) {
        return PhoneNumberType::Voip;
    }
    if match_opt_desc(national_number, metadata.personal_number.as_ref()) {
        return PhoneNumberType::PersonalNumber;
    }
    if match_opt_desc(national_number, metadata.pager.as_ref()) {
        return PhoneNumberType::Pager;
    }
    if match_opt_desc(national_number, metadata.uan.as_ref()) {
        return PhoneNumberType::Uan;
    }
    if match_opt_desc(national_number, metadata.voicemail.as_ref()) {
        return PhoneNumberType::Voicemail;
    }

    if match_opt_desc(national_number, metadata.fixed_line.as_ref()) {
        if metadata.same_mobile_and_fixed_line_pattern
            || match_opt_desc(national_number, metadata.mobile.as_ref())
        {
            return PhoneNumberType::FixedLineOrMobile;
        }
        return PhoneNumberType::FixedLine;
    }

    if !metadata.same_mobile_and_fixed_line_pattern
        && match_opt_desc(national_number, metadata.mobile.as_ref())
    {
        return PhoneNumberType::Mobile;
    }

    PhoneNumberType::Unknown
}

/// Returns `true` if `num` matches a valid pattern for its resolved region or non-geo entity.
#[inline]
pub fn is_valid_number(num: &PhoneNumber) -> bool {
    let region_code = region_code_for_number(num);
    is_valid_number_for_region(num, region_code)
}

/// Returns `true` if `num` matches a valid pattern specifically for `region_code`.
pub fn is_valid_number_for_region(num: &PhoneNumber, region_code: Option<&str>) -> bool {
    let Some(region) = region_code else {
        return false;
    };
    let Some(cc) = num.country_code else {
        return false;
    };
    let Some(meta) = get_metadata_for_region_or_calling_code(cc, region) else {
        return false;
    };
    if region != REGION_CODE_FOR_NON_GEO_ENTITY && i32::from(meta.country_code) != cc {
        return false;
    }
    let nsn = num.national_significant_number();
    number_type_helper(&nsn, meta) != PhoneNumberType::Unknown
}

/// Resolves the ISO region code (or `"001"` for non-geo entities) for `num`, or `None` if unknown.
pub fn region_code_for_number(num: &PhoneNumber) -> Option<&'static str> {
    let cc = u16::try_from(num.country_code?).ok()?;
    let mut territories = metadata::territories_by_country_code(cc);
    match territories.len() {
        0 => return None,
        1 => return territories.next().map(|t| t.id),
        _ => {}
    }

    let nsn = num.national_significant_number();
    for territory in territories {
        if territory.leading_digits_pattern_id != NO_PATTERN {
            if regex_cache::is_prefix_match(territory.leading_digits_pattern_id, &nsn) {
                return Some(territory.id);
            }
        } else if number_type_helper(&nsn, territory) != PhoneNumberType::Unknown {
            return Some(territory.id);
        }
    }
    None
}

/// Returns `true` if `num` has a geographical association.
#[inline]
pub fn is_number_geographical(num: &PhoneNumber) -> bool {
    let Some(cc) = num.country_code else {
        return false;
    };
    is_number_type_geographical(number_type(num), cc)
}

/// Returns `true` if numbers of `num_type` in `country_calling_code` have a geographical association.
#[inline]
pub const fn is_number_type_geographical(
    num_type: PhoneNumberType,
    country_calling_code: i32,
) -> bool {
    matches!(
        num_type,
        PhoneNumberType::FixedLine | PhoneNumberType::FixedLineOrMobile
    ) || (matches!(num_type, PhoneNumberType::Mobile)
        && is_geo_mobile_country(country_calling_code))
}

fn is_national_number_suffix_of_other(first: &PhoneNumber, second: &PhoneNumber) -> bool {
    let nn1 = first
        .national_number
        .map_or_else(|| "None".to_owned(), |n| n.to_string());
    let nn2 = second
        .national_number
        .map_or_else(|| "None".to_owned(), |n| n.to_string());
    nn1.ends_with(&nn2) || nn2.ends_with(&nn1)
}

/// Compares two [`PhoneNumber`] objects, matching upstream `_is_number_match_OO`.
pub fn is_number_match(first: &PhoneNumber, second: &PhoneNumber) -> MatchType {
    let mut num1 = first.copy_core_fields_only();
    let num2 = second.copy_core_fields_only();

    if let (Some(ref ext1), Some(ref ext2)) = (&num1.extension, &num2.extension) {
        if ext1 != ext2 {
            return MatchType::NoMatch;
        }
    }

    let cc1 = num1.country_code;
    let cc2 = num2.country_code;
    if cc1 != Some(0) && cc2 != Some(0) {
        if num1 == num2 {
            return MatchType::ExactMatch;
        }
        if cc1 == cc2 && is_national_number_suffix_of_other(&num1, &num2) {
            return MatchType::ShortNsnMatch;
        }
        return MatchType::NoMatch;
    }

    num1.country_code = cc2;
    if num1 == num2 {
        return MatchType::NsnMatch;
    }
    if is_national_number_suffix_of_other(&num1, &num2) {
        return MatchType::ShortNsnMatch;
    }
    MatchType::NoMatch
}

/// Compares a [`PhoneNumber`] with a phone number string, matching upstream `_is_number_match_OS`.
pub fn is_number_match_mixed(first: &PhoneNumber, second: &str) -> MatchType {
    match parser::parse(second, Some(UNKNOWN_REGION)) {
        Ok(num2) => is_number_match(first, &num2),
        Err(NumberParseError::InvalidCountryCode(_)) => {
            let region1 = first
                .country_code
                .and_then(|cc| u16::try_from(cc).ok())
                .map_or(UNKNOWN_REGION, metadata::region_code_for_country_code);
            if region1 == UNKNOWN_REGION {
                match parser::parse_with_options(second, None, false, false) {
                    Ok(num2) => is_number_match(first, &num2),
                    Err(_) => MatchType::NotANumber,
                }
            } else {
                match parser::parse(second, Some(region1)) {
                    Ok(num2) => {
                        let m = is_number_match(first, &num2);
                        if m == MatchType::ExactMatch {
                            MatchType::NsnMatch
                        } else {
                            m
                        }
                    }
                    Err(_) => MatchType::NotANumber,
                }
            }
        }
        Err(_) => MatchType::NotANumber,
    }
}

/// Compares two phone number strings, matching upstream `_is_number_match_SS`.
pub fn is_number_match_str(first: &str, second: &str) -> MatchType {
    match parser::parse(first, Some(UNKNOWN_REGION)) {
        Ok(num1) => is_number_match_mixed(&num1, second),
        Err(NumberParseError::InvalidCountryCode(_)) => {
            match parser::parse(second, Some(UNKNOWN_REGION)) {
                Ok(num2) => is_number_match_mixed(&num2, first),
                Err(NumberParseError::InvalidCountryCode(_)) => {
                    match (
                        parser::parse_with_options(first, None, false, false),
                        parser::parse_with_options(second, None, false, false),
                    ) {
                        (Ok(num1), Ok(num2)) => is_number_match(&num1, &num2),
                        _ => MatchType::NotANumber,
                    }
                }
                Err(_) => MatchType::NotANumber,
            }
        }
        Err(_) => MatchType::NotANumber,
    }
}

/// Returns `true` if `num` can be dialled from outside its country, or is unknown/non-geo.
pub fn can_be_internationally_dialled(num: &PhoneNumber) -> bool {
    let Some(region) = region_code_for_number(num) else {
        return true;
    };
    let Some(meta) = metadata::territory_by_region(region) else {
        return true;
    };
    let Some(ref no_intl) = meta.no_international_dialling else {
        return true;
    };
    let nsn = num.national_significant_number();
    !match_number_desc(&nsn, no_intl)
}

/// Returns `true` if `region_code` supports mobile number portability.
#[inline]
pub fn is_mobile_number_portable_region(region_code: &str) -> bool {
    metadata::territory_by_region(region_code).is_some_and(|m| m.mobile_number_portable_region)
}

/// Returns the [`PhoneNumberType`]s supported by `region_code` (excluding `FixedLineOrMobile`
/// and `Unknown`).
pub fn supported_types_for_region(region_code: &str) -> Vec<PhoneNumberType> {
    if !is_valid_region_code(Some(region_code)) {
        return Vec::new();
    }
    let Some(meta) = metadata::territory_by_region(region_code) else {
        return Vec::new();
    };
    supported_types_for_metadata(meta)
}

/// Returns the [`PhoneNumberType`]s supported by a non-geographical calling code.
pub fn supported_types_for_non_geo_entity(country_calling_code: i32) -> Vec<PhoneNumberType> {
    let Some(meta) = u16::try_from(country_calling_code)
        .ok()
        .and_then(metadata::non_geo_territory)
    else {
        return Vec::new();
    };
    supported_types_for_metadata(meta)
}

fn supported_types_for_metadata(metadata: &TerritoryMetadata) -> Vec<PhoneNumberType> {
    let mut out = Vec::new();
    for num_type in PhoneNumberType::ALL {
        if matches!(
            num_type,
            PhoneNumberType::FixedLineOrMobile | PhoneNumberType::Unknown
        ) {
            continue;
        }
        if desc_has_data(number_desc_by_type(metadata, num_type)) {
            out.push(num_type);
        }
    }
    out
}

/// Attempts to extract a valid number by stripping trailing digits from `num` in-place.
///
/// If no valid number can be obtained, `num` is left unmodified and `false` is returned.
pub fn truncate_too_long_number(num: &mut PhoneNumber) -> bool {
    if is_valid_number(num) {
        return true;
    }
    let Some(mut national_number) = num.national_number else {
        return false;
    };
    let mut copy = num.clone();

    while !is_valid_number(&copy) {
        national_number /= 10;
        copy.national_number = Some(national_number);
        if is_possible_number_with_reason(&copy) == ValidationResult::TooShort
            || national_number == 0
        {
            return false;
        }
    }
    num.national_number = Some(national_number);
    true
}

/// Returns `true` if `number` is a viable vanity (alpha) number containing at least 3 ASCII
/// letters before any extension.
pub fn is_alpha_number(number: &str) -> bool {
    if number.chars().count() > MAX_INPUT_STRING_LENGTH {
        return false;
    }
    if !consts::is_viable_phone_number(number) {
        return false;
    }
    let mut stripped = number.to_owned();
    let _ = consts::maybe_strip_extension(&mut stripped);
    consts::has_at_least_three_alpha_chars(&stripped)
}

/// Returns a valid fixed-line example [`PhoneNumber`] for `region_code`, or `None` if unsupported.
#[inline]
pub fn example_number(region_code: &str) -> Option<PhoneNumber> {
    example_number_for_type(region_code, PhoneNumberType::FixedLine)
}

/// Returns a valid example [`PhoneNumber`] of `num_type` for `region_code`, or `None` if unavailable.
pub fn example_number_for_type(
    region_code: &str,
    num_type: PhoneNumberType,
) -> Option<PhoneNumber> {
    if !is_valid_region_code(Some(region_code)) {
        return None;
    }
    let meta = metadata::territory_by_region(region_code)?;
    let desc = number_desc_by_type(meta, num_type)?;
    let example = desc.example_number?;
    parser::parse(example, Some(region_code)).ok()
}

/// Returns a valid example [`PhoneNumber`] of `num_type` from any supported region or non-geo entity.
pub fn example_number_anywhere_for_type(num_type: PhoneNumberType) -> Option<PhoneNumber> {
    for region in metadata::supported_regions() {
        if let Some(num) = example_number_for_type(region, num_type) {
            return Some(num);
        }
    }
    for territory in metadata::all_territories() {
        if !territory.is_non_geo() {
            continue;
        }
        if let Some(desc) = number_desc_by_type(territory, num_type) {
            if let Some(example) = desc.example_number {
                let full = format!("+{}{example}", territory.country_code);
                if let Ok(num) = parser::parse(&full, Some(UNKNOWN_REGION)) {
                    return Some(num);
                }
            }
        }
    }
    None
}

/// Returns a valid example [`PhoneNumber`] for a non-geographical calling code (e.g. `800`, `888`).
pub fn example_number_for_non_geo_entity(country_calling_code: i32) -> Option<PhoneNumber> {
    let cc = u16::try_from(country_calling_code).ok()?;
    let meta = metadata::non_geo_territory(cc)?;
    let candidates = [
        meta.mobile.as_ref(),
        meta.toll_free.as_ref(),
        meta.shared_cost.as_ref(),
        meta.voip.as_ref(),
        meta.voicemail.as_ref(),
        meta.uan.as_ref(),
        meta.premium_rate.as_ref(),
    ];
    for desc in candidates.into_iter().flatten() {
        if let Some(example) = desc.example_number {
            let full = format!("+{cc}{example}");
            if let Ok(num) = parser::parse(&full, Some(UNKNOWN_REGION)) {
                return Some(num);
            }
        }
    }
    None
}

/// Returns an invalid-but-parseable [`PhoneNumber`] for `region_code` (useful for testing),
/// or `None` for unsupported regions or `"001"`.
pub fn invalid_example_number(region_code: &str) -> Option<PhoneNumber> {
    if !is_valid_region_code(Some(region_code)) {
        return None;
    }
    let meta = metadata::territory_by_region(region_code)?;
    let example = meta.fixed_line.as_ref()?.example_number?;
    let mut len = example.len().saturating_sub(1);
    while len >= MIN_LENGTH_FOR_NSN {
        if let Ok(candidate) = parser::parse(&example[..len], Some(region_code)) {
            if !is_valid_number(&candidate) {
                return Some(candidate);
            }
        }
        len = len.saturating_sub(1);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        can_be_internationally_dialled, example_number, example_number_for_non_geo_entity,
        example_number_for_type, get_metadata_for_region_or_calling_code, invalid_example_number,
        is_alpha_number, is_nanpa_country, is_number_geographical, is_number_match,
        is_number_match_mixed, is_number_match_str, is_possible_number,
        is_possible_number_for_type_with_reason, is_possible_number_with_reason, is_valid_number,
        is_valid_number_for_region, is_valid_region_code, number_type, region_code_for_number,
        truncate_too_long_number,
    };
    use crate::types::{MatchType, PhoneNumber, PhoneNumberType, ValidationResult};

    #[test]
    fn region_and_nanpa_checks_match_upstream_case_rules() {
        assert!(is_valid_region_code(Some("US")));
        assert!(is_valid_region_code(Some("TR")));
        assert!(!is_valid_region_code(Some("us")));
        assert!(!is_valid_region_code(Some("001")));
        assert!(!is_valid_region_code(Some("ZZ")));
        assert!(!is_valid_region_code(None));

        assert!(is_nanpa_country(Some("US")));
        assert!(is_nanpa_country(Some("CA")));
        assert!(!is_nanpa_country(Some("us")));
        assert!(!is_nanpa_country(Some("GB")));

        assert!(get_metadata_for_region_or_calling_code(800, "001").is_some());
        assert!(get_metadata_for_region_or_calling_code(1, "001").is_none());
        assert!(get_metadata_for_region_or_calling_code(1, "US").is_some());
    }

    #[test]
    fn validation_typing_and_region_resolution_work_across_regions() {
        let us = PhoneNumber {
            country_code: Some(1),
            national_number: Some(6_502_530_000),
            ..PhoneNumber::default()
        };
        assert!(is_valid_number(&us));
        assert!(is_valid_number_for_region(&us, Some("US")));
        assert!(is_valid_number_for_region(&us, Some("us")));
        assert!(!is_valid_number_for_region(&us, Some("CA")));
        assert_eq!(region_code_for_number(&us), Some("US"));
        assert_eq!(number_type(&us), PhoneNumberType::FixedLineOrMobile);
        assert!(is_number_geographical(&us));
        assert!(is_possible_number(&us));
        assert_eq!(
            is_possible_number_with_reason(&us),
            ValidationResult::IsPossible
        );
        assert_eq!(
            is_possible_number_for_type_with_reason(&us, PhoneNumberType::Pager),
            ValidationResult::InvalidLength
        );
        assert!(can_be_internationally_dialled(&us));

        // US local-only 7-digit number is possible (local-only), not valid.
        let us_local = PhoneNumber {
            country_code: Some(1),
            national_number: Some(2_530_000),
            ..PhoneNumber::default()
        };
        assert_eq!(
            is_possible_number_with_reason(&us_local),
            ValidationResult::IsPossibleLocalOnly
        );
        assert!(is_possible_number(&us_local));
        assert!(!is_valid_number(&us_local));

        // Italy leading zero fixed-line number.
        let it = PhoneNumber {
            country_code: Some(39),
            national_number: Some(236_618_300),
            italian_leading_zero: Some(true),
            ..PhoneNumber::default()
        };
        assert!(is_valid_number(&it));
        assert_eq!(region_code_for_number(&it), Some("IT"));
        assert_eq!(number_type(&it), PhoneNumberType::FixedLine);

        // Non-geo +800 toll-free.
        let non_geo = example_number_for_non_geo_entity(800).expect("+800 example");
        assert!(is_valid_number(&non_geo));
        assert_eq!(region_code_for_number(&non_geo), Some("001"));
        assert!(is_valid_number_for_region(&non_geo, Some("001")));
        assert!(can_be_internationally_dialled(&non_geo));
    }

    #[test]
    fn match_truncate_alpha_and_examples() {
        let a = PhoneNumber {
            country_code: Some(1),
            national_number: Some(6_502_530_000),
            ..PhoneNumber::default()
        };
        let b = PhoneNumber {
            country_code: Some(1),
            national_number: Some(2_530_000),
            ..PhoneNumber::default()
        };
        assert_eq!(is_number_match(&a, &a), MatchType::ExactMatch);
        assert_eq!(is_number_match(&a, &b), MatchType::ShortNsnMatch);
        assert_eq!(
            is_number_match_mixed(&a, "650-253-0000"),
            MatchType::NsnMatch
        );
        assert_eq!(
            is_number_match_str("+1 650 253 0000", "+16502530000"),
            MatchType::ExactMatch
        );

        let mut too_long = PhoneNumber {
            country_code: Some(1),
            national_number: Some(6_502_530_000_999),
            ..PhoneNumber::default()
        };
        assert!(truncate_too_long_number(&mut too_long));
        assert_eq!(too_long.national_number, Some(6_502_530_000));

        assert!(is_alpha_number("1-800-MICROSOFT"));
        assert!(!is_alpha_number("650-253-0000"));

        let ex_tr = example_number("TR").expect("TR fixed-line example");
        assert!(is_valid_number_for_region(&ex_tr, Some("TR")));
        assert!(example_number("001").is_none());
        assert!(example_number_for_type("GB", PhoneNumberType::Mobile).is_some());

        let inv_us = invalid_example_number("US").expect("US invalid example");
        assert!(!is_valid_number(&inv_us));
    }
}
