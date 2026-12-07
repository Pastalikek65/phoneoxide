//! Upstream `libphonenumber` v9.0.45 constants, O(N) Unicode digit/alpha normalization,
//! and lazily-compiled linear-time (`regex-automata`) parser regexes.

use std::sync::OnceLock;

use regex_automata::meta::{self, Regex as MetaRegex};
use regex_automata::{util::syntax, Anchored, Input};

use crate::types::CountryCodeSource;

/// Region code representing an unknown or invalid region.
pub const UNKNOWN_REGION: &str = "ZZ";
/// Region code representing non-geographical entities (e.g. `+800`, `+888`).
pub const REGION_CODE_FOR_NON_GEO_ENTITY: &str = "001";
/// Minimum length of a national significant number.
pub const MIN_LENGTH_FOR_NSN: usize = 2;
/// Maximum length of a national significant number (ITU is 15; Germany has up to 17).
pub const MAX_LENGTH_FOR_NSN: usize = 17;
/// Maximum length of a country calling code.
pub const MAX_LENGTH_COUNTRY_CODE: usize = 3;
/// Maximum raw input length accepted by `parse` (chars/codepoints).
pub const MAX_INPUT_STRING_LENGTH: usize = 250;
/// Country calling code shared by NANPA regions.
pub const NANPA_COUNTRY_CODE: i32 = 1;

/// ASCII plus sign signifying an international number.
pub const PLUS_SIGN: char = '+';
/// Accepted leading plus characters (ASCII `+` and fullwidth `＋`).
pub const PLUS_CHARS: &str = "+\u{FF0B}";
/// ASCII star sign allowed in some service/short numbers.
pub const STAR_SIGN: char = '*';

/// RFC 3966 URI prefix (`tel:`).
pub const RFC3966_PREFIX: &str = "tel:";
/// RFC 3966 extension parameter prefix (`;ext=`).
pub const RFC3966_EXTN_PREFIX: &str = ";ext=";
/// RFC 3966 ISDN subaddress parameter prefix (`;isub=`).
pub const RFC3966_ISDN_SUBADDRESS: &str = ";isub=";
/// RFC 3966 phone-context parameter prefix (`;phone-context=`).
pub const RFC3966_PHONE_CONTEXT: &str = ";phone-context=";
/// Default extension prefix used during formatting when region metadata does not override it.
pub const DEFAULT_EXTN_PREFIX: &str = " ext. ";

/// Formatting-rule placeholder for the national prefix.
pub const NP_STRING: &str = "$NP";
/// Formatting-rule placeholder for the first capture group.
pub const FG_STRING: &str = "$FG";
/// Formatting-rule placeholder for the domestic carrier code.
pub const CC_STRING: &str = "$CC";

/// Acceptable punctuation characters inside phone numbers (regex character-class interior).
pub const VALID_PUNCTUATION: &str = r"-x\u{2010}-\u{2015}\u{2212}\u{30FC}\u{FF0D}-\u{FF0F} \u{00A0}\u{00AD}\u{200B}\u{2060}\u{3000}()\u{FF08}\u{FF09}\u{FF3B}\u{FF3D}.\[\]/~\u{2053}\u{223C}\u{FF5E}";

/// Opening bracket characters used by `PhoneNumberMatcher`.
pub const OPENING_PARENS: &str = r"(\[\u{FF08}\u{FF3B}";
/// Closing bracket characters used by `PhoneNumberMatcher`.
pub const CLOSING_PARENS: &str = r")\]\u{FF09}\u{FF3D}";

/// Extension pattern used by `PhoneNumberMatcher` (4 capturing groups).
pub const EXTN_PATTERNS_FOR_MATCHING: &str = concat!(
    r";ext=(\d{1,20})|",
    r"[ \u{00A0}\t,]*(?:e?xt(?:ensi(?:o\u{0301}?|\u{00F3}))?n?|\u{FF45}?\u{FF58}\u{FF54}\u{FF4E}?|\u{0434}\u{043E}\u{0431}|anexo)[:\.\u{FF0E}]?[ \u{00A0}\t,-]*(\d{1,20})#?|",
    r"[ \u{00A0}\t,]*(?:[x\u{FF58}#\u{FF03}~\u{FF5E}]|int|\u{FF49}\u{FF4E}\u{FF54})[:\.\u{FF0E}]?[ \u{00A0}\t,-]*(\d{1,9})#?|",
    r"[- ]+(\d{1,6})#"
);

