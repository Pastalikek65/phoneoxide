//! Phone number formatting, carrier-code formatting, mobile dialling, and area-code/NDC
//! length calculation mirroring upstream `phonenumbers==9.0.45`.
//!
//! All regular expressions use strictly linear-time `regex-automata::meta::Regex` automata
//! (zero backtracking, zero `unsafe`).

use std::borrow::Cow;
use std::sync::OnceLock;

use regex_automata::meta::Regex as MetaRegex;
use regex_automata::{util::syntax, Anchored, Input};

use crate::consts::{
    country_mobile_token, is_country_without_national_prefix_with_area_codes,
    is_geo_mobile_country_without_mobile_area_codes, is_single_international_prefix,
    maybe_strip_extension, normalize_alpha_grouping_symbols, normalize_diallable_chars_only,
    normalize_digits_only, CC_STRING, DEFAULT_EXTN_PREFIX, FG_STRING, NANPA_COUNTRY_CODE,
    NP_STRING, PLUS_SIGN, REGION_CODE_FOR_NON_GEO_ENTITY, RFC3966_EXTN_PREFIX, RFC3966_PREFIX,
    VALID_PUNCTUATION,
};
use crate::metadata::{self, IntlFormat, NumberFormat, TerritoryMetadata};
use crate::parser;
use crate::regex_cache;
use crate::types::{
    CountryCodeSource, PhoneNumber, PhoneNumberFormat, PhoneNumberType, ValidationResult,
};
use crate::validator;

/// Lazily compiled `_SEPARATOR_PATTERN` (`(?u)[<VALID_PUNCTUATION>]+`) for RFC 3966 formatting.
fn separator_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        let pat = format!(r"(?u)[{VALID_PUNCTUATION}]+");
        MetaRegex::builder()
            .syntax(syntax::Config::new().unicode(true))
            .build(&pat)
            .expect("static RFC3966 separator regex must be valid")
    })
}

/// Lazily compiled `NON_DIGITS_PATTERN` (`(?u)\D+`) for NDC group splitting.
fn non_digits_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        MetaRegex::builder()
            .syntax(syntax::Config::new().unicode(true))
            .build(r"(?u)\D+")
            .expect("static non_digits regex must be valid")
    })
}

/// Returns `Some(cc_u16)` iff `country_code` is a valid known calling code (geo or non-geo).
#[inline]
fn valid_country_calling_code(country_code: Option<i32>) -> Option<u16> {
    let cc = u16::try_from(country_code?).ok()?;
    if metadata::territory_indices_by_country_code(cc).is_empty() {
        None
    } else {
        Some(cc)
    }
}

/// Prefixes `formatted_number` with `country_code` according to `num_format`.
///
/// Mirrors upstream `_prefix_number_with_country_calling_code`.
fn prefix_number_with_country_calling_code(
    country_code: i32,
    num_format: PhoneNumberFormat,
    formatted_number: &str,
) -> String {
    match num_format {
        PhoneNumberFormat::E164 => format!("{PLUS_SIGN}{country_code}{formatted_number}"),
        PhoneNumberFormat::International => {
            format!("{PLUS_SIGN}{country_code} {formatted_number}")
        }
        PhoneNumberFormat::Rfc3966 => {
            format!("{RFC3966_PREFIX}{PLUS_SIGN}{country_code}-{formatted_number}")
        }
        PhoneNumberFormat::National => formatted_number.to_owned(),
    }
}

/// Appends any non-empty extension on `num` using the format's or territory's extension prefix.
///
/// Mirrors upstream `_maybe_append_formatted_extension`.
fn maybe_append_formatted_extension(
    num: &PhoneNumber,
    metadata: &TerritoryMetadata,
    num_format: PhoneNumberFormat,
    mut number: String,
) -> String {
    if let Some(ref ext) = num.extension {
        if !ext.is_empty() {
            if num_format == PhoneNumberFormat::Rfc3966 {
                number.push_str(RFC3966_EXTN_PREFIX);
            } else if let Some(pref) = metadata.preferred_extn_prefix {
                number.push_str(pref);
            } else {
                number.push_str(DEFAULT_EXTN_PREFIX);
            }
            number.push_str(ext);
        }
    }
    number
}

