//! Core domain enums, [`PhoneNumber`], and [`PhoneNumberMatch`] mirroring `libphonenumber` v9.0.45.

use std::fmt;
use std::hash::{Hash, Hasher};

/// Maximum number of leading zeros expanded by [`PhoneNumber::national_significant_number`].
/// Matches upstream `phonenumbers` defensive OOM cap (`min(num_zeros, 10)`).
const MAX_LEADING_ZEROS_EXPANDED: usize = 10;

/// Output phone number format matching `phonenumbers.PhoneNumberFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum PhoneNumberFormat {
    /// International E.164 format with no separators or extension (e.g. `+41446681800`).
    E164 = 0,
    /// International format with local grouping separators (e.g. `+41 44 668 18 00`).
    International = 1,
    /// Domestic national format (e.g. `044 668 18 00`).
    National = 2,
    /// RFC 3966 URI format (e.g. `tel:+41-44-668-18-00`).
    Rfc3966 = 3,
}

impl PhoneNumberFormat {
    /// Converts an upstream integer discriminant into [`PhoneNumberFormat`].
    #[inline]
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::E164),
            1 => Some(Self::International),
            2 => Some(Self::National),
            3 => Some(Self::Rfc3966),
            _ => None,
        }
    }

    /// Returns the upstream integer discriminant.
    #[inline]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the exact upstream string name from `PhoneNumberFormat.to_string`.
    #[inline]
    pub const fn to_upstream_str(self) -> &'static str {
        match self {
            Self::E164 => "E164",
            Self::International => "INTERNATIONAL",
            Self::National => "NATIONAL",
            Self::Rfc3966 => "RFC3966",
        }
    }
}

impl fmt::Display for PhoneNumberFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_upstream_str())
    }
}

/// Phone number line classification matching `phonenumbers.PhoneNumberType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum PhoneNumberType {
    /// Fixed-line telephone number.
    FixedLine = 0,
    /// Mobile telephone number.
    Mobile = 1,
    /// Number that could be either fixed-line or mobile (e.g. NANPA).
    FixedLineOrMobile = 2,
    /// Freephone / toll-free number.
    TollFree = 3,
    /// Premium-rate number.
    PremiumRate = 4,
    /// Shared-cost service number.
    SharedCost = 5,
    /// Voice over IP number.
    Voip = 6,
    /// Personal number routed to mobile or fixed-line.
    PersonalNumber = 7,
    /// Pager number.
    Pager = 8,
    /// Universal Access Number / company number.
    Uan = 9,
    /// Voicemail access number.
    Voicemail = 10,
    /// Number does not match any known pattern for the region.
    Unknown = 99,
}

impl PhoneNumberType {
    /// All [`PhoneNumberType`] variants in upstream `PhoneNumberType.values()` order.
    pub const ALL: [Self; 12] = [
        Self::FixedLine,
        Self::Mobile,
        Self::FixedLineOrMobile,
        Self::TollFree,
        Self::PremiumRate,
        Self::SharedCost,
        Self::Voip,
        Self::PersonalNumber,
        Self::Pager,
        Self::Uan,
        Self::Voicemail,
        Self::Unknown,
    ];

    /// Converts an upstream integer discriminant into [`PhoneNumberType`].
    #[inline]
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::FixedLine),
            1 => Some(Self::Mobile),
            2 => Some(Self::FixedLineOrMobile),
            3 => Some(Self::TollFree),
            4 => Some(Self::PremiumRate),
            5 => Some(Self::SharedCost),
            6 => Some(Self::Voip),
            7 => Some(Self::PersonalNumber),
            8 => Some(Self::Pager),
            9 => Some(Self::Uan),
            10 => Some(Self::Voicemail),
            99 => Some(Self::Unknown),
            _ => None,
        }
    }

    /// Returns the upstream integer discriminant.
    #[inline]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the exact upstream string name from `PhoneNumberType.to_string`.
    #[inline]
    pub const fn to_upstream_str(self) -> &'static str {
        match self {
            Self::FixedLine => "FIXED_LINE",
            Self::Mobile => "MOBILE",
            Self::FixedLineOrMobile => "FIXED_LINE_OR_MOBILE",
            Self::TollFree => "TOLL_FREE",
            Self::PremiumRate => "PREMIUM_RATE",
            Self::SharedCost => "SHARED_COST",
            Self::Voip => "VOIP",
            Self::PersonalNumber => "PERSONAL_NUMBER",
            Self::Pager => "PAGER",
            Self::Uan => "UAN",
            Self::Voicemail => "VOICEMAIL",
            Self::Unknown => "UNKNOWN",
        }
    }
}

