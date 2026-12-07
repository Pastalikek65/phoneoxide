//! Free-form text phone number extractor mirroring `phonenumbers.PhoneNumberMatcher` (`v9.0.45`).
//!
//! All regular expressions use lazily-compiled linear-time `regex-automata::meta::Regex` automata
//! (zero backtracking, zero `unsafe`). Returned [`PhoneNumberMatch`] `.start`/`.end` offsets are
//! **Unicode scalar (`char`) indices** matching Python `str` semantics, never UTF-8 byte offsets.

use std::sync::{Arc, OnceLock};

use regex_automata::meta::{self, Regex as MetaRegex};
use regex_automata::nfa::thompson::WhichCaptures;
use regex_automata::util::syntax;
use regex_automata::{Anchored, Input};

use crate::consts::{
    self, CLOSING_PARENS, EXTN_PATTERNS_FOR_MATCHING, MAX_LENGTH_COUNTRY_CODE, MAX_LENGTH_FOR_NSN,
    OPENING_PARENS, PLUS_CHARS, VALID_PUNCTUATION,
};
use crate::formatter;
use crate::metadata::{self, NumberFormat};
use crate::parser;
use crate::regex_cache;
use crate::types::{
    CountryCodeSource, Leniency, MatchType, PhoneNumber, PhoneNumberFormat, PhoneNumberMatch,
};
use crate::validator;

/// Maximum length of a single digit-separated block (`MAX_LENGTH_FOR_NSN + MAX_LENGTH_COUNTRY_CODE`).
const DIGIT_BLOCK_LIMIT: usize = MAX_LENGTH_FOR_NSN + MAX_LENGTH_COUNTRY_CODE;

/// NFA size budget for the composite candidate finder regex (`_PATTERN`).
const MATCHER_NFA_SIZE_LIMIT: usize = 32 * 1024 * 1024;

/// Compact dense/one-pass DFA cap for lazily compiled matcher helper regexes (64 KiB).
const MATCHER_DFA_SIZE_LIMIT: usize = 64 * 1024;

/// Hybrid `LazyDFA` cache budget for small lazily compiled matcher helper regexes (64 KiB).
const MATCHER_HYBRID_CACHE_BYTES: usize = 64 * 1024;

/// Hybrid `LazyDFA` cache budget for the single composite candidate finder regex (`_PATTERN`).
/// Only allocated on demand when `PhoneNumberMatcher` is invoked; avoids `LazyDFA` thrashing on
/// long or adversarial 10 KB+ texts.
const CANDIDATE_HYBRID_CACHE_BYTES: usize = 2 * 1024 * 1024;

/// Default maximum retry budget matching upstream `PhoneNumberMatcher(..., max_tries=65535)`.
pub const DEFAULT_MAX_TRIES: usize = 65_535;

/// Default minimum candidate length matching upstream `PhoneNumberMatcher(..., min_candidate_length=1)`.
pub const DEFAULT_MIN_CANDIDATE_LENGTH: usize = 1;

fn compile_no_capture_regex(pattern: &str, unicode: bool) -> MetaRegex {
    MetaRegex::builder()
        .syntax(syntax::Config::new().unicode(unicode))
        .configure(
            meta::Config::new()
                .which_captures(WhichCaptures::Implicit)
                .dfa_size_limit(Some(MATCHER_DFA_SIZE_LIMIT))
                .onepass_size_limit(Some(MATCHER_DFA_SIZE_LIMIT))
                .hybrid_cache_capacity(MATCHER_HYBRID_CACHE_BYTES)
                .nfa_size_limit(Some(MATCHER_NFA_SIZE_LIMIT)),
        )
        .build(pattern)
        .expect("static matcher regex must be valid")
}

fn compile_capturing_regex(pattern: &str, unicode: bool) -> MetaRegex {
    MetaRegex::builder()
        .syntax(syntax::Config::new().unicode(unicode))
        .configure(
            meta::Config::new()
                .which_captures(WhichCaptures::All)
                .dfa_size_limit(Some(MATCHER_DFA_SIZE_LIMIT))
                .onepass_size_limit(Some(MATCHER_DFA_SIZE_LIMIT))
                .hybrid_cache_capacity(MATCHER_HYBRID_CACHE_BYTES),
        )
        .build(pattern)
        .expect("static matcher capturing regex must be valid")
}

