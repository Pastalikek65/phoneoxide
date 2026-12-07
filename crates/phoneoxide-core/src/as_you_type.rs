//! Incremental "as-you-type" phone number formatter mirroring `phonenumbers.AsYouTypeFormatter`
//! (`v9.0.45`).
//!
//! All regex checks use lazily-compiled linear-time `regex-automata::meta::Regex` automata,
//! and [`AsYouTypeFormatter::get_remembered_position`] returns exact Unicode scalar (`char`)
//! indices matching Python `str` indexing.

use std::fmt;
use std::sync::OnceLock;

use regex_automata::meta::Regex as MetaRegex;
use regex_automata::util::syntax;

use crate::consts::{self, PLUS_SIGN, REGION_CODE_FOR_NON_GEO_ENTITY, VALID_PUNCTUATION};
use crate::metadata::{self, IntlFormat, NumberFormat, TerritoryMetadata, NO_PATTERN};
use crate::parser;
use crate::regex_cache;

/// Character used to separate an extracted prefix (IDD, country code, or long NDD) from the NSN.
const SEPARATOR_BEFORE_NATIONAL_NUMBER: char = ' ';
/// Minimum accrued digits before attempting to choose a formatting pattern.
const MIN_LEADING_DIGITS_LENGTH: usize = 3;
/// Unicode punctuation space placeholder for not-yet-entered digits in a template.
const DIGIT_PLACEHOLDER: char = '\u{2008}';
/// Synthetic 15-digit string used to materialize formatting templates (`999999999999999`).
const LONGEST_PHONE_NUMBER: &str = "999999999999999";

/// Lazily compiled `_ELIGIBLE_FORMAT_PATTERN` using `$1`/`$d` syntax matching `metadata.rs`.
fn eligible_format_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        let pat = format!(
            r"\A(?u)[{VALID_PUNCTUATION}]*\$1[{VALID_PUNCTUATION}]*(?:\$\d[{VALID_PUNCTUATION}]*)*\z"
        );
        MetaRegex::builder()
            .syntax(syntax::Config::new().unicode(true))
            .build(&pat)
            .expect("static eligible_format regex must be valid")
    })
}

/// Lazily compiled `_NATIONAL_PREFIX_SEPARATORS_PATTERN` (`[- ]`).
fn national_prefix_separators_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        MetaRegex::builder()
            .syntax(syntax::Config::new().unicode(false))
            .build("[- ]")
            .expect("static national_prefix_separators regex must be valid")
    })
}

#[inline]
fn rule_has_first_group_only(rule: Option<&str>) -> bool {
    rule.is_none_or(consts::formatting_rule_has_first_group_only)
}

#[inline]
fn get_metadata_for_region(region_code: &str) -> Option<&'static TerritoryMetadata> {
    let cc = metadata::country_code_for_region(region_code);
    if cc == 0 {
        return None;
    }
    let main_country = metadata::region_code_for_country_code(cc);
    metadata::territory_by_region(main_country)
}

#[derive(Clone, Copy)]
struct CandidateFormat {
    fmt: &'static NumberFormat,
    format_str: &'static str,
}

/// Incremental phone number formatter mirroring `phonenumbers.AsYouTypeFormatter`.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct AsYouTypeFormatter {
    default_country: String,
    default_metadata: Option<&'static TerritoryMetadata>,
    current_metadata: Option<&'static TerritoryMetadata>,

    current_output: String,
    accrued_input: String,
    accrued_input_without_formatting: String,
    formatting_template: String,
    /// Byte offset inside `formatting_template` of the last replaced placeholder.
    last_match_position: usize,
    /// Pattern ID currently backing `formatting_template` (`NO_PATTERN` when unset).
    current_formatting_pattern_id: u16,
    prefix_before_national_number: String,
    should_add_space_after_national_prefix: bool,
    extracted_national_prefix: String,
    national_number: String,

    able_to_format: bool,
    input_has_formatting: bool,
    /// Remembered Unicode scalar (`char`) index in `accrued_input_without_formatting`.
    position_to_remember: usize,
    /// Remembered Unicode scalar (`char`) index in `accrued_input`.
    original_position: usize,
    is_complete_number: bool,
    is_expecting_country_calling_code: bool,
    possible_formats: Vec<CandidateFormat>,
}

impl fmt::Debug for CandidateFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CandidateFormat")
            .field("pattern_id", &self.fmt.pattern_id)
            .field("format_str", &self.format_str)
            .finish()
    }
}