impl fmt::Display for PhoneNumberType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_upstream_str())
    }
}

/// Length-based possibility check result matching `phonenumbers.ValidationResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ValidationResult {
    /// Length matches valid full numbers for the region.
    IsPossible = 0,
    /// Country calling code is invalid.
    InvalidCountryCode = 1,
    /// Shorter than the shortest valid number for the region.
    TooShort = 2,
    /// Longer than the longest valid number for the region.
    TooLong = 3,
    /// Length matches local-only subscriber numbers for the region.
    IsPossibleLocalOnly = 4,
    /// Length lies between min and max valid lengths but is not itself a valid length.
    InvalidLength = 5,
}

impl ValidationResult {
    /// Converts an upstream integer discriminant into [`ValidationResult`].
    #[inline]
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::IsPossible),
            1 => Some(Self::InvalidCountryCode),
            2 => Some(Self::TooShort),
            3 => Some(Self::TooLong),
            4 => Some(Self::IsPossibleLocalOnly),
            5 => Some(Self::InvalidLength),
            _ => None,
        }
    }

    /// Returns the upstream integer discriminant.
    #[inline]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the exact upstream string name from `ValidationResult.to_string`.
    #[inline]
    pub const fn to_upstream_str(self) -> &'static str {
        match self {
            Self::IsPossible => "IS_POSSIBLE",
            Self::InvalidCountryCode => "INVALID_COUNTRY_CODE",
            Self::TooShort => "TOO_SHORT",
            Self::TooLong => "TOO_LONG",
            Self::IsPossibleLocalOnly => "IS_POSSIBLE_LOCAL_ONLY",
            Self::InvalidLength => "INVALID_LENGTH",
        }
    }
}

impl fmt::Display for ValidationResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_upstream_str())
    }
}

/// Comparison result matching `phonenumbers.MatchType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum MatchType {
    /// One or both inputs could not be parsed as a phone number.
    NotANumber = 0,
    /// Numbers do not match.
    NoMatch = 1,
    /// One number could be a shorter/local or extension-omitted variant of the other.
    ShortNsnMatch = 2,
    /// NSN and extension match, but at least one country code was unspecified.
    NsnMatch = 3,
    /// Country code, NSN, leading zeros, and extension all match identically.
    ExactMatch = 4,
}

impl MatchType {
    /// Converts an upstream integer discriminant into [`MatchType`].
    #[inline]
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::NotANumber),
            1 => Some(Self::NoMatch),
            2 => Some(Self::ShortNsnMatch),
            3 => Some(Self::NsnMatch),
            4 => Some(Self::ExactMatch),
            _ => None,
        }
    }

    /// Returns the upstream integer discriminant.
    #[inline]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the exact upstream string name from `MatchType.to_string`.
    #[inline]
    pub const fn to_upstream_str(self) -> &'static str {
        match self {
            Self::NotANumber => "NOT_A_NUMBER",
            Self::NoMatch => "NO_MATCH",
            Self::ShortNsnMatch => "SHORT_NSN_MATCH",
            Self::NsnMatch => "NSN_MATCH",
            Self::ExactMatch => "EXACT_MATCH",
        }
    }
}

impl fmt::Display for MatchType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_upstream_str())
    }
}

/// How `country_code` was derived during parsing, matching `phonenumbers.CountryCodeSource`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[repr(i32)]
pub enum CountryCodeSource {
    /// Not set (default when parsed with `keep_raw_input=false`).
    #[default]
    Unspecified = 0,
    /// Derived from a leading `+` sign (e.g. `+33 1 42 68 53 00`).
    FromNumberWithPlusSign = 1,
    /// Derived after stripping an international dialling prefix (e.g. `011 33 ...`).
    FromNumberWithIdd = 5,
    /// Derived from leading calling code digits without `+` when default region matched.
    FromNumberWithoutPlusSign = 10,
    /// Derived from the supplied default region rather than the input text.
    FromDefaultCountry = 20,
}