/// Lazily compiled `_PATTERN` for locating candidate phone number spans in free-form text.
///
/// Direct port of `phonenumbermatcher._PATTERN` (`re.UNICODE | re.IGNORECASE`, zero backtracking).
fn candidate_pattern_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        let lead_class = format!("[{OPENING_PARENS}{PLUS_CHARS}]");
        let punctuation = format!("[{VALID_PUNCTUATION}]{{0,4}}");
        let digit_seq = format!(r"\d{{1,{DIGIT_BLOCK_LIMIT}}}");
        let pat = format!(
            r"(?iu)(?:{lead_class}{punctuation}){{0,2}}{digit_seq}(?:{punctuation}{digit_seq}){{0,{DIGIT_BLOCK_LIMIT}}}(?:{EXTN_PATTERNS_FOR_MATCHING})?"
        );
        MetaRegex::builder()
            .syntax(syntax::Config::new().unicode(true))
            .configure(
                meta::Config::new()
                    .which_captures(WhichCaptures::Implicit)
                    .dfa_size_limit(Some(MATCHER_DFA_SIZE_LIMIT))
                    .onepass_size_limit(Some(MATCHER_DFA_SIZE_LIMIT))
                    .hybrid_cache_capacity(CANDIDATE_HYBRID_CACHE_BYTES)
                    .nfa_size_limit(Some(MATCHER_NFA_SIZE_LIMIT)),
            )
            .build(&pat)
            .expect("static matcher candidate regex must be valid")
    })
}

/// Lazily compiled full-match `_MATCHING_BRACKETS` (`\A(?u)...\z`).
///
/// Ensures balanced bracket pairs (at most 3 interior pairs, optional leading open/close)
/// in guaranteed linear time.
fn matching_brackets_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        let non_parens = format!("[^{OPENING_PARENS}{CLOSING_PARENS}]");
        let pat = format!(
            r"\A(?u)(?:[{OPENING_PARENS}])?(?:{non_parens}+[{CLOSING_PARENS}])?{non_parens}+(?:[{OPENING_PARENS}]{non_parens}+[{CLOSING_PARENS}]){{0,3}}{non_parens}*\z"
        );
        compile_no_capture_regex(&pat, true)
    })
}

/// Lazily compiled `_PUB_PAGES` (`\d{1,5}-+\d{1,5}\s{0,4}\(\d{1,4}`).
fn pub_pages_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| compile_no_capture_regex(r"(?u)\d{1,5}-+\d{1,5}\s{0,4}\(\d{1,4}", true))
}

/// Lazily compiled `_SLASH_SEPARATED_DATES`.
fn slash_separated_dates_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        compile_no_capture_regex(
            r"(?u)(?:(?:[0-3]?\d/[01]?\d)|(?:[01]?\d/[0-3]?\d))/(?:[12]\d)?\d{2}",
            true,
        )
    })
}

/// Lazily compiled `_TIME_STAMPS` (`[12]\d{3}[-/]?[01]\d[-/]?[0-3]\d +[0-2]\d\z`).
fn time_stamps_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        compile_no_capture_regex(r"(?u)[12]\d{3}[-/]?[01]\d[-/]?[0-3]\d +[0-2]\d\z", true)
    })
}

/// Lazily compiled `_TIME_STAMPS_SUFFIX` (`:[0-5]\d`).
fn time_stamps_suffix_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| compile_no_capture_regex(r"(?u):[0-5]\d", true))
}

/// Lazily compiled `_UNWANTED_END_CHAR_PATTERN` (`(?u)(?:_|[^#\w])+\z`).
fn unwanted_end_char_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| compile_no_capture_regex(r"(?u)(?:_|[^#\w])+\z", true))
}

/// Lazily compiled `NON_DIGITS_PATTERN` (`(?u)\D+`) for exact-grouping digit splits.
fn non_digits_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| compile_no_capture_regex(r"(?u)\D+", true))
}

/// Lazily compiled `_INNER_MATCHES` (6 ordered patterns with capture group 1).
fn inner_match_regexes() -> &'static [MetaRegex; 6] {
    static RES: OnceLock<[MetaRegex; 6]> = OnceLock::new();
    RES.get_or_init(|| {
        [
            // Breaks on slash: "651-234-2345/332-445-1234"
            compile_capturing_regex(r"/+(.*)", true),
            // Keeps leading opening parenthesis: "(650) 223 3345 (754) 223 3321"
            compile_capturing_regex(r"(\([^(]*)", true),
            // Breaks on space-adjacent hyphen: "12345 - 332-445-1234"
            compile_capturing_regex(r"(?u)(?:\s-|-\s)\s*(.+)", true),
            // Breaks on wide hyphens without requiring spaces.
            compile_capturing_regex(r"(?u)[\u{2012}-\u{2015}\u{FF0D}]\s*(.+)", true),
            // Breaks on full stop: "12345. 332-445-1234"
            compile_capturing_regex(r"(?u)\.+\s*([^.]+)", true),
            // Breaks on whitespace: "3324451234 8002341234"
            compile_capturing_regex(r"(?u)\s+(\S+)", true),
        ]
    })
}