/// Extension pattern used by `parse` (6 capturing groups, includes autodialling `,,`/`;` and `,`).
pub const EXTN_PATTERNS_FOR_PARSING: &str = concat!(
    r";ext=(\d{1,20})|",
    r"[ \u{00A0}\t,]*(?:e?xt(?:ensi(?:o\u{0301}?|\u{00F3}))?n?|\u{FF45}?\u{FF58}\u{FF54}\u{FF4E}?|\u{0434}\u{043E}\u{0431}|anexo)[:\.\u{FF0E}]?[ \u{00A0}\t,-]*(\d{1,20})#?|",
    r"[ \u{00A0}\t,]*(?:[x\u{FF58}#\u{FF03}~\u{FF5E}]|int|\u{FF49}\u{FF4E}\u{FF54})[:\.\u{FF0E}]?[ \u{00A0}\t,-]*(\d{1,9})#?|",
    r"[- ]+(\d{1,6})#|",
    r"[ \u{00A0}\t]*(?:,{2}|;)[:\.\u{FF0E}]?[ \u{00A0}\t,-]*(\d{1,15})#?|",
    r"[ \u{00A0}\t]*(?:,)+[:\.\u{FF0E}]?[ \u{00A0}\t,-]*(\d{1,9})#?"
);

/// Returns the mobile token inserted before the area code when dialling internationally
/// (currently `"9"` for Argentina `54`, empty string otherwise).
#[inline]
pub const fn country_mobile_token(country_code: i32) -> &'static str {
    match country_code {
        54 => "9",
        _ => "",
    }
}

/// Countries with geographically assigned mobile numbers that are not based on area codes.
#[inline]
pub const fn is_geo_mobile_country_without_mobile_area_codes(country_code: i32) -> bool {
    country_code == 86
}

/// Countries without a national prefix that nevertheless use area codes.
#[inline]
pub const fn is_country_without_national_prefix_with_area_codes(country_code: i32) -> bool {
    country_code == 52
}

/// Countries with geographically assigned mobile numbers (China, Mexico, Argentina, Brazil, Indonesia).
#[inline]
pub const fn is_geo_mobile_country(country_code: i32) -> bool {
    matches!(country_code, 52 | 54 | 55 | 62 | 86)
}

/// Non-ASCII `(start_cp, end_cp_inclusive, base_digit)` runs matching Python `unicodedata.digit`.
/// Verified against Python 3.12 Unicode 15.1 (`808` total digit codepoints = 10 ASCII + 88 runs).
const UNICODE_DIGIT_RANGES: &[(u32, u32, u8)] = &[
    (0x00B2, 0x00B3, 2),
    (0x00B9, 0x00B9, 1),
    (0x0660, 0x0669, 0),
    (0x06F0, 0x06F9, 0),
    (0x07C0, 0x07C9, 0),
    (0x0966, 0x096F, 0),
    (0x09E6, 0x09EF, 0),
    (0x0A66, 0x0A6F, 0),
    (0x0AE6, 0x0AEF, 0),
    (0x0B66, 0x0B6F, 0),
    (0x0BE6, 0x0BEF, 0),
    (0x0C66, 0x0C6F, 0),
    (0x0CE6, 0x0CEF, 0),
    (0x0D66, 0x0D6F, 0),
    (0x0DE6, 0x0DEF, 0),
    (0x0E50, 0x0E59, 0),
    (0x0ED0, 0x0ED9, 0),
    (0x0F20, 0x0F29, 0),
    (0x1040, 0x1049, 0),
    (0x1090, 0x1099, 0),
    (0x1369, 0x1371, 1),
    (0x17E0, 0x17E9, 0),
    (0x1810, 0x1819, 0),
    (0x1946, 0x194F, 0),
    (0x19D0, 0x19D9, 0),
    (0x19DA, 0x19DA, 1),
    (0x1A80, 0x1A89, 0),
    (0x1A90, 0x1A99, 0),
    (0x1B50, 0x1B59, 0),
    (0x1BB0, 0x1BB9, 0),
    (0x1C40, 0x1C49, 0),
    (0x1C50, 0x1C59, 0),
    (0x2070, 0x2070, 0),
    (0x2074, 0x2079, 4),
    (0x2080, 0x2089, 0),
    (0x2460, 0x2468, 1),
    (0x2474, 0x247C, 1),
    (0x2488, 0x2490, 1),
    (0x24EA, 0x24EA, 0),
    (0x24F5, 0x24FD, 1),
    (0x24FF, 0x24FF, 0),
    (0x2776, 0x277E, 1),
    (0x2780, 0x2788, 1),
    (0x278A, 0x2792, 1),
    (0xA620, 0xA629, 0),
    (0xA8D0, 0xA8D9, 0),
    (0xA900, 0xA909, 0),
    (0xA9D0, 0xA9D9, 0),
    (0xA9F0, 0xA9F9, 0),
    (0xAA50, 0xAA59, 0),
    (0xABF0, 0xABF9, 0),
    (0xFF10, 0xFF19, 0),
    (0x1_04A0, 0x1_04A9, 0),
    (0x1_0A40, 0x1_0A43, 1),
    (0x1_0D30, 0x1_0D39, 0),
    (0x1_0E60, 0x1_0E68, 1),
    (0x1_1052, 0x1_105A, 1),
    (0x1_1066, 0x1_106F, 0),
    (0x1_10F0, 0x1_10F9, 0),
    (0x1_1136, 0x1_113F, 0),
    (0x1_11D0, 0x1_11D9, 0),
    (0x1_12F0, 0x1_12F9, 0),
    (0x1_1450, 0x1_1459, 0),
    (0x1_14D0, 0x1_14D9, 0),
    (0x1_1650, 0x1_1659, 0),
    (0x1_16C0, 0x1_16C9, 0),
    (0x1_1730, 0x1_1739, 0),
    (0x1_18E0, 0x1_18E9, 0),
    (0x1_1950, 0x1_1959, 0),
    (0x1_1C50, 0x1_1C59, 0),
    (0x1_1D50, 0x1_1D59, 0),
    (0x1_1DA0, 0x1_1DA9, 0),
    (0x1_1F50, 0x1_1F59, 0),
    (0x1_6A60, 0x1_6A69, 0),
    (0x1_6AC0, 0x1_6AC9, 0),
    (0x1_6B50, 0x1_6B59, 0),
    (0x1_D7CE, 0x1_D7D7, 0),
    (0x1_D7D8, 0x1_D7E1, 0),
    (0x1_D7E2, 0x1_D7EB, 0),
    (0x1_D7EC, 0x1_D7F5, 0),
    (0x1_D7F6, 0x1_D7FF, 0),
    (0x1_E140, 0x1_E149, 0),
    (0x1_E2F0, 0x1_E2F9, 0),
    (0x1_E4F0, 0x1_E4F9, 0),
    (0x1_E950, 0x1_E959, 0),
    (0x1_F100, 0x1_F100, 0),
    (0x1_F101, 0x1_F10A, 0),
    (0x1_FBF0, 0x1_FBF9, 0),
];