impl CountryCodeSource {
    /// Converts an upstream integer discriminant into [`CountryCodeSource`].
    #[inline]
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::FromNumberWithPlusSign),
            5 => Some(Self::FromNumberWithIdd),
            10 => Some(Self::FromNumberWithoutPlusSign),
            20 => Some(Self::FromDefaultCountry),
            _ => None,
        }
    }

    /// Returns the upstream integer discriminant.
    #[inline]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the exact upstream string name from `CountryCodeSource.to_string`.
    #[inline]
    pub const fn to_upstream_str(self) -> &'static str {
        match self {
            Self::Unspecified => "UNSPECIFIED",
            Self::FromNumberWithPlusSign => "FROM_NUMBER_WITH_PLUS_SIGN",
            Self::FromNumberWithIdd => "FROM_NUMBER_WITH_IDD",
            Self::FromNumberWithoutPlusSign => "FROM_NUMBER_WITHOUT_PLUS_SIGN",
            Self::FromDefaultCountry => "FROM_DEFAULT_COUNTRY",
        }
    }
}

impl fmt::Display for CountryCodeSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_upstream_str())
    }
}

/// Strictness level for text extraction matching `phonenumbers.Leniency`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[repr(i32)]
pub enum Leniency {
    /// Accept any possible number (`is_possible_number`).
    Possible = 0,
    /// Accept valid numbers with valid `x` placement and required national prefix.
    #[default]
    Valid = 1,
    /// Accept valid numbers whose digit grouping matches a possible local or alternate grouping.
    StrictGrouping = 2,
    /// Accept valid numbers grouped identically to library formatting (or as a single block).
    ExactGrouping = 3,
}

impl Leniency {
    /// Converts an upstream integer discriminant into [`Leniency`].
    #[inline]
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Possible),
            1 => Some(Self::Valid),
            2 => Some(Self::StrictGrouping),
            3 => Some(Self::ExactGrouping),
            _ => None,
        }
    }

    /// Returns the upstream integer discriminant.
    #[inline]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the canonical uppercase variant name.
    #[inline]
    pub const fn to_upstream_str(self) -> &'static str {
        match self {
            Self::Possible => "POSSIBLE",
            Self::Valid => "VALID",
            Self::StrictGrouping => "STRICT_GROUPING",
            Self::ExactGrouping => "EXACT_GROUPING",
        }
    }
}

impl fmt::Display for Leniency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_upstream_str())
    }
}

/// Structured international telephone number mirroring `phonenumbers.PhoneNumber`.
///
/// Equality (`PartialEq`/`Eq`) and [`Hash`] normalize `italian_leading_zero` via
/// `unwrap_or(false)` so `None` compares equal to `Some(false)`, matching upstream
/// `bool(self.italian_leading_zero) == bool(other.italian_leading_zero)`.
#[derive(Debug, Clone, Default)]
pub struct PhoneNumber {
    /// Country calling code (e.g. `1` for US/NANPA, `44` for GB, `90` for TR).
    pub country_code: Option<i32>,
    /// National significant number digits without leading zeros.
    pub national_number: Option<u64>,
    /// Optional extension digits (ASCII digits preserved as a string to retain leading zeros).
    pub extension: Option<String>,
    /// Whether the national significant number starts with one or more leading `'0'`s (e.g. Italy).
    pub italian_leading_zero: Option<bool>,
    /// Number of leading zeros when greater than 1 (or explicitly set).
    pub number_of_leading_zeros: Option<i32>,
    /// Original uncanonicalized input string (populated when `keep_raw_input=true`).
    pub raw_input: Option<String>,
    /// Provenance of `country_code` (defaults to [`CountryCodeSource::Unspecified`]).
    pub country_code_source: CountryCodeSource,
    /// Preferred domestic carrier selection code captured during parsing.
    pub preferred_domestic_carrier_code: Option<String>,
}

impl PhoneNumber {
    /// Creates an empty [`PhoneNumber`] with all fields unset and
    /// `country_code_source = CountryCodeSource::Unspecified`.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Erases all fields back to their default empty state.
    pub fn clear(&mut self) {
        self.country_code = None;
        self.national_number = None;
        self.extension = None;
        self.italian_leading_zero = None;
        self.number_of_leading_zeros = None;
        self.raw_input = None;
        self.country_code_source = CountryCodeSource::Unspecified;
        self.preferred_domestic_carrier_code = None;
    }