/// Returns `true` if `candidate` begins with a `_LEAD_CLASS` character (`(`, `[`, `（`, `［`, `+`, `＋`).
#[inline]
fn starts_with_lead_char(candidate: &str) -> bool {
    candidate
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '(' | '[' | '\u{FF08}' | '\u{FF3B}' | '+' | '\u{FF0B}'))
}

/// Returns `true` if `letter` is a Latin-script letter or combining diacritical mark,
/// matching upstream `PhoneNumberMatcher._is_latin_letter` (`v9.0.45` / Unicode 15.1).
///
/// Exact codepoint set across `BASIC_LATIN`, `LATIN_1_SUPPLEMENT`, `LATIN_EXTENDED_A`,
/// `LATIN_EXTENDED_B`, `COMBINING_DIACRITICAL_MARKS`, and `LATIN_EXTENDED_ADDITIONAL`
/// restricted to Unicode categories `L*` and `Mn` (821 codepoints, verified against Python 3.12).
#[inline]
pub const fn is_latin_letter(letter: char) -> bool {
    let cp = letter as u32;
    matches!(
        cp,
        0x0041..=0x005A
            | 0x0061..=0x007A
            | 0x00AA
            | 0x00B5
            | 0x00BA
            | 0x00C0..=0x00D6
            | 0x00D8..=0x00F6
            | 0x00F8..=0x024F
            | 0x0300..=0x036F
            | 0x1E00..=0x1EFF
    )
}

/// Returns `true` if `character` is `'%'` or a Unicode Currency Symbol (`Sc`),
/// matching upstream `PhoneNumberMatcher._is_invalid_punctuation_symbol` (64 codepoints,
/// verified against Python 3.12).
#[inline]
pub const fn is_invalid_punctuation_symbol(character: char) -> bool {
    let cp = character as u32;
    matches!(
        cp,
        0x0024..=0x0025
            | 0x00A2..=0x00A5
            | 0x058F
            | 0x060B
            | 0x07FE..=0x07FF
            | 0x09F2..=0x09F3
            | 0x09FB
            | 0x0AF1
            | 0x0BF9
            | 0x0E3F
            | 0x17DB
            | 0x20A0..=0x20C0
            | 0xA838
            | 0xFDFC
            | 0xFE69
            | 0xFF04
            | 0xFFE0..=0xFFE1
            | 0xFFE5..=0xFFE6
            | 0x1_1FDD..=0x1_1FE0
            | 0x1_E2FF
            | 0x1_ECB0
    )
}

/// Trims `candidate` at the start of the first match of `pattern`, matching `_trim_after_first_match`.
#[inline]
fn trim_after_first_match<'a>(pattern: &MetaRegex, candidate: &'a str) -> &'a str {
    pattern
        .find(candidate)
        .map_or(candidate, |m| &candidate[..m.start()])
}

/// Splits `text` on runs of Unicode non-digits (`(?u)\D+`), matching Python's `re.split`.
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

/// Checks `STRICT_GROUPING` constraint: formatted digit groups appear consecutively without splits.
fn all_number_groups_remain_grouped(
    num: &PhoneNumber,
    normalized_candidate: &str,
    formatted_number_groups: &[&str],
) -> bool {
    let mut from_index = 0usize;
    if num.country_code_source != CountryCodeSource::FromDefaultCountry {
        if let Some(cc) = num.country_code {
            let cc_str = cc.to_string();
            if let Some(idx) = normalized_candidate.find(&cc_str) {
                from_index = idx + cc_str.len();
            }
        }
    }

    for (ii, group) in formatted_number_groups.iter().enumerate() {
        let Some(rel) = normalized_candidate[from_index..].find(group) else {
            return false;
        };
        from_index += rel + group.len();
        if ii == 0 && from_index < normalized_candidate.len() {
            if let Some(cc_u16) = num.country_code.and_then(|c| u16::try_from(c).ok()) {
                let region = metadata::region_code_for_country_code(cc_u16);
                if formatter::ndd_prefix_for_region(Some(region), true).is_some()
                    && normalized_candidate[from_index..]
                        .chars()
                        .next()
                        .is_some_and(|c| consts::unicode_digit(c).is_some())
                {
                    let nsn = num.national_significant_number();
                    return normalized_candidate[from_index - group.len()..].starts_with(&nsn);
                }
            }
        }
    }

    let ext = num.extension.as_deref().unwrap_or("");
    normalized_candidate[from_index..].contains(ext)
}