impl AsYouTypeFormatter {
    /// Creates an [`AsYouTypeFormatter`] initialized for `region_code` (case-insensitive).
    ///
    /// Invalid or unknown region codes (such as `"ZZ"`) are accepted and will still format
    /// international numbers entered with a leading `'+'`.
    pub fn new(region_code: &str) -> Self {
        let default_country = region_code.to_ascii_uppercase();
        let default_metadata = get_metadata_for_region(&default_country);
        Self {
            default_country,
            default_metadata,
            current_metadata: default_metadata,
            current_output: String::new(),
            accrued_input: String::new(),
            accrued_input_without_formatting: String::new(),
            formatting_template: String::new(),
            last_match_position: 0,
            current_formatting_pattern_id: NO_PATTERN,
            prefix_before_national_number: String::new(),
            should_add_space_after_national_prefix: false,
            extracted_national_prefix: String::new(),
            national_number: String::new(),
            able_to_format: true,
            input_has_formatting: false,
            position_to_remember: 0,
            original_position: 0,
            is_complete_number: false,
            is_expecting_country_calling_code: false,
            possible_formats: Vec::new(),
        }
    }

    /// Resets the formatter state back to its initial region so it can be reused.
    pub fn clear(&mut self) {
        self.current_output.clear();
        self.accrued_input.clear();
        self.accrued_input_without_formatting.clear();
        self.formatting_template.clear();
        self.last_match_position = 0;
        self.current_formatting_pattern_id = NO_PATTERN;
        self.prefix_before_national_number.clear();
        self.should_add_space_after_national_prefix = false;
        self.extracted_national_prefix.clear();
        self.national_number.clear();
        self.able_to_format = true;
        self.input_has_formatting = false;
        self.position_to_remember = 0;
        self.original_position = 0;
        self.is_complete_number = false;
        self.is_expecting_country_calling_code = false;
        self.possible_formats.clear();
        self.current_metadata = self.default_metadata;
    }

    /// Appends `next_char` and returns the updated partially formatted phone number.
    pub fn input_digit(&mut self, next_char: char) -> String {
        self.input_digit_with_option(next_char, false)
    }

    /// Appends `next_char`, remembers its logical cursor position, and returns the updated
    /// partially formatted phone number.
    pub fn input_digit_and_remember_position(&mut self, next_char: char) -> String {
        self.input_digit_with_option(next_char, true)
    }

    /// Returns the current **Unicode scalar (`char`) index** in the latest formatted output
    /// corresponding to the character passed to [`Self::input_digit_and_remember_position`].
    pub fn get_remembered_position(&self) -> usize {
        if !self.able_to_format {
            return self.original_position;
        }
        let mut accrued_chars = self.accrued_input_without_formatting.chars();
        let mut current_accrued = accrued_chars.next();
        let mut accrued_idx = 0usize;
        let mut output_idx = 0usize;
        for out_ch in self.current_output.chars() {
            if accrued_idx >= self.position_to_remember {
                break;
            }
            if current_accrued == Some(out_ch) {
                accrued_idx += 1;
                current_accrued = accrued_chars.next();
            }
            output_idx += 1;
        }
        output_idx
    }

    fn input_digit_with_option(&mut self, next_char: char, remember_position: bool) -> String {
        self.accrued_input.push(next_char);
        if remember_position {
            self.original_position = self.accrued_input.chars().count();
        }

        let normalized_char = if self.is_digit_or_leading_plus_sign(next_char) {
            self.normalize_and_accrue_digits_and_plus_sign(next_char, remember_position)
        } else {
            self.able_to_format = false;
            self.input_has_formatting = true;
            next_char
        };

        if !self.able_to_format {
            self.current_output = self.handle_unable_to_format();
            return self.current_output.clone();
        }

        let len_input = self.accrued_input_without_formatting.chars().count();
        if len_input <= 2 {
            self.current_output = self.accrued_input.clone();
            return self.current_output.clone();
        }
        if len_input == 3 {
            if self.attempt_to_extract_idd() {
                self.is_expecting_country_calling_code = true;
            } else {
                self.extracted_national_prefix = self.remove_national_prefix_from_national_number();
                self.current_output = self.attempt_to_choose_formatting_pattern();
                return self.current_output.clone();
            }
        }

        if self.is_expecting_country_calling_code {
            if self.attempt_to_extract_country_calling_code() {
                self.is_expecting_country_calling_code = false;
            }
            self.current_output = format!(
                "{}{}",
                self.prefix_before_national_number, self.national_number
            );
            return self.current_output.clone();
        }

        self.current_output = self.format_with_active_patterns(normalized_char);
        self.current_output.clone()
    }

