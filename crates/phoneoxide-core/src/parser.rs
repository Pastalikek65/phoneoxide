//! Zero-ReDoS phone number parser mirroring Google `libphonenumber` / Python `phonenumbers` v9.0.45.

use std::borrow::Cow;

use crate::consts::{
    extract_possible_number, is_valid_rfc3966_domainname, is_valid_rfc3966_global_number_digits,
    is_viable_phone_number, maybe_strip_extension, normalize_for_parsing,
    parse_prefix_as_idd_with_end, strip_leading_plus_chars, MAX_INPUT_STRING_LENGTH,
    MAX_LENGTH_COUNTRY_CODE, MAX_LENGTH_FOR_NSN, MIN_LENGTH_FOR_NSN, PLUS_SIGN,
    RFC3966_ISDN_SUBADDRESS, RFC3966_PHONE_CONTEXT, RFC3966_PREFIX,
};
use crate::error::NumberParseError;
use crate::metadata::{
    region_code_for_country_code, territory_by_region, territory_indices_by_country_code,
    TerritoryMetadata, NO_PATTERN,
};
use crate::regex_cache::{captures_prefix, find_prefix_end, is_full_match};
use crate::types::{CountryCodeSource, PhoneNumber, ValidationResult};
use crate::validator::{
    get_metadata_for_region_or_calling_code, is_possible_number, is_valid_region_code,
    test_number_length,
};

/// Parses a phone number string using an optional default ISO-3166 alpha-2 region code.
///
/// Mirrors `phonenumbers.parse(number, region=default_region)`.
#[inline]
pub fn parse(number: &str, default_region: Option<&str>) -> Result<PhoneNumber, NumberParseError> {
    parse_with_options(number, default_region, false, true)
}

/// Parses a phone number string with explicit `keep_raw_input` and `check_region` controls.
///
/// Mirrors `phonenumbers.parse(number, region=default_region, keep_raw_input=..., _check_region=...)`.
pub fn parse_with_options(
    number: &str,
    default_region: Option<&str>,
    keep_raw_input: bool,
    check_region: bool,
) -> Result<PhoneNumber, NumberParseError> {
    let mut numobj = PhoneNumber::new();
    parse_into(
        number,
        default_region,
        keep_raw_input,
        check_region,
        &mut numobj,
    )?;
    Ok(numobj)
}

/// Returns `true` if `s` could possibly contain an extension matching `EXTN_PATTERNS_FOR_PARSING`.
///
/// Every ASCII branch of `EXTN_PATTERNS_FOR_PARSING` requires at least one of `; , # ~ x X i I`;
/// non-ASCII inputs conservatively return `true` to invoke the full Unicode matcher.
#[inline]
fn may_contain_extension(s: &str) -> bool {
    if !s.is_ascii() {
        return true;
    }
    s.bytes()
        .any(|b| matches!(b, b';' | b',' | b'#' | b'~' | b'x' | b'X' | b'i' | b'I'))
}