/// Finds the byte index of the first capture-group reference (`$d` or `\d`, `d` in `0..=9`)
/// inside `format_rule`, skipping escaped `$$`.
fn find_first_group_ref(format_rule: &str) -> Option<usize> {
    let bytes = format_rule.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'$' {
            if bytes[i + 1] == b'$' {
                i += 2;
                continue;
            }
            if bytes[i + 1].is_ascii_digit() {
                return Some(i);
            }
        } else if bytes[i] == b'\\' && bytes[i + 1].is_ascii_digit() {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Replaces the first capture-group reference (`$d` / `\d`) in `format_rule` using `group_rule`,
/// expanding `$1` / `\1` in `group_rule` to that matched reference (preserving e.g. Argentina's
/// `$2 15-$3-$4` -> `0$2 15-$3-$4`), and optionally substituting `$CC` with `carrier_code`.
fn replace_first_group(format_rule: &str, group_rule: &str, carrier_code: Option<&str>) -> String {
    let Some(pos) = find_first_group_ref(format_rule) else {
        return format_rule.to_owned();
    };
    let first_group_ref = &format_rule[pos..pos + 2];

    let extra = carrier_code.map_or(0, str::len);
    let mut out = String::with_capacity(format_rule.len() + group_rule.len() + extra);
    out.push_str(&format_rule[..pos]);

    let bytes = group_rule.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && (bytes[i] == b'$' || bytes[i] == b'\\') && bytes[i + 1] == b'1' {
            out.push_str(first_group_ref);
            i += 2;
        } else if let Some(cc) = carrier_code {
            if group_rule[i..].starts_with(CC_STRING) {
                for ch in cc.chars() {
                    if ch == '$' {
                        out.push_str("$$");
                    } else {
                        out.push(ch);
                    }
                }
                i += CC_STRING.len();
            } else if let Some(ch) = group_rule[i..].chars().next() {
                out.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        } else if let Some(ch) = group_rule[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out.push_str(&format_rule[pos + 2..]);
    out
}

/// Applies RFC 3966 separator normalization to a formatted national number: strips leading
/// punctuation and replaces all remaining runs of [`VALID_PUNCTUATION`] with `'-'`.
fn format_rfc3966_separators(text: &str) -> String {
    let re = separator_regex();
    let trimmed = re
        .find(Input::new(text).anchored(Anchored::Yes))
        .map_or(text, |m| &text[m.end()..]);
    let mut out = String::with_capacity(trimmed.len());
    let mut last = 0;
    for m in re.find_iter(trimmed) {
        out.push_str(&trimmed[last..m.start()]);
        out.push('-');
        last = m.end();
    }
    out.push_str(&trimmed[last..]);
    out
}

/// Splits `text` on runs of Unicode non-digits (`(?u)\D+`), matching Python's
/// `re.split(NON_DIGITS_PATTERN, text)` including leading/trailing empty segments.
fn split_non_digits(text: &str) -> Vec<&str> {
    let mut groups = Vec::new();
    let mut last = 0;
    for m in non_digits_regex().find_iter(text) {
        groups.push(&text[last..m.start()]);
        last = m.end();
    }
    groups.push(&text[last..]);
    groups
}

/// Override behavior for `national_prefix_formatting_rule` in [`format_nsn_using_pattern_internal`].
#[derive(Clone, Copy)]
enum NpRuleOverride<'a> {
    UsePattern,
    None,
    Rule(&'a str),
}

/// Internal formatting helper supporting an optional override of
/// `national_prefix_formatting_rule` (used by [`format_by_pattern`]).
fn format_nsn_using_pattern_internal(
    national_number: &str,
    formatting_pattern: &NumberFormat,
    number_format: PhoneNumberFormat,
    carrier_code: Option<&str>,
    np_rule_override: NpRuleOverride<'_>,
) -> String {
    let base_format_rule = if number_format == PhoneNumberFormat::National {
        formatting_pattern.format
    } else {
        match formatting_pattern.intl_format {
            IntlFormat::Custom(intl) => intl,
            IntlFormat::Inherit | IntlFormat::Suppress => formatting_pattern.format,
        }
    };

    let non_empty_carrier = carrier_code.filter(|c| !c.is_empty());
    let cc_rule = formatting_pattern
        .domestic_carrier_code_formatting_rule
        .filter(|r| !r.is_empty());
    let np_rule = match np_rule_override {
        NpRuleOverride::UsePattern => formatting_pattern.national_prefix_formatting_rule,
        NpRuleOverride::None => None,
        NpRuleOverride::Rule(r) => Some(r),
    }
    .filter(|r| !r.is_empty());

    let effective_rule: Cow<'_, str> = if number_format == PhoneNumberFormat::National {
        if let (Some(cc), Some(rule)) = (non_empty_carrier, cc_rule) {
            Cow::Owned(replace_first_group(base_format_rule, rule, Some(cc)))
        } else if let Some(rule) = np_rule {
            Cow::Owned(replace_first_group(base_format_rule, rule, None))
        } else {
            Cow::Borrowed(base_format_rule)
        }
    } else {
        Cow::Borrowed(base_format_rule)
    };

    let mut formatted_national_number = regex_cache::replace_full(
        formatting_pattern.pattern_id,
        national_number,
        &effective_rule,
    )
    .unwrap_or_else(|| national_number.to_owned());

    if number_format == PhoneNumberFormat::Rfc3966 {
        formatted_national_number = format_rfc3966_separators(&formatted_national_number);
    }

    formatted_national_number
}

/// Chooses the first international-eligible [`NumberFormat`] (skipping [`IntlFormat::Suppress`])
/// matching `national_number`.
fn choose_intl_formatting_pattern_for_number<'a>(
    available_formats: &'a [NumberFormat],
    national_number: &str,
) -> Option<&'a NumberFormat> {
    for num_format in available_formats {
        if matches!(num_format.intl_format, IntlFormat::Suppress) {
            continue;
        }
        let ld_matches = num_format
            .leading_digits_patterns
            .last()
            .is_none_or(|&ld_id| regex_cache::is_prefix_match(ld_id, national_number));
        if ld_matches && regex_cache::is_full_match(num_format.pattern_id, national_number) {
            return Some(num_format);
        }
    }
    None
}

/// Chooses the matching national formatting rule for `num` from its main calling-code territory.
///
/// Mirrors upstream `_choose_formatting_pattern_for_numobj`.
fn choose_formatting_pattern_for_numobj(num: &PhoneNumber) -> Option<&'static NumberFormat> {
    let cc_u16 = valid_country_calling_code(num.country_code)?;
    let region_code = metadata::region_code_for_country_code(cc_u16);
    let meta = validator::get_metadata_for_region_or_calling_code(i32::from(cc_u16), region_code)?;
    let nsn = num.national_significant_number();
    choose_formatting_pattern_for_number(meta.number_formats, &nsn)
}

/// Checks whether `raw_input` starts with `national_prefix` and removing it leaves a valid
/// number for `region_code`.
///
/// Mirrors upstream `_raw_input_contains_national_prefix`.
fn raw_input_contains_national_prefix(
    raw_input: Option<&str>,
    national_prefix: &str,
    region_code: &str,
) -> bool {
    let Some(raw) = raw_input else {
        return false;
    };
    let nnn = normalize_digits_only(raw);
    if let Some(rest) = nnn.strip_prefix(national_prefix) {
        return parser::parse(rest, Some(region_code))
            .is_ok_and(|parsed| validator::is_valid_number(&parsed));
    }
    false
}