    fn handle_unable_to_format(&mut self) -> String {
        if self.input_has_formatting {
            return self.accrued_input.clone();
        }
        if self.attempt_to_extract_idd() {
            if self.attempt_to_extract_country_calling_code() {
                return self.attempt_to_choose_pattern_with_prefix_extracted();
            }
        } else if self.able_to_extract_longer_ndd() {
            self.prefix_before_national_number
                .push(SEPARATOR_BEFORE_NATIONAL_NUMBER);
            return self.attempt_to_choose_pattern_with_prefix_extracted();
        }
        self.accrued_input.clone()
    }

    fn format_with_active_patterns(&mut self, normalized_char: char) -> String {
        if self.possible_formats.is_empty() {
            return self.attempt_to_choose_formatting_pattern();
        }
        let temp_national_number = self.input_digit_helper(normalized_char);
        let formatted_number = self.attempt_to_format_accrued_digits();
        if !formatted_number.is_empty() {
            return formatted_number;
        }
        let leading = self.national_number.clone();
        self.narrow_down_possible_formats(&leading);
        if self.maybe_create_new_template() {
            return self.input_accrued_national_number();
        }
        if self.able_to_format {
            self.append_national_number(&temp_national_number)
        } else {
            self.accrued_input.clone()
        }
    }

    fn maybe_create_new_template(&mut self) -> bool {
        while let Some(&candidate) = self.possible_formats.first() {
            if self.current_formatting_pattern_id == candidate.fmt.pattern_id {
                return false;
            }
            if self.create_formatting_template(candidate) {
                self.current_formatting_pattern_id = candidate.fmt.pattern_id;
                self.should_add_space_after_national_prefix = candidate
                    .fmt
                    .national_prefix_formatting_rule
                    .is_some_and(|rule| national_prefix_separators_regex().is_match(rule));
                self.last_match_position = 0;
                return true;
            }
            self.possible_formats.remove(0);
        }
        self.able_to_format = false;
        false
    }

    fn get_available_formats(&mut self, leading_digits: &str) {
        let Some(meta) = self.current_metadata else {
            return;
        };
        let is_international_number =
            self.is_complete_number && self.extracted_national_prefix.is_empty();
        let use_intl = is_international_number && meta.has_intl_number_formats;

        for fmt in meta.number_formats {
            let format_str = if use_intl {
                match fmt.intl_format {
                    IntlFormat::Inherit => fmt.format,
                    IntlFormat::Custom(custom) => custom,
                    IntlFormat::Suppress => continue,
                }
            } else {
                fmt.format
            };

            if !self.extracted_national_prefix.is_empty()
                && rule_has_first_group_only(fmt.national_prefix_formatting_rule)
                && !fmt.national_prefix_optional_when_formatting
                && fmt.domestic_carrier_code_formatting_rule.is_none()
            {
                continue;
            }
            if self.extracted_national_prefix.is_empty()
                && !self.is_complete_number
                && !rule_has_first_group_only(fmt.national_prefix_formatting_rule)
                && !fmt.national_prefix_optional_when_formatting
            {
                continue;
            }

            if eligible_format_regex().is_match(format_str) {
                self.possible_formats
                    .push(CandidateFormat { fmt, format_str });
            }
        }
        self.narrow_down_possible_formats(leading_digits);
    }

    fn narrow_down_possible_formats(&mut self, leading_digits: &str) {
        let index_of_leading = leading_digits
            .len()
            .saturating_sub(MIN_LEADING_DIGITS_LENGTH);
        self.possible_formats.retain(|candidate| {
            let lds = candidate.fmt.leading_digits_patterns;
            if lds.is_empty() {
                return true;
            }
            let last_idx = index_of_leading.min(lds.len() - 1);
            regex_cache::is_prefix_match(lds[last_idx], leading_digits)
        });
    }

    fn create_formatting_template(&mut self, candidate: CandidateFormat) -> bool {
        let temp = self.get_formatting_template(candidate.fmt.pattern_id, candidate.format_str);
        if !temp.is_empty() {
            self.formatting_template = temp;
            return true;
        }
        false
    }