/// Returns the decimal digit value (`0..=9`) for a Unicode character, matching
/// Python's `unicodedata.digit(c, -1)` with an O(1) ASCII fast path.
#[inline]
pub fn unicode_digit(c: char) -> Option<u8> {
    if c.is_ascii() {
        return if c.is_ascii_digit() {
            Some(c as u8 - b'0')
        } else {
            None
        };
    }
    let cp = u32::from(c);
    let idx = UNICODE_DIGIT_RANGES.partition_point(|&(_, end, _)| end < cp);
    if let Some(&(start, end, base)) = UNICODE_DIGIT_RANGES.get(idx) {
        if cp >= start && cp <= end {
            return Some(base + (cp - start) as u8);
        }
    }
    None
}

/// Maps an ASCII letter (`A-Z` / `a-z`) to its ITU E.161 telephone keypad digit (`'2'..='9'`).
#[inline]
pub const fn alpha_to_digit(c: char) -> Option<char> {
    match c.to_ascii_uppercase() {
        'A' | 'B' | 'C' => Some('2'),
        'D' | 'E' | 'F' => Some('3'),
        'G' | 'H' | 'I' => Some('4'),
        'J' | 'K' | 'L' => Some('5'),
        'M' | 'N' | 'O' => Some('6'),
        'P' | 'Q' | 'R' | 'S' => Some('7'),
        'T' | 'U' | 'V' => Some('8'),
        'W' | 'X' | 'Y' | 'Z' => Some('9'),
        _ => None,
    }
}

/// Maps an ASCII digit or letter to its keypad digit (`'0'..='9'`), matching `_ALPHA_PHONE_MAPPINGS`.
#[inline]
const fn alpha_or_ascii_digit(c: char) -> Option<char> {
    if c.is_ascii_digit() {
        Some(c)
    } else {
        alpha_to_digit(c)
    }
}

/// Strips one or more leading `+` / `＋` characters (`PLUS_CHARS`), returning the remainder if any
/// leading plus sign was present.
#[inline]
pub fn strip_leading_plus_chars(number: &str) -> Option<&str> {
    let rest = number.trim_start_matches(['+', '\u{FF0B}']);
    if rest.len() == number.len() {
        None
    } else {
        Some(rest)
    }
}

/// Returns `true` if `number` contains at least 3 ASCII alphabetic characters (`A-Z` / `a-z`).
#[inline]
pub fn has_at_least_three_alpha_chars(number: &str) -> bool {
    let mut count = 0u8;
    for b in number.bytes() {
        if b.is_ascii_alphabetic() {
            count += 1;
            if count >= 3 {
                return true;
            }
        }
    }
    false
}

/// Normalizes a string by converting all Unicode digits to ASCII `'0'..='9'` and stripping
/// all non-digit characters. Matches `phonenumbers.normalize_digits_only(number, False)`.
pub fn normalize_digits_only(number: &str) -> String {
    normalize_digits(number, false)
}