/// Checks `EXACT_GROUPING` constraint: candidate digit groups exactly match formatted groups
/// (or contain the full NSN in a single block).
fn all_number_groups_are_exactly_present(
    num: &PhoneNumber,
    normalized_candidate: &str,
    formatted_number_groups: &[&str],
) -> bool {
    let mut candidate_groups = split_non_digits(normalized_candidate);
    while candidate_groups.len() > 1 && candidate_groups.last().is_some_and(|s| s.is_empty()) {
        candidate_groups.pop();
    }

    let mut candidate_idx: isize = if num.extension.is_some() {
        candidate_groups.len() as isize - 2
    } else {
        candidate_groups.len() as isize - 1
    };

    let nsn = num.national_significant_number();
    if candidate_groups.len() == 1
        || (candidate_idx >= 0 && candidate_groups[candidate_idx as usize].contains(&nsn))
    {
        return true;
    }

    let mut formatted_idx: isize = formatted_number_groups.len() as isize - 1;
    while formatted_idx > 0 && candidate_idx >= 0 {
        if candidate_groups[candidate_idx as usize]
            != formatted_number_groups[formatted_idx as usize]
        {
            return false;
        }
        formatted_idx -= 1;
        candidate_idx -= 1;
    }

    candidate_idx >= 0
        && !formatted_number_groups.is_empty()
        && candidate_groups[candidate_idx as usize].ends_with(formatted_number_groups[0])
}

fn check_with_standard_groups<F>(num: &PhoneNumber, normalized_candidate: &str, checker: &F) -> bool
where
    F: Fn(&PhoneNumber, &str, &[&str]) -> bool,
{
    let rfc3966 = formatter::format_number(num, PhoneNumberFormat::Rfc3966);
    let end_idx = rfc3966.find(';').unwrap_or(rfc3966.len());
    let start_idx = rfc3966.find('-').map_or(0, |i| i + 1);
    let groups: Vec<&str> = rfc3966[start_idx..end_idx].split('-').collect();
    checker(num, normalized_candidate, &groups)
}

fn check_with_pattern_groups<F>(
    num: &PhoneNumber,
    nsn: &str,
    normalized_candidate: &str,
    fmt: &NumberFormat,
    checker: &F,
) -> bool
where
    F: Fn(&PhoneNumber, &str, &[&str]) -> bool,
{
    let formatted = formatter::format_nsn_using_pattern(nsn, fmt, PhoneNumberFormat::Rfc3966, None);
    let groups: Vec<&str> = formatted.split('-').collect();
    checker(num, normalized_candidate, &groups)
}

/// Verifies digit grouping against standard RFC 3966 formatting rules and falls back to
/// `PhoneNumberAlternateFormats.xml` (`metadata::alt_formats_by_country_code`).
fn check_number_grouping_is_valid<F>(num: &PhoneNumber, candidate: &str, checker: F) -> bool
where
    F: Fn(&PhoneNumber, &str, &[&str]) -> bool,
{
    let normalized_candidate = consts::normalize_digits(candidate, true);
    if check_with_standard_groups(num, &normalized_candidate, &checker) {
        return true;
    }
    let Some(cc_u16) = num.country_code.and_then(|c| u16::try_from(c).ok()) else {
        return false;
    };
    let alternate_formats = metadata::alt_formats_by_country_code(cc_u16);
    if alternate_formats.is_empty() {
        return false;
    }
    let nsn = num.national_significant_number();
    for alt_fmt in alternate_formats {
        if let Some(&first_ld) = alt_fmt.leading_digits_patterns.first() {
            if !regex_cache::is_prefix_match(first_ld, &nsn) {
                continue;
            }
        }
        if check_with_pattern_groups(num, &nsn, &normalized_candidate, alt_fmt, &checker) {
            return true;
        }
    }
    false
}