/// Parses a phone number string directly into an existing [`PhoneNumber`] instance in-place.
///
/// Mirrors `phonenumbers.parse(number, region=..., keep_raw_input=..., numobj=..., _check_region=...)`.
pub fn parse_into(
    number: &str,
    default_region: Option<&str>,
    keep_raw_input: bool,
    check_region: bool,
    numobj: &mut PhoneNumber,
) -> Result<(), NumberParseError> {
    // Python checks `len(number) > _MAX_INPUT_STRING_LENGTH` (Unicode scalar count).
    if number.len() > MAX_INPUT_STRING_LENGTH && number.chars().count() > MAX_INPUT_STRING_LENGTH {
        return Err(NumberParseError::too_long_to_parse());
    }

    let mut national_number = build_national_number_for_parsing(number)?;

    if !is_viable_phone_number(&national_number) {
        return Err(NumberParseError::not_a_phone_number());
    }

    if check_region && !check_region_for_parsing(&national_number, default_region) {
        return Err(NumberParseError::missing_or_invalid_default_region());
    }

    if keep_raw_input {
        numobj.raw_input = Some(number.to_owned());
    }

    if may_contain_extension(&national_number) {
        if let Some(ext) = maybe_strip_extension(national_number.to_mut()) {
            if !ext.is_empty() {
                numobj.extension = Some(ext);
            }
        }
    }

    let mut metadata = default_region.and_then(territory_by_region);
    let mut normalized_national_number = String::new();

    let country_code = extract_country_code_with_plus_retry(
        &national_number,
        metadata,
        &mut normalized_national_number,
        keep_raw_input,
        numobj,
    )?;

    if country_code != 0 {
        let number_region = region_code_for_country_code(u16::try_from(country_code).unwrap_or(0));
        if !default_region.is_some_and(|r| r.eq_ignore_ascii_case(number_region)) {
            metadata = get_metadata_for_region_or_calling_code(country_code, number_region);
        }
    } else {
        normalized_national_number = normalize_for_parsing(&national_number);
        if let Some(meta) = metadata {
            numobj.country_code = Some(i32::from(meta.country_code));
        } else if keep_raw_input {
            numobj.country_code_source = CountryCodeSource::Unspecified;
        }
    }

    if normalized_national_number.len() < MIN_LENGTH_FOR_NSN {
        return Err(NumberParseError::too_short_nsn());
    }

    if let Some(meta) = metadata {
        strip_national_prefix_if_valid_length(
            &mut normalized_national_number,
            meta,
            keep_raw_input,
            numobj,
        );
    }

    let len_nsn = normalized_national_number.len();
    if len_nsn < MIN_LENGTH_FOR_NSN {
        return Err(NumberParseError::too_short_nsn());
    }
    if len_nsn > MAX_LENGTH_FOR_NSN {
        return Err(NumberParseError::too_long_to_be_phone_number());
    }

    set_italian_leading_zeros_for_phone_number(&normalized_national_number, numobj);
    let parsed_nsn = normalized_national_number
        .parse::<u64>()
        .map_err(|_| NumberParseError::not_a_phone_number())?;
    numobj.national_number = Some(parsed_nsn);
    Ok(())
}

fn extract_country_code_with_plus_retry(
    national_number: &str,
    metadata: Option<&TerritoryMetadata>,
    normalized_national_number: &mut String,
    keep_raw_input: bool,
    numobj: &mut PhoneNumber,
) -> Result<i32, NumberParseError> {
    match maybe_extract_country_code(
        national_number,
        metadata,
        normalized_national_number,
        keep_raw_input,
        numobj,
    ) {
        Ok(cc) => Ok(cc),
        Err(err) if err.error_type_code() == NumberParseError::INVALID_COUNTRY_CODE => {
            if let Some(after_plus) = strip_leading_plus_chars(national_number) {
                normalized_national_number.clear();
                let retry_cc = maybe_extract_country_code(
                    after_plus,
                    metadata,
                    normalized_national_number,
                    keep_raw_input,
                    numobj,
                )?;
                if retry_cc == 0 {
                    return Err(NumberParseError::could_not_interpret_after_plus());
                }
                Ok(retry_cc)
            } else {
                Err(err)
            }
        }
        Err(err) => Err(err),
    }
}