/// Normalizes all Unicode digits in `number` to ASCII `'0'..='9'`, optionally retaining
/// non-digit characters. Matches `phonenumbers.normalize_digits_only(number, keep_non_digits)`.
pub fn normalize_digits(number: &str, keep_non_digits: bool) -> String {
    let mut out = String::with_capacity(number.len());
    if number.is_ascii() {
        for b in number.bytes() {
            if b.is_ascii_digit() || keep_non_digits {
                out.push(char::from(b));
            }
        }
        return out;
    }
    for c in number.chars() {
        if let Some(d) = unicode_digit(c) {
            out.push(char::from(b'0' + d));
        } else if keep_non_digits {
            out.push(c);
        }
    }
    out
}

/// Retains only mobile keypad diallable characters (`+`, `*`, `#`, and ASCII `'0'..='9'`),
/// matching `phonenumbers.normalize_diallable_chars_only`.
pub fn normalize_diallable_chars_only(number: &str) -> String {
    let mut out = String::with_capacity(number.len());
    for b in number.bytes() {
        if b.is_ascii_digit() || matches!(b, b'+' | b'*' | b'#') {
            out.push(char::from(b));
        }
    }
    out
}

/// Converts ASCII letters to ITU E.161 keypad digits while retaining all other characters
/// verbatim, matching `phonenumbers.convert_alpha_characters_in_number`.
pub fn convert_alpha_characters_in_number(number: &str) -> String {
    let mut out = String::with_capacity(number.len());
    for c in number.chars() {
        if let Some(mapped) = alpha_or_ascii_digit(c) {
            out.push(mapped);
        } else {
            out.push(c);
        }
    }
    out
}

/// Normalizes grouping symbols and uppercases ASCII letters for
/// `format_out_of_country_keeping_alpha_chars`, matching `_ALL_PLUS_NUMBER_GROUPING_SYMBOLS`.
pub fn normalize_alpha_grouping_symbols(number: &str) -> String {
    let mut out = String::with_capacity(number.len());
    for c in number.chars() {
        match c {
            '0'..='9' => out.push(c),
            'A'..='Z' | 'a'..='z' => out.push(c.to_ascii_uppercase()),
            '-' | '\u{FF0D}' | '\u{2010}'..='\u{2015}' | '\u{2212}' => out.push('-'),
            '/' | '\u{FF0F}' => out.push('/'),
            ' ' | '\u{3000}' | '\u{2060}' => out.push(' '),
            '.' | '\u{FF0E}' => out.push('.'),
            _ => {}
        }
    }
    out
}

/// Normalizes a candidate phone string for parsing, matching upstream `_normalize(number)`:
/// if the input contains at least 3 ASCII letters, converts vanity letters via
/// `_ALPHA_PHONE_MAPPINGS` (stripping non-matches); otherwise converts all Unicode digits
/// via [`normalize_digits_only`].
pub fn normalize_for_parsing(number: &str) -> String {
    if has_at_least_three_alpha_chars(number) {
        let mut out = String::with_capacity(number.len());
        for c in number.chars() {
            if let Some(mapped) = alpha_or_ascii_digit(c) {
                out.push(mapped);
            }
        }
        out
    } else {
        normalize_digits_only(number)
    }
}

/// Hybrid `LazyDFA` cache budget for lazily compiled parser Unicode regexes (256 KiB).
/// Only allocated on non-ASCII or extension-bearing inputs.
const PARSER_HYBRID_CACHE_BYTES: usize = 256 * 1024;

/// Compact dense/one-pass DFA cap for lazily compiled parser Unicode regexes (64 KiB).
const PARSER_DFA_SIZE_LIMIT: usize = 64 * 1024;

fn compile_unicode_regex(pattern: &str) -> MetaRegex {
    MetaRegex::builder()
        .syntax(syntax::Config::new().unicode(true))
        .configure(
            meta::Config::new()
                .dfa_size_limit(Some(PARSER_DFA_SIZE_LIMIT))
                .onepass_size_limit(Some(PARSER_DFA_SIZE_LIMIT))
                .hybrid_cache_capacity(PARSER_HYBRID_CACHE_BYTES),
        )
        .build(pattern)
        .expect("static parser regex must be valid")
}

/// Lazily compiled `_VALID_START_CHAR_PATTERN`: `(?u)[+\u{FF0B}\d]`.
fn valid_start_char_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| compile_unicode_regex(r"(?u)[+\u{FF0B}\d]"))
}

/// Lazily compiled `_UNWANTED_END_CHAR_PATTERN`: `(?u)(?:_|[^#\w])+\z`.
fn unwanted_end_char_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| compile_unicode_regex(r"(?u)(?:_|[^#\w])+\z"))
}