    /// Merges all populated fields from `other` into `self`, matching upstream `PhoneNumber.merge_from`.
    pub fn merge_from(&mut self, other: &Self) {
        if other.country_code.is_some() {
            self.country_code = other.country_code;
        }
        if other.national_number.is_some() {
            self.national_number = other.national_number;
        }
        if let Some(ref ext) = other.extension {
            self.extension = Some(ext.clone());
        }
        if other.italian_leading_zero.is_some() {
            self.italian_leading_zero = other.italian_leading_zero;
        }
        if other.number_of_leading_zeros.is_some() {
            self.number_of_leading_zeros = other.number_of_leading_zeros;
        }
        if let Some(ref raw) = other.raw_input {
            self.raw_input = Some(raw.clone());
        }
        if other.country_code_source != CountryCodeSource::Unspecified {
            self.country_code_source = other.country_code_source;
        }
        if let Some(ref carrier) = other.preferred_domestic_carrier_code {
            self.preferred_domestic_carrier_code = Some(carrier.clone());
        }
    }

    /// Returns `true` iff `italian_leading_zero` is `Some(true)`.
    #[inline]
    pub const fn has_italian_leading_zero(&self) -> bool {
        matches!(self.italian_leading_zero, Some(true))
    }

    /// Returns the national significant number string, prepending any Italian leading zeros.
    ///
    /// Matches upstream `national_significant_number(numobj)`:
    /// - If `italian_leading_zero == Some(true)` and `number_of_leading_zeros.unwrap_or(1) > 0`,
    ///   prepends `min(num_zeros, 10)` `'0'` characters before `national_number`.
    /// - If `national_number` is `Some(0)`, returns `"0"` (plus any leading zeros).
    /// - If `national_number` is `None`, returns an empty string `""` (avoiding Python's
    ///   accidental `str(None) == "None"` artifact in pure-Rust callers).
    pub fn national_significant_number(&self) -> String {
        let Some(nn) = self.national_number else {
            return String::new();
        };
        let leading_zeros = if self.has_italian_leading_zero() {
            let count = self.number_of_leading_zeros.unwrap_or(1);
            if count > 0 {
                usize::try_from(count)
                    .unwrap_or(MAX_LEADING_ZEROS_EXPANDED)
                    .min(MAX_LEADING_ZEROS_EXPANDED)
            } else {
                0
            }
        } else {
            0
        };

        let mut out = String::with_capacity(leading_zeros + 20);
        for _ in 0..leading_zeros {
            out.push('0');
        }
        let _ = fmt::write(&mut out, format_args!("{nn}"));
        out
    }

    /// Copies only the core identifying fields (`country_code`, `national_number`, non-empty
    /// `extension`, and normalized `italian_leading_zero`/`number_of_leading_zeros`), matching
    /// upstream `_copy_core_fields_only`.
    #[must_use]
    pub fn copy_core_fields_only(&self) -> Self {
        let mut out = Self {
            country_code: self.country_code,
            national_number: self.national_number,
            ..Self::default()
        };
        if let Some(ref ext) = self.extension {
            if !ext.is_empty() {
                out.extension = Some(ext.clone());
            }
        }
        if self.has_italian_leading_zero() {
            out.italian_leading_zero = Some(true);
            out.number_of_leading_zeros = Some(self.number_of_leading_zeros.unwrap_or(1));
        }
        out
    }
}

impl PartialEq for PhoneNumber {
    fn eq(&self, other: &Self) -> bool {
        self.country_code == other.country_code
            && self.national_number == other.national_number
            && self.extension == other.extension
            && self.italian_leading_zero.unwrap_or(false)
                == other.italian_leading_zero.unwrap_or(false)
            && self.number_of_leading_zeros == other.number_of_leading_zeros
            && self.raw_input == other.raw_input
            && self.country_code_source == other.country_code_source
            && self.preferred_domestic_carrier_code == other.preferred_domestic_carrier_code
    }
}

impl Eq for PhoneNumber {}

impl Hash for PhoneNumber {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.country_code.hash(state);
        self.national_number.hash(state);
        self.extension.hash(state);
        self.italian_leading_zero.unwrap_or(false).hash(state);
        self.number_of_leading_zeros.hash(state);
        self.raw_input.hash(state);
        self.country_code_source.hash(state);
        self.preferred_domestic_carrier_code.hash(state);
    }
}