/// Returns `true` if `candidate` contains more than one `'/'` within the national number body.
fn contains_more_than_one_slash_in_national_number(num: &PhoneNumber, candidate: &str) -> bool {
    let Some(first_slash) = candidate.find('/') else {
        return false;
    };
    let Some(rel_second) = candidate[first_slash + 1..].find('/') else {
        return false;
    };
    let second_slash = first_slash + 1 + rel_second;

    let candidate_has_country_code = matches!(
        num.country_code_source,
        CountryCodeSource::FromNumberWithPlusSign | CountryCodeSource::FromNumberWithoutPlusSign
    );
    if candidate_has_country_code {
        if let Some(cc) = num.country_code {
            if consts::normalize_digits_only(&candidate[..first_slash]) == cc.to_string() {
                return candidate[second_slash + 1..].contains('/');
            }
        }
    }
    true
}

/// Validates `'x'` / `'X'` characters in `candidate` (either carrier code `xx` preceding NSN or
/// single `x` preceding extension).
fn contains_only_valid_x_chars(num: &PhoneNumber, candidate: &str) -> bool {
    let mut iter = candidate.char_indices().peekable();
    while let Some((byte_idx, ch)) = iter.next() {
        let Some(&(next_byte_idx, next_ch)) = iter.peek() else {
            break;
        };
        if ch == 'x' || ch == 'X' {
            if next_ch == 'x' || next_ch == 'X' {
                iter.next();
                if validator::is_number_match_mixed(num, &candidate[next_byte_idx..])
                    != MatchType::NsnMatch
                {
                    return false;
                }
            } else {
                let digits_after = consts::normalize_digits_only(&candidate[byte_idx..]);
                if num.extension.as_deref() != Some(digits_after.as_str()) {
                    return false;
                }
            }
        }
    }
    true
}

/// Checks whether a nationally-formatted number includes its required national prefix.
fn is_national_prefix_present_if_required(num: &PhoneNumber) -> bool {
    if num.country_code_source != CountryCodeSource::FromDefaultCountry {
        return true;
    }
    let Some(cc_u16) = num.country_code.and_then(|c| u16::try_from(c).ok()) else {
        return true;
    };
    let region = metadata::region_code_for_country_code(cc_u16);
    let Some(meta) = metadata::territory_by_region(region) else {
        return true;
    };
    let nsn = num.national_significant_number();
    let Some(format_rule) =
        formatter::choose_formatting_pattern_for_number(meta.number_formats, &nsn)
    else {
        return true;
    };
    let Some(np_rule) = format_rule.national_prefix_formatting_rule else {
        return true;
    };
    if np_rule.is_empty() {
        return true;
    }
    if format_rule.national_prefix_optional_when_formatting {
        return true;
    }
    if consts::formatting_rule_has_first_group_only(np_rule) {
        return true;
    }
    let mut raw_digits = consts::normalize_digits_only(num.raw_input.as_deref().unwrap_or(""));
    parser::maybe_strip_national_prefix_and_carrier_code(&mut raw_digits, meta, None)
}