/// Finds the leftmost byte offset of `[\\/] *x` (`_SECOND_NUMBER_START_PATTERN`) in O(N) time
/// without compiling a regular expression.
#[inline]
pub(crate) fn find_second_number_start(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' || bytes[i] == b'/' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'x' {
                return Some(i);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

/// Returns `true` if pure-ASCII `bytes` contains any trigger sequence required by
/// `EXTN_PATTERNS_FOR_PARSING` (`;`, `,`, `#`, `~`, `x`/`X`, or case-insensitive `int`).
#[inline]
fn has_ascii_extn_trigger(bytes: &[u8]) -> bool {
    for (idx, &b) in bytes.iter().enumerate() {
        if matches!(b, b';' | b',' | b'#' | b'~' | b'x' | b'X') {
            return true;
        }
        if (b == b'i' || b == b'I')
            && idx + 2 < bytes.len()
            && bytes[idx + 1].eq_ignore_ascii_case(&b'n')
            && bytes[idx + 2].eq_ignore_ascii_case(&b't')
        {
            return true;
        }
    }
    false
}

/// Returns `true` if `b` is in the ASCII subset of `[VALID_PUNCTUATION*]` excluding
/// extension trigger bytes (`x`, `X`, `~`).
#[inline]
const fn is_ascii_valid_punct_or_star(b: u8) -> bool {
    matches!(
        b,
        b'-' | b' ' | b'(' | b')' | b'.' | b'[' | b']' | b'/' | b'*'
    )
}

/// Lazily compiled full-match `_VALID_PHONE_NUMBER_PATTERN`.
/// Preserves exact upstream precedence: `\d{2}` OR `(3+ digits ... (?:EXTN)?)`.
fn valid_phone_number_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        let pat = format!(
            r"\A(?iu)(?:\d{{2}}|[+\u{{FF0B}}]*(?:[{VALID_PUNCTUATION}*]*\d){{3,}}[{VALID_PUNCTUATION}*A-Za-z\d]*(?:{EXTN_PATTERNS_FOR_PARSING})?)\z"
        );
        compile_unicode_regex(&pat)
    })
}

/// Lazily compiled `_EXTN_PATTERN`: `(?iu)(?:<EXTN_PATTERNS_FOR_PARSING>)\z`.
fn extn_pattern_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        let pat = format!(r"(?iu)(?:{EXTN_PATTERNS_FOR_PARSING})\z");
        compile_unicode_regex(&pat)
    })
}

/// Lazily compiled `_SINGLE_INTERNATIONAL_PREFIX`.
fn single_international_prefix_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| compile_unicode_regex(r"\A(?u)\d+(?:[~\u{2053}\u{223C}\u{FF5E}]\d+)?\z"))
}

/// Lazily compiled `_RFC3966_GLOBAL_NUMBER_DIGITS_PATTERN`.
fn rfc3966_global_number_digits_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| compile_unicode_regex(r"\A(?u)\+[\d\-\.\(\)]*\d[\d\-\.\(\)]*\z"))
}

/// Lazily compiled `_RFC3966_DOMAINNAME_PATTERN`.
fn rfc3966_domainname_regex() -> &'static MetaRegex {
    static RE: OnceLock<MetaRegex> = OnceLock::new();
    RE.get_or_init(|| {
        compile_unicode_regex(
            r"\A(?u)(?:[A-Za-z\d]+(?:-+[A-Za-z\d]+)*\.)*[A-Za-z][A-Za-z\d]*(?:-+[A-Za-z\d]+)*\.?\z",
        )
    })
}

/// Extracts a possible phone number slice by stripping leading non-start characters,
/// trailing non-alphanumeric (non-`#`) characters, and any trailing second number
/// (`/` or `\` followed by optional spaces and `x`). Matches upstream `_extract_possible_number`.
pub fn extract_possible_number(number: &str) -> &str {
    let start_idx = if number.is_ascii() {
        let Some(pos) = number.bytes().position(|b| b == b'+' || b.is_ascii_digit()) else {
            return "";
        };
        pos
    } else {
        let Some(m) = valid_start_char_regex().find(number) else {
            return "";
        };
        m.start()
    };

    let mut slice = &number[start_idx..];

    if slice.is_ascii() {
        let trimmed_end = slice
            .bytes()
            .rposition(|b| b.is_ascii_alphanumeric() || b == b'#')
            .map_or(0, |idx| idx + 1);
        slice = &slice[..trimmed_end];
    } else if let Some(m) = unwanted_end_char_regex().find(slice) {
        slice = &slice[..m.start()];
    }

    if let Some(pos) = find_second_number_start(slice) {
        slice = &slice[..pos];
    }

    slice
}