/// Formats `num` according to its [`CountryCodeSource`] without the final digit-preservation
/// fallback check.
///
/// Mirrors upstream `_format_original_allow_mods`.
fn format_original_allow_mods(
    num: &PhoneNumber,
    region_calling_from: &str,
    format_rule: Option<&NumberFormat>,
) -> String {
    match num.country_code_source {
        CountryCodeSource::FromNumberWithPlusSign => {
            format_number(num, PhoneNumberFormat::International)
        }
        CountryCodeSource::FromNumberWithIdd => {
            format_out_of_country_calling_number(num, region_calling_from)
        }
        CountryCodeSource::FromNumberWithoutPlusSign => {
            let intl = format_number(num, PhoneNumberFormat::International);
            let mut chars = intl.chars();
            let _ = chars.next();
            chars.as_str().to_owned()
        }
        CountryCodeSource::FromDefaultCountry | CountryCodeSource::Unspecified => {
            let region_code = valid_country_calling_code(num.country_code).map_or(
                metadata::UNKNOWN_REGION,
                metadata::region_code_for_country_code,
            );
            let national_prefix = ndd_prefix_for_region(Some(region_code), true);
            let national_format = format_number(num, PhoneNumberFormat::National);
            let Some(ref np) = national_prefix else {
                return national_format;
            };
            if np.is_empty() {
                return national_format;
            }
            if raw_input_contains_national_prefix(num.raw_input.as_deref(), np, region_code) {
                return national_format;
            }
            let Some(rule) = format_rule else {
                return national_format;
            };
            let Some(candidate_np_rule) = rule.national_prefix_formatting_rule else {
                return national_format;
            };
            let index_of_first_group = candidate_np_rule
                .find("$1")
                .or_else(|| candidate_np_rule.find("\\1"));
            let Some(first_group_idx) = index_of_first_group else {
                return national_format;
            };
            if first_group_idx == 0 {
                return national_format;
            }
            let prefix_digits = normalize_digits_only(&candidate_np_rule[..first_group_idx]);
            if prefix_digits.is_empty() {
                return national_format;
            }
            let mut new_format_rule = *rule;
            new_format_rule.national_prefix_formatting_rule = None;
            format_by_pattern(num, PhoneNumberFormat::National, &[new_format_rule])
        }
    }
}