/// Checks whether a national prefix matches before cloning the NSN, avoiding a heap allocation on
/// the common path where no trunk prefix is present (e.g. all E.164 international inputs).
fn strip_national_prefix_if_valid_length(
    normalized_national_number: &mut String,
    meta: &TerritoryMetadata,
    keep_raw_input: bool,
    numobj: &mut PhoneNumber,
) {
    let prefix_pat_id = meta.national_prefix_for_parsing_pattern_id;
    if normalized_national_number.is_empty() || prefix_pat_id == NO_PATTERN {
        return;
    }

    let Some(caps) = captures_prefix(prefix_pat_id, normalized_national_number) else {
        return;
    };

    let general_pat = meta.general_desc.pattern_id;
    let is_viable_original = is_full_match(general_pat, normalized_national_number);
    let num_groups = caps.group_len().saturating_sub(1);
    let transform_rule = meta.national_prefix_transform_rule.unwrap_or("");
    let last_group_present =
        num_groups > 0 && caps.group(num_groups, normalized_national_number).is_some();

    if transform_rule.is_empty() || !last_group_present {
        let match_end = caps.full_end();
        let stripped = &normalized_national_number[match_end..];
        if is_viable_original && !is_full_match(general_pat, stripped) {
            return;
        }
        let validation_result = test_number_length(stripped, meta);
        if matches!(
            validation_result,
            ValidationResult::TooShort
                | ValidationResult::IsPossibleLocalOnly
                | ValidationResult::InvalidLength
        ) {
            return;
        }
        if keep_raw_input && num_groups > 0 {
            if let Some(cc_val) = caps.group(1, normalized_national_number) {
                if !cc_val.is_empty() {
                    numobj.preferred_domestic_carrier_code = Some(cc_val.to_owned());
                }
            }
        }
        normalized_national_number.drain(..match_end);
    } else {
        let mut transformed = caps.expand_template(transform_rule, normalized_national_number);
        transformed.push_str(&normalized_national_number[caps.full_end()..]);
        if is_viable_original && !is_full_match(general_pat, &transformed) {
            return;
        }
        let validation_result = test_number_length(&transformed, meta);
        if matches!(
            validation_result,
            ValidationResult::TooShort
                | ValidationResult::IsPossibleLocalOnly
                | ValidationResult::InvalidLength
        ) {
            return;
        }
        if keep_raw_input && num_groups > 1 {
            if let Some(cc_val) = caps.group(1, normalized_national_number) {
                if !cc_val.is_empty() {
                    numobj.preferred_domestic_carrier_code = Some(cc_val.to_owned());
                }
            }
        }
        *normalized_national_number = transformed;
    }
}

/// Checks whether a phone number string is a possible number when dialled from `region_dialing_from`.
///
/// Mirrors `phonenumbers.is_possible_number_string(number, region_dialing_from)`.
pub fn is_possible_number_string(number: &str, region_dialing_from: &str) -> bool {
    parse(number, Some(region_dialing_from)).is_ok_and(|num| is_possible_number(&num))
}

/// Extracts a known ITU country calling code from the front of `full_number` (after any `+` or IDD
/// has already been stripped).
///
/// Appends the remaining digits to `national_number` and returns the extracted country code, or
/// returns `0` (leaving `national_number` unchanged) if no valid calling code matches.
pub fn extract_country_code(full_number: &str, national_number: &mut String) -> i32 {
    let Some((code, prefix_len)) = find_country_code_prefix(full_number) else {
        return 0;
    };
    national_number.push_str(&full_number[prefix_len..]);
    code
}

#[inline]
fn find_country_code_prefix(full_number: &str) -> Option<(i32, usize)> {
    let bytes = full_number.as_bytes();
    if bytes.is_empty() || bytes[0] == b'0' {
        return None;
    }
    let max_len = bytes.len().min(MAX_LENGTH_COUNTRY_CODE);
    let mut code = 0u16;
    for (idx, &b) in bytes.iter().enumerate().take(max_len) {
        if !b.is_ascii_digit() {
            break;
        }
        code = code * 10 + u16::from(b - b'0');
        if !territory_indices_by_country_code(code).is_empty() {
            return Some((i32::from(code), idx + 1));
        }
    }
    None
}