    fn get_formatting_template(&self, pattern_id: u16, number_format: &str) -> String {
        let Some(caps) = regex_cache::captures_prefix(pattern_id, LONGEST_PHONE_NUMBER) else {
            return String::new();
        };
        let matched_len = caps.full_end();
        if matched_len < self.national_number.len() {
            return String::new();
        }
        let template = caps.expand_template(number_format, LONGEST_PHONE_NUMBER);
        let mut out = String::with_capacity(template.len() * 2);
        for ch in template.chars() {
            if ch == '9' {
                out.push(DIGIT_PLACEHOLDER);
            } else {
                out.push(ch);
            }
        }
        out
    }

    fn attempt_to_choose_pattern_with_prefix_extracted(&mut self) -> String {
        self.able_to_format = true;
        self.is_expecting_country_calling_code = false;
        self.possible_formats.clear();
        self.last_match_position = 0;
        self.formatting_template.clear();
        self.current_formatting_pattern_id = NO_PATTERN;
        self.attempt_to_choose_formatting_pattern()
    }

    fn able_to_extract_longer_ndd(&mut self) -> bool {
        if !self.extracted_national_prefix.is_empty() {
            let mut restored = String::with_capacity(
                self.extracted_national_prefix.len() + self.national_number.len(),
            );
            restored.push_str(&self.extracted_national_prefix);
            restored.push_str(&self.national_number);
            self.national_number = restored;
            if let Some(idx) = self
                .prefix_before_national_number
                .rfind(&self.extracted_national_prefix)
            {
                self.prefix_before_national_number.truncate(idx);
            }
        }
        let new_prefix = self.remove_national_prefix_from_national_number();
        self.extracted_national_prefix != new_prefix
    }

    fn is_digit_or_leading_plus_sign(&self, next_char: char) -> bool {
        consts::unicode_digit(next_char).is_some()
            || (self.accrued_input.chars().count() == 1
                && (next_char == '+' || next_char == '\u{FF0B}'))
    }

    fn attempt_to_format_accrued_digits(&mut self) -> String {
        for i in 0..self.possible_formats.len() {
            let candidate = self.possible_formats[i];
            if let Some(formatted) = regex_cache::replace_full(
                candidate.fmt.pattern_id,
                &self.national_number,
                candidate.format_str,
            ) {
                self.should_add_space_after_national_prefix = candidate
                    .fmt
                    .national_prefix_formatting_rule
                    .is_some_and(|rule| national_prefix_separators_regex().is_match(rule));
                let full_output = self.append_national_number(&formatted);
                let digits_only = consts::normalize_diallable_chars_only(&full_output);
                if digits_only == self.accrued_input_without_formatting {
                    return full_output;
                }
            }
        }
        String::new()
    }

    fn append_national_number(&self, national_number: &str) -> String {
        if self.should_add_space_after_national_prefix
            && !self.prefix_before_national_number.is_empty()
            && !self
                .prefix_before_national_number
                .ends_with(SEPARATOR_BEFORE_NATIONAL_NUMBER)
        {
            format!(
                "{}{}{national_number}",
                self.prefix_before_national_number, SEPARATOR_BEFORE_NATIONAL_NUMBER
            )
        } else {
            format!("{}{national_number}", self.prefix_before_national_number)
        }
    }

    fn attempt_to_choose_formatting_pattern(&mut self) -> String {
        if self.national_number.len() >= MIN_LEADING_DIGITS_LENGTH {
            let leading = self.national_number.clone();
            self.get_available_formats(&leading);
            let formatted = self.attempt_to_format_accrued_digits();
            if !formatted.is_empty() {
                return formatted;
            }
            if self.maybe_create_new_template() {
                return self.input_accrued_national_number();
            }
            return self.accrued_input.clone();
        }
        self.append_national_number(&self.national_number)
    }

    fn input_accrued_national_number(&mut self) -> String {
        if self.national_number.is_empty() {
            return self.prefix_before_national_number.clone();
        }
        let digits: Vec<char> = self.national_number.chars().collect();
        let mut temp_national_number = String::new();
        for ch in digits {
            temp_national_number = self.input_digit_helper(ch);
        }
        if self.able_to_format {
            self.append_national_number(&temp_national_number)
        } else {
            self.accrued_input.clone()
        }
    }