/// Applies `formatting_pattern.national_prefix_formatting_rule` to an alpha-preserving
/// `num_raw_input` using the synthetic `(\d+)(.*)` -> `$1$2` rule from upstream
/// `format_out_of_country_keeping_alpha_chars`.
fn apply_alpha_national_prefix(num_raw_input: &str, formatting_pattern: &NumberFormat) -> String {
    let Some(np_rule) = formatting_pattern
        .national_prefix_formatting_rule
        .filter(|r| !r.is_empty())
    else {
        return num_raw_input.to_owned();
    };
    let bytes = num_raw_input.as_bytes();
    let Some(digit_start) = bytes.iter().position(u8::is_ascii_digit) else {
        return num_raw_input.to_owned();
    };
    let mut digit_end = digit_start;
    while digit_end < bytes.len() && bytes[digit_end].is_ascii_digit() {
        digit_end += 1;
    }
    let first_group = &num_raw_input[digit_start..digit_end];
    let rest = &num_raw_input[digit_end..];

    let mut out = String::with_capacity(num_raw_input.len() + np_rule.len());
    out.push_str(&num_raw_input[..digit_start]);

    let rule_bytes = np_rule.as_bytes();
    let mut i = 0;
    while i < rule_bytes.len() {
        if i + 1 < rule_bytes.len()
            && (rule_bytes[i] == b'$' || rule_bytes[i] == b'\\')
            && rule_bytes[i + 1] == b'1'
        {
            out.push_str(first_group);
            i += 2;
        } else if let Some(ch) = np_rule[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out.push_str(rest);
    out
}

/// Formats a [`PhoneNumber`] in the requested [`PhoneNumberFormat`] using default territory rules.
///
/// Mirrors `phonenumbers.format_number`.
pub fn format_number(num: &PhoneNumber, num_format: PhoneNumberFormat) -> String {
    if num.national_number == Some(0) {
        let raw_input = num.raw_input.as_deref().unwrap_or("");
        if !raw_input.is_empty()
            && num.country_code.is_some()
            && num.country_code_source == CountryCodeSource::FromDefaultCountry
            && num_format == PhoneNumberFormat::E164
        {
            return prefix_number_with_country_calling_code(
                num.country_code.unwrap_or(0),
                num_format,
                raw_input,
            );
        }
        if !raw_input.is_empty() || num.country_code.is_none() {
            return raw_input.to_owned();
        }
    }

    let nsn = num.national_significant_number();
    if num_format == PhoneNumberFormat::E164 {
        return prefix_number_with_country_calling_code(
            num.country_code.unwrap_or(0),
            num_format,
            &nsn,
        );
    }

    let Some(cc_u16) = valid_country_calling_code(num.country_code) else {
        return nsn;
    };
    let country_calling_code = i32::from(cc_u16);
    let region_code = metadata::region_code_for_country_code(cc_u16);
    let Some(meta) =
        validator::get_metadata_for_region_or_calling_code(country_calling_code, region_code)
    else {
        return nsn;
    };

    let formatted = format_nsn(&nsn, meta, num_format, None);
    let formatted = maybe_append_formatted_extension(num, meta, num_format, formatted);
    prefix_number_with_country_calling_code(country_calling_code, num_format, &formatted)
}

/// Formats a [`PhoneNumber`] using client-defined [`NumberFormat`] rules.
///
/// Mirrors `phonenumbers.format_by_pattern`.
pub fn format_by_pattern(
    num: &PhoneNumber,
    num_format: PhoneNumberFormat,
    user_defined_formats: &[NumberFormat],
) -> String {
    let nsn = num.national_significant_number();
    let Some(cc_u16) = valid_country_calling_code(num.country_code) else {
        return nsn;
    };
    let country_code = i32::from(cc_u16);
    let region_code = metadata::region_code_for_country_code(cc_u16);
    let Some(meta) = validator::get_metadata_for_region_or_calling_code(country_code, region_code)
    else {
        return nsn;
    };

    let formatted = if let Some(formatting_pattern) =
        choose_formatting_pattern_for_number(user_defined_formats, &nsn)
    {
        let expanded_np_rule: Option<String> = formatting_pattern
            .national_prefix_formatting_rule
            .filter(|r| !r.is_empty())
            .and_then(|rule| {
                let np = meta.national_prefix.filter(|p| !p.is_empty())?;
                Some(
                    rule.replace(NP_STRING, np)
                        .replace(FG_STRING, "$1")
                        .replace("\\1", "$1"),
                )
            });
        let np_override = expanded_np_rule
            .as_deref()
            .map_or(NpRuleOverride::None, NpRuleOverride::Rule);
        format_nsn_using_pattern_internal(&nsn, formatting_pattern, num_format, None, np_override)
    } else {
        nsn
    };

    let formatted = maybe_append_formatted_extension(num, meta, num_format, formatted);
    prefix_number_with_country_calling_code(country_code, num_format, &formatted)
}

/// Formats a [`PhoneNumber`] in national format for dialling with `carrier_code`.
///
/// Mirrors `phonenumbers.format_national_number_with_carrier_code`.
pub fn format_national_number_with_carrier_code(num: &PhoneNumber, carrier_code: &str) -> String {
    let nsn = num.national_significant_number();
    let Some(cc_u16) = valid_country_calling_code(num.country_code) else {
        return nsn;
    };
    let country_code = i32::from(cc_u16);
    let region_code = metadata::region_code_for_country_code(cc_u16);
    let Some(meta) = validator::get_metadata_for_region_or_calling_code(country_code, region_code)
    else {
        return nsn;
    };

    let formatted = format_nsn(&nsn, meta, PhoneNumberFormat::National, Some(carrier_code));
    let formatted =
        maybe_append_formatted_extension(num, meta, PhoneNumberFormat::National, formatted);
    prefix_number_with_country_calling_code(country_code, PhoneNumberFormat::National, &formatted)
}

/// Formats a [`PhoneNumber`] in national format using its `preferred_domestic_carrier_code`
/// if non-empty, falling back to `fallback_carrier_code`.
///
/// Mirrors `phonenumbers.format_national_number_with_preferred_carrier_code`.
pub fn format_national_number_with_preferred_carrier_code(
    num: &PhoneNumber,
    fallback_carrier_code: &str,
) -> String {
    let carrier_code = num
        .preferred_domestic_carrier_code
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_carrier_code);
    format_national_number_with_carrier_code(num, carrier_code)
}

/// Formats a [`PhoneNumber`] for dialling from a mobile device in `region_calling_from`.
///
/// Returns an empty string if the number cannot be dialled from `region_calling_from`.
/// Mirrors `phonenumbers.format_number_for_mobile_dialing`.
pub fn format_number_for_mobile_dialing(
    num: &PhoneNumber,
    region_calling_from: &str,
    with_formatting: bool,
) -> String {
    let Some(cc_u16) = valid_country_calling_code(num.country_code) else {
        return num.raw_input.clone().unwrap_or_default();
    };
    let country_calling_code = i32::from(cc_u16);

    let mut num_no_ext = num.clone();
    num_no_ext.extension = None;

    let region_code = metadata::region_code_for_country_code(cc_u16);
    let num_type = validator::number_type(&num_no_ext);
    let is_valid = num_type != PhoneNumberType::Unknown;

    let mut formatted_number = String::new();
    if region_calling_from == region_code {
        let is_fixed_line_or_mobile = matches!(
            num_type,
            PhoneNumberType::FixedLine
                | PhoneNumberType::Mobile
                | PhoneNumberType::FixedLineOrMobile
        );
        if region_code == "BR" && is_fixed_line_or_mobile {
            if num_no_ext
                .preferred_domestic_carrier_code
                .as_deref()
                .is_some_and(|c| !c.is_empty())
            {
                formatted_number =
                    format_national_number_with_preferred_carrier_code(&num_no_ext, "");
            }
        } else if country_calling_code == NANPA_COUNTRY_CODE {
            if let Some(meta) = metadata::territory_by_region(region_calling_from) {
                let nsn = num_no_ext.national_significant_number();
                if validator::can_be_internationally_dialled(&num_no_ext)
                    && validator::test_number_length(&nsn, meta) != ValidationResult::TooShort
                {
                    formatted_number = format_number(&num_no_ext, PhoneNumberFormat::International);
                } else {
                    formatted_number = format_number(&num_no_ext, PhoneNumberFormat::National);
                }
            }
        } else if (region_code == REGION_CODE_FOR_NON_GEO_ENTITY
            || (matches!(region_code, "MX" | "CL" | "UZ") && is_fixed_line_or_mobile))
            && validator::can_be_internationally_dialled(&num_no_ext)
        {
            formatted_number = format_number(&num_no_ext, PhoneNumberFormat::International);
        } else {
            formatted_number = format_number(&num_no_ext, PhoneNumberFormat::National);
        }
    } else if is_valid && validator::can_be_internationally_dialled(&num_no_ext) {
        return if with_formatting {
            format_number(&num_no_ext, PhoneNumberFormat::International)
        } else {
            format_number(&num_no_ext, PhoneNumberFormat::E164)
        };
    }

    if with_formatting {
        formatted_number
    } else {
        normalize_diallable_chars_only(&formatted_number)
    }
}

/// Formats a [`PhoneNumber`] for out-of-country dialling from `region_calling_from`.
///
/// Mirrors `phonenumbers.format_out_of_country_calling_number`.
pub fn format_out_of_country_calling_number(
    num: &PhoneNumber,
    region_calling_from: &str,
) -> String {
    if !validator::is_valid_region_code(Some(region_calling_from)) {
        return format_number(num, PhoneNumberFormat::International);
    }

    let nsn = num.national_significant_number();
    let Some(cc_u16) = valid_country_calling_code(num.country_code) else {
        return nsn;
    };
    let country_code = i32::from(cc_u16);

    if country_code == NANPA_COUNTRY_CODE {
        if validator::is_nanpa_country(Some(region_calling_from)) {
            return format!(
                "{country_code} {}",
                format_number(num, PhoneNumberFormat::National)
            );
        }
    } else if country_code == i32::from(metadata::country_code_for_region(region_calling_from)) {
        return format_number(num, PhoneNumberFormat::National);
    }

    let i18n_prefix_for_formatting =
        metadata::territory_by_region(region_calling_from).map_or("", |meta_from| {
            if let Some(pref) = meta_from.preferred_international_prefix {
                pref
            } else {
                metadata::pattern_str(meta_from.international_prefix_pattern_id)
                    .filter(|ip| is_single_international_prefix(ip))
                    .unwrap_or("")
            }
        });

    let region_code = metadata::region_code_for_country_code(cc_u16);
    let Some(meta_for_region) =
        validator::get_metadata_for_region_or_calling_code(country_code, region_code)
    else {
        return nsn;
    };

    let formatted_national = format_nsn(
        &nsn,
        meta_for_region,
        PhoneNumberFormat::International,
        None,
    );
    let formatted = maybe_append_formatted_extension(
        num,
        meta_for_region,
        PhoneNumberFormat::International,
        formatted_national,
    );

    if i18n_prefix_for_formatting.is_empty() {
        prefix_number_with_country_calling_code(
            country_code,
            PhoneNumberFormat::International,
            &formatted,
        )
    } else {
        format!("{i18n_prefix_for_formatting} {country_code} {formatted}")
    }
}

/// Formats a [`PhoneNumber`] in the style of its original raw input (`keep_raw_input = true`),
/// guaranteeing that no dialable digits are inserted, removed, or modified.
///
/// Mirrors `phonenumbers.format_in_original_format`.
pub fn format_in_original_format(num: &PhoneNumber, region_calling_from: &str) -> String {
    let format_rule = choose_formatting_pattern_for_numobj(num);
    if num.raw_input.is_some() && format_rule.is_none() {
        return num.raw_input.clone().unwrap_or_default();
    }
    if num.country_code_source == CountryCodeSource::Unspecified {
        return format_number(num, PhoneNumberFormat::National);
    }

    let formatted_number = format_original_allow_mods(num, region_calling_from, format_rule);
    if let Some(ref raw_input) = num.raw_input {
        if !raw_input.is_empty()
            && normalize_diallable_chars_only(&formatted_number)
                != normalize_diallable_chars_only(raw_input)
        {
            return raw_input.clone();
        }
    }
    formatted_number
}

/// Formats a [`PhoneNumber`] for out-of-country dialling while preserving vanity alphabetic
/// characters and grouping symbols captured in `raw_input`.
///
/// Mirrors `phonenumbers.format_out_of_country_keeping_alpha_chars`.
pub fn format_out_of_country_keeping_alpha_chars(
    num: &PhoneNumber,
    region_calling_from: &str,
) -> String {
    let Some(raw_input) = num.raw_input.as_deref().filter(|s| !s.is_empty()) else {
        return format_out_of_country_calling_number(num, region_calling_from);
    };
    let Some(cc_u16) = valid_country_calling_code(num.country_code) else {
        return raw_input.to_owned();
    };
    let country_code = i32::from(cc_u16);

    let mut num_raw_input = normalize_alpha_grouping_symbols(raw_input);
    let national_number = num.national_significant_number();
    if national_number.len() > 3 {
        if let Some(pos) = num_raw_input.find(&national_number[..3]) {
            num_raw_input.drain(..pos);
        }
    }

    let meta_from = metadata::territory_by_region(region_calling_from);
    if country_code == NANPA_COUNTRY_CODE {
        if validator::is_nanpa_country(Some(region_calling_from)) {
            return format!("{country_code} {num_raw_input}");
        }
    } else if let Some(from) = meta_from {
        if validator::is_valid_region_code(Some(region_calling_from))
            && country_code == i32::from(from.country_code)
        {
            let Some(formatting_pattern) =
                choose_formatting_pattern_for_number(from.number_formats, &national_number)
            else {
                return num_raw_input;
            };
            return apply_alpha_national_prefix(&num_raw_input, formatting_pattern);
        }
    }

    let i18n_prefix_for_formatting = meta_from.map_or("", |from| {
        metadata::pattern_str(from.international_prefix_pattern_id)
            .filter(|ip| is_single_international_prefix(ip))
            .or(from.preferred_international_prefix)
            .unwrap_or("")
    });

    let region_code = metadata::region_code_for_country_code(cc_u16);
    let Some(meta_for_region) =
        validator::get_metadata_for_region_or_calling_code(country_code, region_code)
    else {
        return num_raw_input;
    };

    let _ = maybe_strip_extension(&mut num_raw_input);
    let formatted = maybe_append_formatted_extension(
        num,
        meta_for_region,
        PhoneNumberFormat::International,
        num_raw_input,
    );

    if i18n_prefix_for_formatting.is_empty() {
        prefix_number_with_country_calling_code(
            country_code,
            PhoneNumberFormat::International,
            &formatted,
        )
    } else {
        format!("{i18n_prefix_for_formatting} {country_code} {formatted}")
    }
}

/// Chooses the first [`NumberFormat`] from `available_formats` whose last leading-digits pattern
/// (if any) matches a prefix of `national_number` and whose `pattern_id` matches the full string.
///
/// Mirrors upstream `_choose_formatting_pattern_for_number`.
pub fn choose_formatting_pattern_for_number<'a>(
    available_formats: &'a [NumberFormat],
    national_number: &str,
) -> Option<&'a NumberFormat> {
    for num_format in available_formats {
        let ld_matches = num_format
            .leading_digits_patterns
            .last()
            .is_none_or(|&ld_id| regex_cache::is_prefix_match(ld_id, national_number));
        if ld_matches && regex_cache::is_full_match(num_format.pattern_id, national_number) {
            return Some(num_format);
        }
    }
    None
}