/// Returns `true` if `number` matches `_VALID_PHONE_NUMBER_PATTERN` in full.
/// Guaranteed linear-time O(N) with a zero-regex ASCII fast path and `regex-automata` fallback.
pub fn is_viable_phone_number(number: &str) -> bool {
    if number.is_ascii() {
        let bytes = number.as_bytes();
        if bytes.len() < MIN_LENGTH_FOR_NSN {
            return false;
        }
        if bytes.len() == MIN_LENGTH_FOR_NSN {
            return bytes[0].is_ascii_digit() && bytes[1].is_ascii_digit();
        }
        if !has_ascii_extn_trigger(bytes) {
            let mut i = 0;
            while i < bytes.len() && bytes[i] == b'+' {
                i += 1;
            }
            let mut digits = 0u8;
            while i < bytes.len() {
                let b = bytes[i];
                if b.is_ascii_digit() {
                    if digits < 3 {
                        digits += 1;
                    }
                } else if digits < 3 {
                    if !is_ascii_valid_punct_or_star(b) {
                        return false;
                    }
                } else if !is_ascii_valid_punct_or_star(b) && !b.is_ascii_alphabetic() {
                    return false;
                }
                i += 1;
            }
            return digits >= 3;
        }
        return valid_phone_number_regex().is_match(number);
    }
    if number.chars().take(MIN_LENGTH_FOR_NSN).count() < MIN_LENGTH_FOR_NSN {
        return false;
    }
    valid_phone_number_regex().is_match(number)
}

/// Strips a trailing extension (e.g. `ext. 123`, `;ext=456`, `x789`, `,123`) from `number`
/// in-place if the prefix before the extension is still a viable phone number.
/// Matches upstream `_maybe_strip_extension`.
pub fn maybe_strip_extension(number: &mut String) -> Option<String> {
    if number.is_ascii() && !has_ascii_extn_trigger(number.as_bytes()) {
        return None;
    }
    let re = extn_pattern_regex();
    let mut caps = re.create_captures();
    re.captures(number.as_str(), &mut caps);
    let whole = caps.get_match()?;
    if !is_viable_phone_number(&number[..whole.start()]) {
        return None;
    }
    for group_idx in 1..caps.group_len() {
        if let Some(span) = caps.get_group(group_idx) {
            let ext = number[span.start..span.end].to_owned();
            number.truncate(whole.start());
            return Some(ext);
        }
    }
    None
}

/// Helper for `maybe_strip_i18n_prefix_and_normalize` and pre-cached metadata IDD regexes:
/// strips `number[..match_end]` iff the first digit after `match_end` is not `'0'`.
pub fn parse_prefix_as_idd_with_end(number: &mut String, match_end: usize) -> bool {
    if match_end > number.len() {
        return false;
    }
    for c in number[match_end..].chars() {
        if let Some(d) = unicode_digit(c) {
            if d == 0 {
                return false;
            }
            break;
        }
    }
    number.drain(..match_end);
    true
}

/// Strips any international dialling prefix (`+`, `＋`, or matching `possible_idd_prefix`)
/// from `number` in-place, normalizes `number` via [`normalize_for_parsing`], and returns
/// the corresponding [`CountryCodeSource`].
///
/// Matches upstream `_maybe_strip_i18n_prefix_and_normalize`.
pub fn maybe_strip_i18n_prefix_and_normalize(
    number: &mut String,
    possible_idd_prefix: &str,
) -> CountryCodeSource {
    if number.is_empty() {
        return CountryCodeSource::FromDefaultCountry;
    }

    if let Some(rest) = strip_leading_plus_chars(number) {
        let normalized = normalize_for_parsing(rest);
        *number = normalized;
        return CountryCodeSource::FromNumberWithPlusSign;
    }

    let normalized = normalize_for_parsing(number);
    *number = normalized;

    if possible_idd_prefix.is_empty() || possible_idd_prefix == "NonMatch" {
        return CountryCodeSource::FromDefaultCountry;
    }

    // Fast path for plain ASCII-digit IDD prefixes (e.g. "011", "00", "010").
    if possible_idd_prefix.bytes().all(|b| b.is_ascii_digit()) {
        if number.starts_with(possible_idd_prefix)
            && parse_prefix_as_idd_with_end(number, possible_idd_prefix.len())
        {
            return CountryCodeSource::FromNumberWithIdd;
        }
        return CountryCodeSource::FromDefaultCountry;
    }

    // General regex IDD prefix (e.g. "00|011", "00[1-9]").
    let is_ascii_pat = possible_idd_prefix.is_ascii();
    if let Ok(re) = MetaRegex::builder()
        .syntax(syntax::Config::new().unicode(!is_ascii_pat))
        .configure(
            meta::Config::new()
                .dfa(false)
                .onepass(false)
                .hybrid_cache_capacity(4 * 1024),
        )
        .build(possible_idd_prefix)
    {
        let input = Input::new(number.as_str()).anchored(Anchored::Yes);
        if let Some(m) = re.find(input) {
            if parse_prefix_as_idd_with_end(number, m.end()) {
                return CountryCodeSource::FromNumberWithIdd;
            }
        }
    }

    CountryCodeSource::FromDefaultCountry
}