    fn is_nanpa_number_with_national_prefix(&self) -> bool {
        let Some(meta) = self.current_metadata else {
            return false;
        };
        let bytes = self.national_number.as_bytes();
        meta.country_code == 1
            && bytes.len() >= 2
            && bytes[0] == b'1'
            && bytes[1] != b'0'
            && bytes[1] != b'1'
    }

    fn remove_national_prefix_from_national_number(&mut self) -> String {
        let mut start_of_national_number = 0usize;
        if self.is_nanpa_number_with_national_prefix() {
            start_of_national_number = 1;
            self.prefix_before_national_number.push('1');
            self.prefix_before_national_number
                .push(SEPARATOR_BEFORE_NATIONAL_NUMBER);
            self.is_complete_number = true;
        } else if let Some(meta) = self.current_metadata {
            if meta.national_prefix_for_parsing_pattern_id != NO_PATTERN {
                if let Some(end) = regex_cache::find_prefix_end(
                    meta.national_prefix_for_parsing_pattern_id,
                    &self.national_number,
                ) {
                    if end > 0 {
                        self.is_complete_number = true;
                        start_of_national_number = end;
                        self.prefix_before_national_number
                            .push_str(&self.national_number[..end]);
                    }
                }
            }
        }
        let national_prefix = self.national_number[..start_of_national_number].to_owned();
        self.national_number.drain(..start_of_national_number);
        national_prefix
    }

    fn attempt_to_extract_idd(&mut self) -> bool {
        let match_end = if self.accrued_input_without_formatting.starts_with(PLUS_SIGN) {
            Some(PLUS_SIGN.len_utf8())
        } else if let Some(meta) = self.current_metadata {
            if meta.international_prefix_pattern_id == NO_PATTERN {
                None
            } else {
                regex_cache::find_prefix_end(
                    meta.international_prefix_pattern_id,
                    &self.accrued_input_without_formatting,
                )
            }
        } else {
            None
        };

        let Some(start_of_ccc) = match_end else {
            return false;
        };
        self.is_complete_number = true;
        self.national_number = self.accrued_input_without_formatting[start_of_ccc..].to_owned();
        self.prefix_before_national_number =
            self.accrued_input_without_formatting[..start_of_ccc].to_owned();
        if !self.accrued_input_without_formatting.starts_with(PLUS_SIGN) {
            self.prefix_before_national_number
                .push(SEPARATOR_BEFORE_NATIONAL_NUMBER);
        }
        true
    }

    fn attempt_to_extract_country_calling_code(&mut self) -> bool {
        if self.national_number.is_empty() {
            return false;
        }
        let mut number_without_ccc = String::new();
        let country_code =
            parser::extract_country_code(&self.national_number, &mut number_without_ccc);
        if country_code == 0 {
            return false;
        }

        self.national_number = number_without_ccc;
        let cc_u16 = u16::try_from(country_code).unwrap_or(0);
        let new_region_code = metadata::region_code_for_country_code(cc_u16);
        if new_region_code == REGION_CODE_FOR_NON_GEO_ENTITY {
            self.current_metadata = metadata::non_geo_territory(cc_u16);
        } else if new_region_code != self.default_country {
            self.current_metadata = get_metadata_for_region(new_region_code);
        }

        let _ = fmt::write(
            &mut self.prefix_before_national_number,
            format_args!("{country_code}"),
        );
        self.prefix_before_national_number
            .push(SEPARATOR_BEFORE_NATIONAL_NUMBER);
        self.extracted_national_prefix.clear();
        true
    }

    fn normalize_and_accrue_digits_and_plus_sign(
        &mut self,
        next_char: char,
        remember_position: bool,
    ) -> char {
        let normalized_char = if next_char == PLUS_SIGN {
            self.accrued_input_without_formatting.push(next_char);
            next_char
        } else {
            let norm = consts::unicode_digit(next_char).map_or(next_char, |d| char::from(b'0' + d));
            self.accrued_input_without_formatting.push(norm);
            self.national_number.push(norm);
            norm
        };
        if remember_position {
            self.position_to_remember = self.accrued_input_without_formatting.chars().count();
        }
        normalized_char
    }