/// Formats `national_number` using an explicit [`NumberFormat`], [`PhoneNumberFormat`], and
/// optional `carrier_code`.
///
/// Mirrors upstream `_format_nsn_using_pattern`.
pub fn format_nsn_using_pattern(
    national_number: &str,
    formatting_pattern: &NumberFormat,
    number_format: PhoneNumberFormat,
    carrier_code: Option<&str>,
) -> String {
    format_nsn_using_pattern_internal(
        national_number,
        formatting_pattern,
        number_format,
        carrier_code,
        NpRuleOverride::UsePattern,
    )
}

/// Formats a national significant number string `number` according to `metadata`,
/// `number_format`, and optional `carrier_code`.
///
/// Mirrors upstream `_format_nsn`.
pub fn format_nsn(
    number: &str,
    metadata: &TerritoryMetadata,
    number_format: PhoneNumberFormat,
    carrier_code: Option<&str>,
) -> String {
    let formatting_pattern =
        if metadata.has_intl_number_formats && number_format != PhoneNumberFormat::National {
            choose_intl_formatting_pattern_for_number(metadata.number_formats, number)
        } else {
            choose_formatting_pattern_for_number(metadata.number_formats, number)
        };

    match formatting_pattern {
        Some(pattern) => format_nsn_using_pattern(number, pattern, number_format, carrier_code),
        None => number.to_owned(),
    }
}