impl fmt::Display for PhoneNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Country Code: ")?;
        match self.country_code {
            Some(cc) => write!(f, "{cc}")?,
            None => f.write_str("None")?,
        }
        f.write_str(" National Number: ")?;
        match self.national_number {
            Some(nn) => write!(f, "{nn}")?,
            None => f.write_str("None")?,
        }
        if let Some(ilz) = self.italian_leading_zero {
            let py_bool = if ilz { "True" } else { "False" };
            write!(f, " Leading Zero(s): {py_bool}")?;
        }
        if let Some(nlz) = self.number_of_leading_zeros {
            write!(f, " Number of leading zeros: {nlz}")?;
        }
        if let Some(ref ext) = self.extension {
            write!(f, " Extension: {ext}")?;
        }
        if self.country_code_source != CountryCodeSource::Unspecified {
            write!(
                f,
                " Country Code Source: {}",
                self.country_code_source.as_i32()
            )?;
        }
        if let Some(ref carrier) = self.preferred_domestic_carrier_code {
            write!(f, " Preferred Domestic Carrier Code: {carrier}")?;
        }
        Ok(())
    }
}

/// An extracted phone number match from free-form text, matching `phonenumbers.PhoneNumberMatch`.
///
/// **Offset convention:** `start` and `end` are **Unicode scalar (`char`) indices** (matching
/// Python `str` codepoint indexing where `end == start + raw_string.chars().count()`), **NOT**
/// UTF-8 byte offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneNumberMatch {
    /// Inclusive Unicode scalar (`char`) start index within the searched text.
    pub start: usize,
    /// Exclusive Unicode scalar (`char`) end index (`start + raw_string.chars().count()`).
    pub end: usize,
    /// Exact matched substring from the original text.
    pub raw_string: String,
    /// Parsed [`PhoneNumber`] corresponding to `raw_string`.
    pub number: PhoneNumber,
}

impl PhoneNumberMatch {
    /// Creates a new [`PhoneNumberMatch`] computing `end` as `start + raw_string.chars().count()`.
    #[inline]
    pub fn new(start: usize, raw_string: String, number: PhoneNumber) -> Self {
        let end = start + raw_string.chars().count();
        Self {
            start,
            end,
            raw_string,
            number,
        }
    }
}