/// Verifies a parsed candidate against the requested [`Leniency`] level.
fn verify(leniency: Leniency, num: &PhoneNumber, candidate: &str) -> bool {
    match leniency {
        Leniency::Possible => validator::is_possible_number(num),
        Leniency::Valid => {
            validator::is_valid_number(num)
                && contains_only_valid_x_chars(num, candidate)
                && is_national_prefix_present_if_required(num)
        }
        Leniency::StrictGrouping => {
            validator::is_valid_number(num)
                && contains_only_valid_x_chars(num, candidate)
                && !contains_more_than_one_slash_in_national_number(num, candidate)
                && is_national_prefix_present_if_required(num)
                && check_number_grouping_is_valid(num, candidate, all_number_groups_remain_grouped)
        }
        Leniency::ExactGrouping => {
            validator::is_valid_number(num)
                && contains_only_valid_x_chars(num, candidate)
                && !contains_more_than_one_slash_in_national_number(num, candidate)
                && is_national_prefix_present_if_required(num)
                && check_number_grouping_is_valid(
                    num,
                    candidate,
                    all_number_groups_are_exactly_present,
                )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    NotReady,
    Ready,
    Done,
}

/// Stateful iterator that finds and extracts telephone numbers from free-form text,
/// mirroring `phonenumbers.PhoneNumberMatcher` (`v9.0.45`).
#[derive(Debug, Clone)]
pub struct PhoneNumberMatcher {
    text: Arc<str>,
    preferred_region: Option<String>,
    leniency: Leniency,
    max_tries: usize,
    min_candidate_length: usize,
    state: State,
    last_match: Option<PhoneNumberMatch>,
    /// Next UTF-8 byte offset inside `text` to resume searching.
    search_byte_index: usize,
    /// Monotonic UTF-8 byte -> Unicode scalar (`char`) cursor for O(N) amortized char offsets.
    cached_byte_offset: usize,
    cached_char_offset: usize,
}

impl PhoneNumberMatcher {
    /// Creates a new [`PhoneNumberMatcher`] over `text` for an optional default `region`.
    pub fn new(
        text: &str,
        region: Option<&str>,
        leniency: Leniency,
        max_tries: usize,
        min_candidate_length: usize,
    ) -> Self {
        Self {
            text: Arc::from(text),
            preferred_region: region.map(str::to_owned),
            leniency,
            max_tries,
            min_candidate_length,
            state: State::NotReady,
            last_match: None,
            search_byte_index: 0,
            cached_byte_offset: 0,
            cached_char_offset: 0,
        }
    }

    /// Returns `true` if another [`PhoneNumberMatch`] can be extracted from the remaining text.
    pub fn has_next(&mut self) -> bool {
        if self.state == State::NotReady {
            match self.find(self.search_byte_index) {
                None => {
                    self.last_match = None;
                    self.state = State::Done;
                }
                Some((found, end_byte)) => {
                    self.last_match = Some(found);
                    self.search_byte_index = end_byte;
                    self.state = State::Ready;
                }
            }
        }
        self.state == State::Ready
    }

    /// Returns the next [`PhoneNumberMatch`], or `None` when no more matches remain.
    pub fn next_match(&mut self) -> Option<PhoneNumberMatch> {
        if !self.has_next() {
            return None;
        }
        let result = self.last_match.take();
        self.state = State::NotReady;
        result
    }

    /// Converts a valid UTF-8 byte index inside `self.text` to a Unicode scalar (`char`) index.
    fn byte_to_char(&mut self, byte_idx: usize) -> usize {
        if self.text.is_ascii() {
            return byte_idx;
        }
        if byte_idx >= self.cached_byte_offset {
            let delta = self.text[self.cached_byte_offset..byte_idx].chars().count();
            self.cached_byte_offset = byte_idx;
            self.cached_char_offset += delta;
            self.cached_char_offset
        } else {
            let char_idx = self.text[..byte_idx].chars().count();
            self.cached_byte_offset = byte_idx;
            self.cached_char_offset = char_idx;
            char_idx
        }
    }

    fn find(&mut self, mut byte_index: usize) -> Option<(PhoneNumberMatch, usize)> {
        let text = Arc::clone(&self.text);
        let pattern = candidate_pattern_regex();

        while self.max_tries > 0 && byte_index <= text.len() {
            let m = pattern.find(Input::new(text.as_ref()).range(byte_index..))?;
            let start_byte = m.start();
            let raw_candidate = &text[start_byte..m.end()];
            let candidate = match consts::find_second_number_start(raw_candidate) {
                Some(pos) => &raw_candidate[..pos],
                None => raw_candidate,
            };
            let candidate_byte_len = candidate.len();
            if candidate_byte_len == 0 {
                // Defensive guard against zero-progress loops.
                if m.end() > byte_index {
                    byte_index = m.end();
                    continue;
                }
                break;
            }

            let candidate_char_len = if candidate.is_ascii() {
                candidate_byte_len
            } else {
                candidate.chars().count()
            };

            if candidate_char_len >= self.min_candidate_length {
                if let Some(found) = self.extract_match(&text, candidate, start_byte) {
                    return Some(found);
                }
                self.max_tries = self.max_tries.saturating_sub(1);
            }

            byte_index = start_byte + candidate_byte_len;
        }
        None
    }

    fn extract_match(
        &mut self,
        text: &str,
        candidate: &str,
        offset_bytes: usize,
    ) -> Option<(PhoneNumberMatch, usize)> {
        if slash_separated_dates_regex().is_match(candidate) {
            return None;
        }

        if time_stamps_regex().is_match(candidate) {
            let following_start = offset_bytes + candidate.len();
            if following_start < text.len()
                && time_stamps_suffix_regex()
                    .is_match(Input::new(&text[following_start..]).anchored(Anchored::Yes))
            {
                return None;
            }
        }

        if let Some(found) = self.parse_and_verify(text, candidate, offset_bytes) {
            return Some(found);
        }

        self.extract_inner_match(text, candidate, offset_bytes)
    }

    fn extract_inner_match(
        &mut self,
        text: &str,
        candidate: &str,
        offset_bytes: usize,
    ) -> Option<(PhoneNumberMatch, usize)> {
        let unwanted_re = unwanted_end_char_regex();
        for inner_re in inner_match_regexes() {
            let mut caps = inner_re.create_captures();
            let mut search_pos = 0usize;
            let mut is_first_match = true;
            while self.max_tries > 0 && search_pos <= candidate.len() {
                inner_re.captures(Input::new(candidate).range(search_pos..), &mut caps);
                let Some(whole) = caps.get_match() else {
                    break;
                };
                if is_first_match {
                    let prefix_group =
                        trim_after_first_match(unwanted_re, &candidate[..whole.start()]);
                    if let Some(found) = self.parse_and_verify(text, prefix_group, offset_bytes) {
                        return Some(found);
                    }
                    self.max_tries = self.max_tries.saturating_sub(1);
                    is_first_match = false;
                }
                if let Some(g1) = caps.get_group(1) {
                    let inner_group =
                        trim_after_first_match(unwanted_re, &candidate[g1.start..g1.end]);
                    if let Some(found) =
                        self.parse_and_verify(text, inner_group, offset_bytes + g1.start)
                    {
                        return Some(found);
                    }
                    self.max_tries = self.max_tries.saturating_sub(1);
                }
                if whole.end() <= search_pos {
                    break;
                }
                search_pos = whole.end();
            }
        }
        None
    }

    fn parse_and_verify(
        &mut self,
        text: &str,
        candidate: &str,
        offset_bytes: usize,
    ) -> Option<(PhoneNumberMatch, usize)> {
        if !matching_brackets_regex().is_match(candidate) || pub_pages_regex().is_match(candidate) {
            return None;
        }

        if self.leniency >= Leniency::Valid {
            if offset_bytes > 0 && !starts_with_lead_char(candidate) {
                if let Some(prev) = text[..offset_bytes].chars().next_back() {
                    if is_invalid_punctuation_symbol(prev) || is_latin_letter(prev) {
                        return None;
                    }
                }
            }
            let after_bytes = offset_bytes + candidate.len();
            if after_bytes < text.len() {
                if let Some(next) = text[after_bytes..].chars().next() {
                    if is_invalid_punctuation_symbol(next) || is_latin_letter(next) {
                        return None;
                    }
                }
            }
        }

        let mut numobj =
            parser::parse_with_options(candidate, self.preferred_region.as_deref(), true, true)
                .ok()?;

        if !verify(self.leniency, &numobj, candidate) {
            return None;
        }

        // Clear context fields kept only for verification, matching upstream lines 678-680.
        numobj.country_code_source = CountryCodeSource::Unspecified;
        numobj.raw_input = None;
        numobj.preferred_domestic_carrier_code = None;

        let start_char = self.byte_to_char(offset_bytes);
        let end_byte = offset_bytes + candidate.len();
        Some((
            PhoneNumberMatch::new(start_char, candidate.to_owned(), numobj),
            end_byte,
        ))
    }
}

impl Iterator for PhoneNumberMatcher {
    type Item = PhoneNumberMatch;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_match()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        is_invalid_punctuation_symbol, is_latin_letter, PhoneNumberMatcher, DEFAULT_MAX_TRIES,
        DEFAULT_MIN_CANDIDATE_LENGTH,
    };
    use crate::types::Leniency;

    fn find_all(
        text: &str,
        region: Option<&str>,
        leniency: Leniency,
    ) -> Vec<(usize, usize, String)> {
        PhoneNumberMatcher::new(
            text,
            region,
            leniency,
            DEFAULT_MAX_TRIES,
            DEFAULT_MIN_CANDIDATE_LENGTH,
        )
        .map(|m| (m.start, m.end, m.raw_string))
        .collect()
    }

    #[test]
    fn extracts_us_tr_de_jp_br_and_unicode_char_offsets() {
        let us = find_all(
            "Call me at +1 425 882-8080 or (650) 253-0000 today!",
            Some("US"),
            Leniency::Valid,
        );
        assert_eq!(
            us,
            vec![
                (11, 26, "+1 425 882-8080".to_owned()),
                (30, 44, "(650) 253-0000".to_owned()),
            ]
        );

        // Multi-byte UTF-8 Turkish text: char offsets must be 14..31 and 35..49 (NOT byte offsets 16..33).
        let tr = find_all(
            "Türkçe metin: +90 532 123 45 67 ve 0212 555 12 34.",
            Some("TR"),
            Leniency::Valid,
        );
        assert_eq!(
            tr,
            vec![
                (14, 31, "+90 532 123 45 67".to_owned()),
                (35, 49, "0212 555 12 34".to_owned()),
            ]
        );

        // Germany alternate grouping formats via PhoneNumberAlternateFormats.xml.
        let de = find_all(
            "Germany alt format: 030 1234 5678 and 030/123456",
            Some("DE"),
            Leniency::StrictGrouping,
        );
        assert_eq!(
            de,
            vec![
                (20, 33, "030 1234 5678".to_owned()),
                (38, 48, "030/123456".to_owned()),
            ]
        );

        // Japan + Brazil valid numbers.
        let jp = find_all("東京事務所: 03-3580-3311 です", Some("JP"), Leniency::Valid);
        assert_eq!(jp, vec![(7, 19, "03-3580-3311".to_owned())]);

        let br = find_all(
            "Brazil 0xx15 11 91234-5678 and (11) 2345-6789",
            Some("BR"),
            Leniency::Valid,
        );
        assert_eq!(br, vec![(31, 45, "(11) 2345-6789".to_owned())]);
    }

    #[test]
    fn rejects_dates_timestamps_pub_pages_currency_and_latin_neighbors() {
        assert_eq!(
            find_all(
                "Date 2026-12-07 14:30:00 and 12/07/2026 and p. 211-227 (2003)",
                Some("US"),
                Leniency::Valid,
            ),
            Vec::new()
        );

        assert_eq!(
            find_all(
                "Price $6502530000 or abc6502530000 or 6502530000%",
                Some("US"),
                Leniency::Valid,
            ),
            Vec::new()
        );

        assert!(is_latin_letter('A'));
        assert!(is_latin_letter('ü'));
        assert!(!is_latin_letter('5'));
        assert!(is_invalid_punctuation_symbol('$'));
        assert!(is_invalid_punctuation_symbol('%'));
        assert!(is_invalid_punctuation_symbol('€'));
        assert!(!is_invalid_punctuation_symbol('+'));
    }

    #[test]
    fn leniency_strict_vs_exact_grouping_and_possible() {
        let text = "Bad grouping 65 02 53 00 00 vs 650 2530000 vs 650 253 0000";
        let strict = find_all(text, Some("US"), Leniency::StrictGrouping);
        assert_eq!(
            strict,
            vec![
                (31, 42, "650 2530000".to_owned()),
                (46, 58, "650 253 0000".to_owned()),
            ]
        );

        let exact = find_all(text, Some("US"), Leniency::ExactGrouping);
        assert_eq!(exact, vec![(46, 58, "650 253 0000".to_owned())]);

        // Possible accepts local 7-digit US numbers that Valid rejects.
        let possible = find_all("Call 253-0000 now", Some("US"), Leniency::Possible);
        assert_eq!(possible, vec![(5, 13, "253-0000".to_owned())]);
        assert_eq!(
            find_all("Call 253-0000 now", Some("US"), Leniency::Valid),
            Vec::new()
        );
    }

    #[test]
    fn min_candidate_length_and_max_tries_and_has_next() {
        let mut matcher = PhoneNumberMatcher::new(
            "Short 650-253-0000 and +1 425 882-8080",
            Some("US"),
            Leniency::Valid,
            DEFAULT_MAX_TRIES,
            15,
        );
        assert!(matcher.has_next());
        let first = matcher.next_match().expect("only 15-char match");
        assert_eq!(first.raw_string, "+1 425 882-8080");
        assert!(!matcher.has_next());
        assert!(matcher.next_match().is_none());

        // Zero max_tries finds nothing.
        let zero = PhoneNumberMatcher::new("+1 650 253 0000", Some("US"), Leniency::Valid, 0, 1);
        assert_eq!(zero.count(), 0);
    }

    #[test]
    fn redos_bracket_and_digit_bomb_runs_in_linear_time() {
        let mut bomb = String::with_capacity(12_000);
        for _ in 0..2_000 {
            bomb.push_str("(1-");
        }
        bomb.push_str(" call +1 650 253 0000 end ");
        for _ in 0..2_000 {
            bomb.push_str(")9-");
        }
        let found = find_all(&bomb, Some("US"), Leniency::Valid);
        assert!(found.iter().any(|(_, _, s)| s == "+1 650 253 0000"));
    }
}