    fn input_digit_helper(&mut self, next_char: char) -> String {
        let tail = self
            .formatting_template
            .get(self.last_match_position..)
            .unwrap_or("");
        if tail.contains(DIGIT_PLACEHOLDER) {
            if let Some(first_pos) = self.formatting_template.find(DIGIT_PLACEHOLDER) {
                let mut buf = [0u8; 4];
                let replacement = next_char.encode_utf8(&mut buf);
                self.formatting_template.replace_range(
                    first_pos..first_pos + DIGIT_PLACEHOLDER.len_utf8(),
                    replacement,
                );
                self.last_match_position = first_pos;
                return self.formatting_template[..first_pos + replacement.len()].to_owned();
            }
        }
        if self.possible_formats.len() == 1 {
            self.able_to_format = false;
        }
        self.current_formatting_pattern_id = NO_PATTERN;
        self.accrued_input.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::AsYouTypeFormatter;

    fn trace(region: &str, input: &str, remember_at: Option<usize>) -> (Vec<String>, usize) {
        let mut f = AsYouTypeFormatter::new(region);
        let mut outputs = Vec::new();
        for (i, ch) in input.chars().enumerate() {
            let out = if remember_at == Some(i) {
                f.input_digit_and_remember_position(ch)
            } else {
                f.input_digit(ch)
            };
            outputs.push(out);
        }
        (outputs, f.get_remembered_position())
    }

    #[test]
    fn us_national_international_and_idd_match_upstream() {
        let (outs, pos) = trace("US", "6502530000", Some(4));
        assert_eq!(
            outs,
            vec![
                "6",
                "65",
                "650",
                "650-2",
                "650-25",
                "650-253",
                "650-2530",
                "(650) 253-00",
                "(650) 253-000",
                "(650) 253-0000",
            ]
        );
        assert_eq!(pos, 8);

        let (outs_plus, pos_plus) = trace("US", "+16502530000", Some(5));
        assert_eq!(
            outs_plus.last().map(String::as_str),
            Some("+1 650-253-0000")
        );
        assert_eq!(pos_plus, 8);

        let (outs_one, pos_one) = trace("US", "16502530000", Some(4));
        assert_eq!(
            outs_one.last().map(String::as_str),
            Some("1 (650) 253-0000")
        );
        assert_eq!(pos_one, 9);

        let (outs_idd, pos_idd) = trace("US", "011442079460000", Some(6));
        assert_eq!(
            outs_idd.last().map(String::as_str),
            Some("011 44 20 7946 0000")
        );
        assert_eq!(pos_idd, 9);
    }

    #[test]
    fn tr_de_zz_and_unicode_char_positions_match_upstream() {
        let (outs_tr, pos_tr) = trace("TR", "05321234567", Some(4));
        assert_eq!(outs_tr.last().map(String::as_str), Some("0532 123 45 67"));
        assert_eq!(pos_tr, 6);

        let (outs_de, pos_de) = trace("DE", "030123456", Some(3));
        assert_eq!(outs_de.last().map(String::as_str), Some("030 123456"));
        assert_eq!(pos_de, 5);

        let (outs_zz, pos_zz) = trace("ZZ", "+442079460000", Some(4));
        assert_eq!(outs_zz.last().map(String::as_str), Some("+44 20 7946 0000"));
        assert_eq!(pos_zz, 6);

        // Fullwidth digits normalize and return exact Unicode char index (not UTF-8 byte index).
        let (outs_fw, pos_fw) = trace(
            "US",
            "\u{FF16}\u{FF15}\u{FF10}\u{FF12}\u{FF15}\u{FF13}\u{FF10}\u{FF10}\u{FF10}\u{FF10}",
            Some(4),
        );
        assert_eq!(outs_fw.first().map(String::as_str), Some("\u{FF16}"));
        assert_eq!(outs_fw.last().map(String::as_str), Some("(650) 253-0000"));
        assert_eq!(pos_fw, 8);

        // Fullwidth '+' falls back to accrued input with exact Unicode char index (3, not byte 5).
        let (outs_fw_plus, pos_fw_plus) = trace("US", "\u{FF0B}16502530000", Some(2));
        assert_eq!(
            outs_fw_plus.last().map(String::as_str),
            Some("\u{FF0B}16502530000")
        );
        assert_eq!(pos_fw_plus, 3);
    }

    #[test]
    fn clear_resets_formatter_for_reuse() {
        let mut f = AsYouTypeFormatter::new("US");
        for ch in "+442079460000".chars() {
            let _ = f.input_digit(ch);
        }
        f.clear();
        let mut last = String::new();
        for ch in "6502530000".chars() {
            last = f.input_digit(ch);
        }
        assert_eq!(last, "(650) 253-0000");
    }
}