impl fmt::Display for PhoneNumberMatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PhoneNumberMatch [{},{}) {}",
            self.start, self.end, self.raw_string
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    use super::{
        CountryCodeSource, Leniency, MatchType, PhoneNumber, PhoneNumberFormat, PhoneNumberMatch,
        PhoneNumberType, ValidationResult,
    };

    fn hash_of<T: Hash>(value: &T) -> u64 {
        let mut h = DefaultHasher::new();
        value.hash(&mut h);
        h.finish()
    }

    #[test]
    fn enum_discriminants_and_strings_match_upstream() {
        assert_eq!(
            PhoneNumberFormat::from_i32(0),
            Some(PhoneNumberFormat::E164)
        );
        assert_eq!(PhoneNumberFormat::Rfc3966.as_i32(), 3);
        assert_eq!(PhoneNumberFormat::Rfc3966.to_upstream_str(), "RFC3966");
        assert_eq!(PhoneNumberFormat::from_i32(4), None);

        assert_eq!(PhoneNumberType::ALL.len(), 12);
        assert_eq!(
            PhoneNumberType::from_i32(99),
            Some(PhoneNumberType::Unknown)
        );
        assert_eq!(PhoneNumberType::Unknown.to_upstream_str(), "UNKNOWN");
        assert_eq!(PhoneNumberType::FixedLineOrMobile.as_i32(), 2);
        assert_eq!(PhoneNumberType::from_i32(11), None);

        assert_eq!(ValidationResult::IsPossibleLocalOnly.as_i32(), 4);
        assert_eq!(
            ValidationResult::from_i32(5),
            Some(ValidationResult::InvalidLength)
        );
        assert_eq!(
            ValidationResult::InvalidLength.to_upstream_str(),
            "INVALID_LENGTH"
        );

        assert_eq!(MatchType::ExactMatch.as_i32(), 4);
        assert_eq!(MatchType::from_i32(2), Some(MatchType::ShortNsnMatch));
        assert_eq!(
            MatchType::ShortNsnMatch.to_upstream_str(),
            "SHORT_NSN_MATCH"
        );

        assert_eq!(CountryCodeSource::default(), CountryCodeSource::Unspecified);
        assert_eq!(CountryCodeSource::FromNumberWithIdd.as_i32(), 5);
        assert_eq!(CountryCodeSource::FromNumberWithoutPlusSign.as_i32(), 10);
        assert_eq!(CountryCodeSource::FromDefaultCountry.as_i32(), 20);
        assert_eq!(
            CountryCodeSource::from_i32(20).map(CountryCodeSource::to_upstream_str),
            Some("FROM_DEFAULT_COUNTRY")
        );

        assert_eq!(Leniency::default(), Leniency::Valid);
        assert_eq!(Leniency::ExactGrouping.as_i32(), 3);
        assert_eq!(
            Leniency::StrictGrouping.to_upstream_str(),
            "STRICT_GROUPING"
        );
    }

    #[test]
    fn phone_number_eq_and_hash_treat_none_and_false_italian_leading_zero_equally() {
        let mut a = PhoneNumber {
            country_code: Some(1),
            national_number: Some(6_502_530_000),
            italian_leading_zero: None,
            ..PhoneNumber::default()
        };
        let b = PhoneNumber {
            country_code: Some(1),
            national_number: Some(6_502_530_000),
            italian_leading_zero: Some(false),
            ..PhoneNumber::default()
        };
        assert_eq!(a, b);
        assert_eq!(hash_of(&a), hash_of(&b));

        a.italian_leading_zero = Some(true);
        assert_ne!(a, b);
    }

    #[test]
    fn phone_number_display_matches_upstream_python_str() {
        let empty = PhoneNumber::new();
        assert_eq!(
            empty.to_string(),
            "Country Code: None National Number: None"
        );

        let it = PhoneNumber {
            country_code: Some(39),
            national_number: Some(236_618_300),
            italian_leading_zero: Some(true),
            ..PhoneNumber::default()
        };
        assert_eq!(
            it.to_string(),
            "Country Code: 39 National Number: 236618300 Leading Zero(s): True"
        );

        let full = PhoneNumber {
            country_code: Some(1),
            national_number: Some(6_502_530_000),
            extension: Some("123".to_owned()),
            country_code_source: CountryCodeSource::FromNumberWithPlusSign,
            preferred_domestic_carrier_code: Some("99".to_owned()),
            ..PhoneNumber::default()
        };
        assert_eq!(
            full.to_string(),
            "Country Code: 1 National Number: 6502530000 Extension: 123 Country Code Source: 1 Preferred Domestic Carrier Code: 99"
        );
    }

    #[test]
    fn national_significant_number_handles_leading_zeros_zero_and_none() {
        assert_eq!(PhoneNumber::new().national_significant_number(), "");

        let zero_only = PhoneNumber {
            country_code: Some(1),
            national_number: Some(0),
            ..PhoneNumber::default()
        };
        assert_eq!(zero_only.national_significant_number(), "0");

        let it_single = PhoneNumber {
            country_code: Some(39),
            national_number: Some(236_618_300),
            italian_leading_zero: Some(true),
            ..PhoneNumber::default()
        };
        assert_eq!(it_single.national_significant_number(), "0236618300");

        let it_multi = PhoneNumber {
            country_code: Some(39),
            national_number: Some(123),
            italian_leading_zero: Some(true),
            number_of_leading_zeros: Some(3),
            ..PhoneNumber::default()
        };
        assert_eq!(it_multi.national_significant_number(), "000123");

        let capped = PhoneNumber {
            country_code: Some(39),
            national_number: Some(7),
            italian_leading_zero: Some(true),
            number_of_leading_zeros: Some(500),
            ..PhoneNumber::default()
        };
        assert_eq!(capped.national_significant_number(), "00000000007");
    }

    #[test]
    fn phone_number_clear_and_merge_from() {
        let mut target = PhoneNumber {
            country_code: Some(1),
            national_number: Some(6_502_530_000),
            ..PhoneNumber::default()
        };
        let patch = PhoneNumber {
            extension: Some("42".to_owned()),
            country_code_source: CountryCodeSource::FromNumberWithPlusSign,
            ..PhoneNumber::default()
        };
        target.merge_from(&patch);
        assert_eq!(target.country_code, Some(1));
        assert_eq!(target.extension.as_deref(), Some("42"));
        assert_eq!(
            target.country_code_source,
            CountryCodeSource::FromNumberWithPlusSign
        );

        target.clear();
        assert_eq!(target, PhoneNumber::default());
    }

    #[test]
    fn phone_number_match_uses_char_indices() {
        let m = PhoneNumberMatch::new(5, "+90 532 123 4567".to_owned(), PhoneNumber::new());
        assert_eq!(m.start, 5);
        assert_eq!(m.end, 21);
        assert_eq!(m.to_string(), "PhoneNumberMatch [5,21) +90 532 123 4567");

        // Multi-byte Unicode characters count by scalar value, not UTF-8 byte length.
        let m_unicode = PhoneNumberMatch::new(2, "＋１２３".to_owned(), PhoneNumber::new());
        assert_eq!(m_unicode.end, 6);
    }
}