/// Returns the length of the geographical area code for `num`, or `0` if none applies.
///
/// Mirrors `phonenumbers.length_of_geographical_area_code`.
pub fn length_of_geographical_area_code(num: &PhoneNumber) -> usize {
    let Some(region_code) = validator::region_code_for_number(num) else {
        return 0;
    };
    let Some(meta) = metadata::territory_by_region(region_code) else {
        return 0;
    };

    let ntype = validator::number_type(num);
    let country_code = num.country_code.unwrap_or(0);

    if meta.national_prefix.is_none()
        && !num.has_italian_leading_zero()
        && !is_country_without_national_prefix_with_area_codes(country_code)
    {
        return 0;
    }

    if ntype == PhoneNumberType::Mobile
        && is_geo_mobile_country_without_mobile_area_codes(country_code)
    {
        return 0;
    }

    if !validator::is_number_type_geographical(ntype, country_code) {
        return 0;
    }

    length_of_national_destination_code(num)
}

/// Returns the length of the national destination code (NDC) for `num`, or `0` if none applies.
///
/// Mirrors `phonenumbers.length_of_national_destination_code`.
pub fn length_of_national_destination_code(num: &PhoneNumber) -> usize {
    let formatted = if num.extension.is_some() {
        let mut copy = num.clone();
        copy.extension = None;
        format_number(&copy, PhoneNumberFormat::International)
    } else {
        format_number(num, PhoneNumberFormat::International)
    };

    let groups = split_non_digits(&formatted);
    if groups.len() <= 3 {
        return 0;
    }

    if validator::number_type(num) == PhoneNumberType::Mobile
        && !country_mobile_token(num.country_code.unwrap_or(0)).is_empty()
    {
        return groups[2].chars().count() + groups[3].chars().count();
    }
    groups[2].chars().count()
}