/// Returns `true` if `prefix` represents a single concrete international prefix (ASCII/Unicode
/// digits with optional tilde pause), matching `_SINGLE_INTERNATIONAL_PREFIX`.
pub fn is_single_international_prefix(prefix: &str) -> bool {
    if prefix.is_ascii() {
        let bytes = prefix.as_bytes();
        if bytes.is_empty() {
            return false;
        }
        let mut seen_tilde = false;
        let mut digits_in_part = 0usize;
        for &b in bytes {
            if b.is_ascii_digit() {
                digits_in_part += 1;
            } else if b == b'~' && !seen_tilde && digits_in_part > 0 {
                seen_tilde = true;
                digits_in_part = 0;
            } else {
                return false;
            }
        }
        return digits_in_part > 0;
    }
    single_international_prefix_regex().is_match(prefix)
}

/// Returns `true` if `value` matches RFC 3966 `global-number-digits`.
pub fn is_valid_rfc3966_global_number_digits(value: &str) -> bool {
    rfc3966_global_number_digits_regex().is_match(value)
}

/// Returns `true` if `value` matches RFC 3966 `domainname`.
pub fn is_valid_rfc3966_domainname(value: &str) -> bool {
    rfc3966_domainname_regex().is_match(value)
}

/// Returns `true` if a `national_prefix_formatting_rule` consists solely of the first group
/// (optionally surrounded by parentheses, e.g. `"$1"`, `"($1)"`, `"\\1"`, `"$FG"`), matching
/// upstream `_formatting_rule_has_first_group_only`.
#[inline]
pub fn formatting_rule_has_first_group_only(rule: &str) -> bool {
    let s = rule.strip_prefix('(').unwrap_or(rule);
    let s = s.strip_suffix(')').unwrap_or(s);
    matches!(s, "$1" | "\\1" | "$FG")
}

#[cfg(test)]
mod tests {
    use super::{
        convert_alpha_characters_in_number, extract_possible_number,
        formatting_rule_has_first_group_only, is_single_international_prefix,
        is_valid_rfc3966_domainname, is_valid_rfc3966_global_number_digits, is_viable_phone_number,
        maybe_strip_extension, maybe_strip_i18n_prefix_and_normalize,
        normalize_diallable_chars_only, normalize_digits, normalize_digits_only,
        normalize_for_parsing, unicode_digit,
    };
    use crate::types::CountryCodeSource;

    #[test]
    fn unicode_digits_and_normalization_match_upstream() {
        assert_eq!(unicode_digit('0'), Some(0));
        assert_eq!(unicode_digit('9'), Some(9));
        assert_eq!(unicode_digit('a'), None);
        assert_eq!(unicode_digit('\u{FF16}'), Some(6)); // Fullwidth 6
        assert_eq!(unicode_digit('\u{0663}'), Some(3)); // Arabic-Indic 3
        assert_eq!(unicode_digit('\u{06F5}'), Some(5)); // Extended Arabic-Indic 5
        assert_eq!(unicode_digit('\u{00B2}'), Some(2)); // Superscript 2

        assert_eq!(
            normalize_digits("+1 (\u{FF16}\u{FF15}\u{FF10}) 253-0000", true),
            "+1 (650) 253-0000"
        );
        assert_eq!(
            normalize_digits_only("+1 (\u{FF16}\u{FF15}\u{FF10}) 253-0000"),
            "16502530000"
        );
        assert_eq!(
            normalize_diallable_chars_only("+\u{FF11}\u{0662} 123*#abc"),
            "+123*#"
        );
        assert_eq!(
            convert_alpha_characters_in_number("1-800-Goog-411"),
            "1-800-4664-411"
        );
        assert_eq!(
            normalize_for_parsing("1-800-\u{FF14}\u{FF11}\u{FF11}-GOOG"),
            "18004664"
        );
    }

    #[test]
    fn extract_and_viability_match_upstream() {
        assert_eq!(
            extract_possible_number("Tel: +1 650-253-0000!!!"),
            "+1 650-253-0000"
        );
        assert_eq!(
            extract_possible_number("(530) 583-6985 x302/x2303"),
            "530) 583-6985 x302"
        );
        assert_eq!(
            extract_possible_number("call 650-253-0000 #"),
            "650-253-0000 #"
        );
        assert_eq!(extract_possible_number("no digits here"), "");

        assert!(is_viable_phone_number("12"));
        assert!(!is_viable_phone_number("12 ext 3"));
        assert!(is_viable_phone_number("123 ext 4"));
        assert!(is_viable_phone_number("+1 650-253-0000"));
        assert!(!is_viable_phone_number("1"));
    }