/// Attempts to extract a country calling code from `number` using `+`, region IDD, or a leading
/// default-region calling code.
///
/// Mirrors upstream `_maybe_extract_country_code`. Appends the remaining national digits into
/// `national_number` when a country code is extracted (returns `Ok(0)` and leaves `national_number`
/// empty when none is found).
pub fn maybe_extract_country_code(
    number: &str,
    default_region_metadata: Option<&TerritoryMetadata>,
    national_number: &mut String,
    keep_raw_input: bool,
    phone_number: &mut PhoneNumber,
) -> Result<i32, NumberParseError> {
    if number.is_empty() {
        return Ok(0);
    }

    let (country_code_source, mut full_number) =
        strip_i18n_prefix_and_normalize_with_meta(number, default_region_metadata);

    if keep_raw_input {
        phone_number.country_code_source = country_code_source;
    }

    if country_code_source != CountryCodeSource::FromDefaultCountry {
        if full_number.len() <= MIN_LENGTH_FOR_NSN {
            return Err(NumberParseError::too_short_after_idd());
        }
        if let Some((potential_country_code, prefix_len)) = find_country_code_prefix(&full_number) {
            phone_number.country_code = Some(potential_country_code);
            if national_number.is_empty() {
                full_number.drain(..prefix_len);
                *national_number = full_number;
            } else {
                national_number.push_str(&full_number[prefix_len..]);
            }
            return Ok(potential_country_code);
        }
        return Err(NumberParseError::country_code_not_recognised());
    }

    if let Some(meta) = default_region_metadata {
        let mut cc_buf = [0u8; 5];
        let cc_str = format_u16_stack(meta.country_code, &mut cc_buf);
        if let Some(after_cc) = full_number.strip_prefix(cc_str) {
            let mut potential_nsn = after_cc.to_owned();
            let _ = maybe_strip_national_prefix_and_carrier_code(&mut potential_nsn, meta, None);

            let orig_matches = is_full_match(meta.general_desc.pattern_id, &full_number);
            let stripped_matches = is_full_match(meta.general_desc.pattern_id, &potential_nsn);
            if (!orig_matches && stripped_matches)
                || test_number_length(&full_number, meta) == ValidationResult::TooLong
            {
                if keep_raw_input {
                    phone_number.country_code_source = CountryCodeSource::FromNumberWithoutPlusSign;
                }
                let cc = i32::from(meta.country_code);
                phone_number.country_code = Some(cc);
                if national_number.is_empty() {
                    *national_number = potential_nsn;
                } else {
                    national_number.push_str(&potential_nsn);
                }
                return Ok(cc);
            }
        }
    }

    phone_number.country_code = Some(0);
    Ok(0)
}

/// Strips any national (trunk) prefix and/or carrier code from `number` in-place according to
/// `metadata.national_prefix_for_parsing_pattern_id` and `metadata.national_prefix_transform_rule`.
///
/// Mirrors upstream `_maybe_strip_national_prefix_carrier_code`. Returns `true` if the prefix or
/// carrier code was stripped/transformed.
pub fn maybe_strip_national_prefix_and_carrier_code(
    number: &mut String,
    metadata: &TerritoryMetadata,
    carrier_code: Option<&mut String>,
) -> bool {
    let prefix_pat_id = metadata.national_prefix_for_parsing_pattern_id;
    if number.is_empty() || prefix_pat_id == NO_PATTERN {
        return false;
    }

    let Some(caps) = captures_prefix(prefix_pat_id, number) else {
        return false;
    };

    let general_pat = metadata.general_desc.pattern_id;
    let is_viable_original = is_full_match(general_pat, number);
    let num_groups = caps.group_len().saturating_sub(1);
    let transform_rule = metadata.national_prefix_transform_rule.unwrap_or("");
    let last_group_present = num_groups > 0 && caps.group(num_groups, number).is_some();

    if transform_rule.is_empty() || !last_group_present {
        let match_end = caps.full_end();
        let stripped = &number[match_end..];
        if is_viable_original && !is_full_match(general_pat, stripped) {
            return false;
        }
        if num_groups > 0 {
            if let (Some(cc_out), Some(cc_val)) = (carrier_code, caps.group(1, number)) {
                cc_out.clear();
                cc_out.push_str(cc_val);
            }
        }
        number.drain(..match_end);
        true
    } else {
        let mut transformed = caps.expand_template(transform_rule, number);
        transformed.push_str(&number[caps.full_end()..]);
        if is_viable_original && !is_full_match(general_pat, &transformed) {
            return false;
        }
        if num_groups > 1 {
            if let (Some(cc_out), Some(cc_val)) = (carrier_code, caps.group(1, number)) {
                cc_out.clear();
                cc_out.push_str(cc_val);
            }
        }
        *number = transformed;
        true
    }
}