/// Returns the national dialling prefix (NDD) for `region_code` (case-insensitive), optionally
/// stripping `'~'` pause markers when `strip_non_digits` is `true`.
///
/// Mirrors `phonenumbers.ndd_prefix_for_region`.
pub fn ndd_prefix_for_region(region_code: Option<&str>, strip_non_digits: bool) -> Option<String> {
    let code = region_code?;
    let meta = metadata::territory_by_region(code)?;
    let national_prefix = meta.national_prefix.filter(|p| !p.is_empty())?;
    if strip_non_digits {
        Some(national_prefix.replace('~', ""))
    } else {
        Some(national_prefix.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use crate::metadata::{self, IntlFormat, NumberFormat};
    use crate::parser::{parse, parse_with_options};
    use crate::types::{CountryCodeSource, PhoneNumber, PhoneNumberFormat};

    use super::{
        format_by_pattern, format_in_original_format, format_national_number_with_carrier_code,
        format_national_number_with_preferred_carrier_code, format_number,
        format_number_for_mobile_dialing, format_out_of_country_calling_number,
        format_out_of_country_keeping_alpha_chars, length_of_geographical_area_code,
        length_of_national_destination_code, ndd_prefix_for_region,
    };

    #[test]
    fn core_formats_match_upstream_v9_0_45() {
        let us = parse("+1 650 253 0000 ext. 123", None).unwrap();
        assert_eq!(format_number(&us, PhoneNumberFormat::E164), "+16502530000");
        assert_eq!(
            format_number(&us, PhoneNumberFormat::International),
            "+1 650-253-0000 ext. 123"
        );
        assert_eq!(
            format_number(&us, PhoneNumberFormat::National),
            "(650) 253-0000 ext. 123"
        );
        assert_eq!(
            format_number(&us, PhoneNumberFormat::Rfc3966),
            "tel:+1-650-253-0000;ext=123"
        );

        // Argentina mobile: $2 15-$3-$4 national prefix rule expands to 0$2 15-$3-$4.
        let ar_mob = parse("+54 9 11 2345 6789", None).unwrap();
        assert_eq!(
            format_number(&ar_mob, PhoneNumberFormat::National),
            "011 15-2345-6789"
        );
        assert_eq!(
            format_number(&ar_mob, PhoneNumberFormat::International),
            "+54 9 11 2345-6789"
        );
        assert_eq!(
            format_number(&ar_mob, PhoneNumberFormat::Rfc3966),
            "tel:+54-9-11-2345-6789"
        );
        assert_eq!(
            format_number(&ar_mob, PhoneNumberFormat::E164),
            "+5491123456789"
        );

        // Switzerland RFC3966 & preferred_extn_prefix for GB.
        let ch = parse("+41 44 668 18 00", None).unwrap();
        assert_eq!(
            format_number(&ch, PhoneNumberFormat::Rfc3966),
            "tel:+41-44-668-18-00"
        );
        let gb = parse("+44 20 7946 0000 ext. 42", None).unwrap();
        assert_eq!(
            format_number(&gb, PhoneNumberFormat::National),
            "020 7946 0000 x42"
        );
        assert_eq!(
            format_number(&gb, PhoneNumberFormat::Rfc3966),
            "tel:+44-20-7946-0000;ext=42"
        );

        // Invalid country calling code: E164 still formats, others return bare NSN.
        let invalid_cc = PhoneNumber {
            country_code: Some(999),
            national_number: Some(12345),
            ..PhoneNumber::default()
        };
        assert_eq!(
            format_number(&invalid_cc, PhoneNumberFormat::E164),
            "+99912345"
        );
        assert_eq!(
            format_number(&invalid_cc, PhoneNumberFormat::International),
            "12345"
        );
        assert_eq!(
            format_number(&invalid_cc, PhoneNumberFormat::Rfc3966),
            "12345"
        );

        // Unparseable national_number == 0 with raw_input and default country.
        let raw_zero = PhoneNumber {
            country_code: Some(1),
            national_number: Some(0),
            raw_input: Some("abc".to_owned()),
            country_code_source: CountryCodeSource::FromDefaultCountry,
            ..PhoneNumber::default()
        };
        assert_eq!(format_number(&raw_zero, PhoneNumberFormat::E164), "+1abc");
        assert_eq!(format_number(&raw_zero, PhoneNumberFormat::National), "abc");

        // US 7-digit local number has intlFormat=NA suppressed in international format.
        let us_local = PhoneNumber {
            country_code: Some(1),
            national_number: Some(2_530_000),
            ..PhoneNumber::default()
        };
        assert_eq!(
            format_number(&us_local, PhoneNumberFormat::National),
            "253-0000"
        );
        assert_eq!(
            format_number(&us_local, PhoneNumberFormat::International),
            "+1 2530000"
        );
        assert_eq!(
            format_number(&us_local, PhoneNumberFormat::Rfc3966),
            "tel:+1-2530000"
        );
    }

    #[test]
    fn carrier_code_and_format_by_pattern_match_upstream() {
        let br = parse("+55 11 98765-4321", None).unwrap();
        assert_eq!(
            format_national_number_with_carrier_code(&br, "15"),
            "0 15 (11) 98765-4321"
        );
        assert_eq!(
            format_national_number_with_carrier_code(&br, ""),
            "(11) 98765-4321"
        );

        let br_pref = parse_with_options("015 11 98765-4321", Some("BR"), true, true).unwrap();
        assert_eq!(
            format_national_number_with_preferred_carrier_code(&br_pref, "99"),
            "0 15 (11) 98765-4321"
        );
        assert_eq!(
            format_national_number_with_preferred_carrier_code(&br, "99"),
            "0 99 (11) 98765-4321"
        );

        let us = parse("+1 650 253 0000", None).unwrap();
        let us_meta = metadata::territory_by_region("US").unwrap();
        let pat_id = us_meta.number_formats[2].pattern_id;
        let custom = NumberFormat {
            pattern_id: pat_id,
            format: "($1) $2 $3",
            intl_format: IntlFormat::Inherit,
            leading_digits_patterns: &[],
            national_prefix_formatting_rule: Some("$NP ($FG)"),
            national_prefix_optional_when_formatting: false,
            domestic_carrier_code_formatting_rule: None,
        };
        assert_eq!(
            format_by_pattern(&us, PhoneNumberFormat::National, &[custom]),
            "(1 (650)) 253 0000"
        );
        assert_eq!(
            format_by_pattern(&us, PhoneNumberFormat::International, &[custom]),
            "+1 (650) 253 0000"
        );
        assert_eq!(
            format_by_pattern(&us, PhoneNumberFormat::Rfc3966, &[custom]),
            "tel:+1-650-253-0000"
        );
        assert_eq!(
            format_by_pattern(&us, PhoneNumberFormat::E164, &[custom]),
            "+1(650) 253 0000"
        );
    }

    #[test]
    fn out_of_country_and_alpha_and_mobile_match_upstream() {
        let us = parse("+1 650 253 0000", None).unwrap();
        assert_eq!(
            format_out_of_country_calling_number(&us, "US"),
            "1 (650) 253-0000"
        );
        assert_eq!(
            format_out_of_country_calling_number(&us, "CA"),
            "1 (650) 253-0000"
        );
        assert_eq!(
            format_out_of_country_calling_number(&us, "GB"),
            "00 1 650-253-0000"
        );
        assert_eq!(
            format_out_of_country_calling_number(&us, "RU"),
            "8~10 1 650-253-0000"
        );
        assert_eq!(
            format_out_of_country_calling_number(&us, "KR"),
            "+1 650-253-0000"
        );
        assert_eq!(
            format_out_of_country_calling_number(&us, "ZZ"),
            "+1 650-253-0000"
        );

        let ru = parse("+7 495 123 4567", None).unwrap();
        assert_eq!(
            format_out_of_country_calling_number(&ru, "KZ"),
            "8 (495) 123-45-67"
        );

        let us_alpha = parse_with_options("1-800-GOOG-411", Some("US"), true, true).unwrap();
        assert_eq!(
            format_out_of_country_keeping_alpha_chars(&us_alpha, "US"),
            "1 800-GOOG-411"
        );
        assert_eq!(
            format_out_of_country_keeping_alpha_chars(&us_alpha, "GB"),
            "00 1 800-GOOG-411"
        );
        assert_eq!(
            format_out_of_country_keeping_alpha_chars(&us_alpha, "RU"),
            "810 1 800-GOOG-411"
        );
        assert_eq!(
            format_out_of_country_keeping_alpha_chars(&us_alpha, "KR"),
            "+1 800-GOOG-411"
        );

        let us_alpha_ext =
            parse_with_options("1-800-GOOG-411 ext 123", Some("US"), true, true).unwrap();
        assert_eq!(
            format_out_of_country_keeping_alpha_chars(&us_alpha_ext, "GB"),
            "00 1 800-GOOG-411 ext. 123"
        );

        let us_ext = parse("+1 650 253 0000 ext. 123", None).unwrap();
        assert_eq!(
            format_number_for_mobile_dialing(&us_ext, "US", true),
            "+1 650-253-0000"
        );
        assert_eq!(
            format_number_for_mobile_dialing(&us_ext, "US", false),
            "+16502530000"
        );
        let us_short = parse("+1 911", None).unwrap();
        assert_eq!(
            format_number_for_mobile_dialing(&us_short, "US", true),
            "911"
        );
        let br = parse("+55 11 98765-4321", None).unwrap();
        assert_eq!(format_number_for_mobile_dialing(&br, "BR", true), "");
        let mx = parse("+52 55 1234 5678", None).unwrap();
        assert_eq!(
            format_number_for_mobile_dialing(&mx, "MX", true),
            "+52 55 1234 5678"
        );
    }

    #[test]
    fn original_format_and_area_code_ndc_ndd_match_upstream() {
        let cases = [
            ("+1 650 253 0000", "US", "US", "+1 650-253-0000"),
            ("011 44 20 7946 0000", "US", "US", "011 44 20 7946 0000"),
            ("1 650 253 0000", "US", "US", "1 650-253-0000"),
            ("650 253 0000", "US", "US", "(650) 253-0000"),
            ("20 7946 0000", "GB", "GB", "20 7946 0000"),
            ("020 7946 0000", "GB", "GB", "020 7946 0000"),
            ("+44 (0) 20 7946 0000", "GB", "GB", "+44 (0) 20 7946 0000"),
            ("011 15 2345 6789", "AR", "AR", "011 15-2345-6789"),
            ("8 10 1 650 253 0000", "RU", "RU", "8~10 1 650-253-0000"),
            ("03-3224-9900", "JP", "JP", "03-3224-9900"),
            ("3-3224-9900", "JP", "JP", "3-3224-9900"),
            ("0777123", "JP", "JP", "0777123"),
            ("1-800-GOOG-411", "US", "US", "1-800-GOOG-411"),
            (
                "\u{FF16}\u{FF15}\u{FF10}-\u{FF12}\u{FF15}\u{FF13}-\u{FF10}\u{FF10}\u{FF10}\u{FF10}",
                "US",
                "US",
                "\u{FF16}\u{FF15}\u{FF10}-\u{FF12}\u{FF15}\u{FF13}-\u{FF10}\u{FF10}\u{FF10}\u{FF10}",
            ),
        ];
        for (raw, parse_reg, call_reg, expected) in cases {
            let parsed = parse_with_options(raw, Some(parse_reg), true, true).unwrap();
            assert_eq!(
                format_in_original_format(&parsed, call_reg),
                expected,
                "raw={raw:?} parse_reg={parse_reg} call_reg={call_reg}"
            );
        }

        // Area code & NDC lengths
        let len_cases = [
            ("+1 650 253 0000", 3, 3),
            ("+1 800 253 0000", 0, 3),
            ("+44 20 7946 0000", 2, 2),
            ("+44 7911 123456", 0, 4),
            ("+39 02 3661 8300", 2, 2),
            ("+39 345 678 9012", 0, 3),
            ("+54 9 11 2345 6789", 3, 3),
            ("+54 11 2345 6789", 2, 2),
            ("+86 10 1234 5678", 2, 2),
            ("+86 138 0013 8000", 0, 3),
            ("+52 55 1234 5678", 2, 2),
            ("+65 6521 8000", 0, 4),
            ("+800 1234 5678", 0, 4),
            ("+1 650 253 0000 ext. 123", 3, 3),
        ];
        for (input, expected_geo, expected_ndc) in len_cases {
            let n = parse(input, None).unwrap();
            assert_eq!(
                length_of_geographical_area_code(&n),
                expected_geo,
                "{input}"
            );
            assert_eq!(
                length_of_national_destination_code(&n),
                expected_ndc,
                "{input}"
            );
        }

        // NDD prefix
        assert_eq!(
            ndd_prefix_for_region(Some("US"), false).as_deref(),
            Some("1")
        );
        assert_eq!(
            ndd_prefix_for_region(Some("us"), true).as_deref(),
            Some("1")
        );
        assert_eq!(
            ndd_prefix_for_region(Some("GB"), false).as_deref(),
            Some("0")
        );
        assert_eq!(ndd_prefix_for_region(Some("IT"), false), None);
        assert_eq!(ndd_prefix_for_region(Some("001"), false), None);
        assert_eq!(ndd_prefix_for_region(None, false), None);
    }
}