    #[test]
    fn extension_stripping_matches_upstream() {
        let mut s = "650-253-0000 ext. 123".to_owned();
        assert_eq!(maybe_strip_extension(&mut s).as_deref(), Some("123"));
        assert_eq!(s, "650-253-0000");

        let mut s2 = "650-253-0000;ext=456".to_owned();
        assert_eq!(maybe_strip_extension(&mut s2).as_deref(), Some("456"));
        assert_eq!(s2, "650-253-0000");

        let mut s3 = "650-253-0000 x789".to_owned();
        assert_eq!(maybe_strip_extension(&mut s3).as_deref(), Some("789"));
        assert_eq!(s3, "650-253-0000");

        let mut s4 = "650-253-0000,123".to_owned();
        assert_eq!(maybe_strip_extension(&mut s4).as_deref(), Some("123"));
        assert_eq!(s4, "650-253-0000");

        let mut cyr = "650-253-0000 доб. 42".to_owned();
        assert_eq!(maybe_strip_extension(&mut cyr).as_deref(), Some("42"));
        assert_eq!(cyr, "650-253-0000");
    }

    #[test]
    fn i18n_prefix_stripping_matches_upstream() {
        let mut s = "+1-650-253-0000".to_owned();
        assert_eq!(
            maybe_strip_i18n_prefix_and_normalize(&mut s, "011"),
            CountryCodeSource::FromNumberWithPlusSign
        );
        assert_eq!(s, "16502530000");

        let mut idd = "011 44 20 7946 0000".to_owned();
        assert_eq!(
            maybe_strip_i18n_prefix_and_normalize(&mut idd, "011"),
            CountryCodeSource::FromNumberWithIdd
        );
        assert_eq!(idd, "442079460000");

        // Next digit after IDD is '0' -> must NOT strip.
        let mut idd_zero = "011 044 20 7946".to_owned();
        assert_eq!(
            maybe_strip_i18n_prefix_and_normalize(&mut idd_zero, "011"),
            CountryCodeSource::FromDefaultCountry
        );
        assert_eq!(idd_zero, "011044207946");

        let mut regex_idd = "009 44 20 7946 0000".to_owned();
        assert_eq!(
            maybe_strip_i18n_prefix_and_normalize(&mut regex_idd, "00[1-9]|011"),
            CountryCodeSource::FromNumberWithIdd
        );
        assert_eq!(regex_idd, "442079460000");
    }

    #[test]
    fn rfc3966_and_formatting_helpers() {
        assert!(is_single_international_prefix("011"));
        assert!(is_single_international_prefix("8~10"));
        assert!(!is_single_international_prefix("00|011"));

        assert!(is_valid_rfc3966_global_number_digits("+1-650-253-0000"));
        assert!(!is_valid_rfc3966_global_number_digits("1-650-253-0000"));
        assert!(is_valid_rfc3966_domainname("example.com"));
        assert!(!is_valid_rfc3966_domainname(""));

        assert!(formatting_rule_has_first_group_only("$1"));
        assert!(formatting_rule_has_first_group_only("($1)"));
        assert!(formatting_rule_has_first_group_only("\\1"));
        assert!(!formatting_rule_has_first_group_only("0$1"));
    }

    #[test]
    fn linear_time_redos_smoke() {
        let mut bomb = String::from("+1 ");
        for _ in 0..4_000 {
            bomb.push_str("1-");
        }
        bomb.push_str(" ext. ");
        for _ in 0..1_000 {
            bomb.push(' ');
        }
        bomb.push('!');
        assert!(!is_viable_phone_number(&bomb));
        let mut copy = bomb.clone();
        assert_eq!(maybe_strip_extension(&mut copy), None);
    }

    #[test]
    fn ascii_fast_paths_match_unicode_regex_exactly() {
        let cases = [
            "",
            "1",
            "12",
            "+1",
            "+12",
            "++123",
            "1-2",
            "1+234",
            "ab123",
            "(123)",
            "+1 (650) 253-0000",
            "1-800-FLOWERS",
            "1-800-MICROSOFT",
            "123\t456",
            "123\n456",
            "650-253-0000 ext. 123",
            "650-253-0000 int. 42",
            "650-253-0000,99",
            "650-253-0000;ext=7",
            "650-253-0000 #5",
            "650-253-0000 ~5",
            "650-253-0000 - 123#",
        ];
        let re = super::valid_phone_number_regex();
        for s in cases {
            let expected = s.chars().count() >= super::MIN_LENGTH_FOR_NSN && re.is_match(s);
            assert_eq!(
                is_viable_phone_number(s),
                expected,
                "viable mismatch on {s:?}"
            );
        }
        assert_eq!(super::find_second_number_start("123/ /x456"), Some(5));
        assert_eq!(super::find_second_number_start("123//x456"), Some(4));
        assert_eq!(super::find_second_number_start("123/   x456"), Some(3));
        assert_eq!(super::find_second_number_start("123/   y456"), None);
    }
}