/// Strips a leading `+` or region IDD prefix (using the cached metadata automaton) and normalizes.
fn strip_i18n_prefix_and_normalize_with_meta(
    number: &str,
    metadata: Option<&TerritoryMetadata>,
) -> (CountryCodeSource, String) {
    if number.is_empty() {
        return (CountryCodeSource::FromDefaultCountry, String::new());
    }

    if let Some(rest) = strip_leading_plus_chars(number) {
        return (
            CountryCodeSource::FromNumberWithPlusSign,
            normalize_for_parsing(rest),
        );
    }

    let mut normalized = normalize_for_parsing(number);
    if let Some(meta) = metadata {
        let idd_id = meta.international_prefix_pattern_id;
        if idd_id != NO_PATTERN {
            if let Some(end) = find_prefix_end(idd_id, &normalized) {
                if parse_prefix_as_idd_with_end(&mut normalized, end) {
                    return (CountryCodeSource::FromNumberWithIdd, normalized);
                }
            }
        }
    }

    (CountryCodeSource::FromDefaultCountry, normalized)
}

fn check_region_for_parsing(number: &str, default_region: Option<&str>) -> bool {
    if is_valid_region_code(default_region) {
        return true;
    }
    if number.is_empty() {
        return false;
    }
    strip_leading_plus_chars(number).is_some()
}

fn extract_phone_context(number: &str, index_of_phone_context: Option<usize>) -> Option<&str> {
    let idx = index_of_phone_context?;
    let start = idx + RFC3966_PHONE_CONTEXT.len();
    if start >= number.len() {
        return Some("");
    }
    let rest = &number[start..];
    match rest.find(';') {
        Some(end) => Some(&rest[..end]),
        None => Some(rest),
    }
}

fn is_phone_context_valid(phone_context: Option<&str>) -> bool {
    let Some(ctx) = phone_context else {
        return true;
    };
    if ctx.is_empty() {
        return false;
    }
    is_valid_rfc3966_global_number_digits(ctx) || is_valid_rfc3966_domainname(ctx)
}

fn build_national_number_for_parsing(number: &str) -> Result<Cow<'_, str>, NumberParseError> {
    let index_of_phone_context = number.find(RFC3966_PHONE_CONTEXT);
    let phone_context = extract_phone_context(number, index_of_phone_context);
    if !is_phone_context_valid(phone_context) {
        return Err(NumberParseError::invalid_phone_context());
    }

    if let (Some(ctx), Some(ctx_idx)) = (phone_context, index_of_phone_context) {
        let mut out = String::with_capacity(number.len());
        if ctx.starts_with(PLUS_SIGN) {
            out.push_str(ctx);
        }
        let start = number
            .find(RFC3966_PREFIX)
            .map_or(0, |pos| pos + RFC3966_PREFIX.len());
        if start <= ctx_idx {
            out.push_str(&number[start..ctx_idx]);
        }
        if let Some(isdn_idx) = out.find(RFC3966_ISDN_SUBADDRESS) {
            if isdn_idx > 0 {
                out.truncate(isdn_idx);
            }
        }
        return Ok(Cow::Owned(out));
    }

    let extracted = extract_possible_number(number);
    if let Some(isdn_idx) = extracted.find(RFC3966_ISDN_SUBADDRESS) {
        if isdn_idx > 0 {
            return Ok(Cow::Borrowed(&extracted[..isdn_idx]));
        }
    }
    Ok(Cow::Borrowed(extracted))
}

fn set_italian_leading_zeros_for_phone_number(national_number: &str, numobj: &mut PhoneNumber) {
    let bytes = national_number.as_bytes();
    if bytes.len() > 1 && bytes[0] == b'0' {
        numobj.italian_leading_zero = Some(true);
        let mut count = 1usize;
        while count < bytes.len() - 1 && bytes[count] == b'0' {
            count += 1;
        }
        if count != 1 {
            numobj.number_of_leading_zeros = Some(count as i32);
        }
    }
}

#[inline]
fn format_u16_stack(mut val: u16, buf: &mut [u8; 5]) -> &str {
    let mut i = buf.len();
    if val == 0 {
        i -= 1;
        buf[i] = b'0';
    } else {
        while val > 0 {
            i -= 1;
            buf[i] = b'0' + (val % 10) as u8;
            val /= 10;
        }
    }
    std::str::from_utf8(&buf[i..]).unwrap_or("")
}
