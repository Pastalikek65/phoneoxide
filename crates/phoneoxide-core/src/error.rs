//! Error types mirroring upstream `phonenumbers.NumberParseException`.

use thiserror::Error;

/// Error returned when a string cannot be parsed into a [`crate::types::PhoneNumber`].
///
/// The 5 variants and their numeric codes match Google `libphonenumber` and Python
/// `phonenumbers.NumberParseException` (`0..=4`), and [`std::fmt::Display`] formats
/// errors using the exact upstream `"(<code>) <message>"` representation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NumberParseError {
    /// Code `0`: Missing/invalid default region or unrecognised country calling code.
    #[error("(0) {0}")]
    InvalidCountryCode(&'static str),
    /// Code `1`: Input did not look like a viable phone number or had an invalid `phone-context`.
    #[error("(1) {0}")]
    NotANumber(&'static str),
    /// Code `2`: Input had an international dialling prefix (`+` or IDD), but too few digits followed.
    #[error("(2) {0}")]
    TooShortAfterIdd(&'static str),
    /// Code `3`: National significant number had fewer digits than `MIN_LENGTH_FOR_NSN`.
    #[error("(3) {0}")]
    TooShortNsn(&'static str),
    /// Code `4`: Input string or national significant number exceeded maximum length limits.
    #[error("(4) {0}")]
    TooLong(&'static str),
}

impl NumberParseError {
    /// Upstream `NumberParseException.INVALID_COUNTRY_CODE`.
    pub const INVALID_COUNTRY_CODE: i32 = 0;
    /// Upstream `NumberParseException.NOT_A_NUMBER`.
    pub const NOT_A_NUMBER: i32 = 1;
    /// Upstream `NumberParseException.TOO_SHORT_AFTER_IDD`.
    pub const TOO_SHORT_AFTER_IDD: i32 = 2;
    /// Upstream `NumberParseException.TOO_SHORT_NSN`.
    pub const TOO_SHORT_NSN: i32 = 3;
    /// Upstream `NumberParseException.TOO_LONG`.
    pub const TOO_LONG: i32 = 4;

    /// Returns the numeric error type code matching `NumberParseException.error_type`.
    #[inline]
    pub const fn error_type_code(&self) -> i32 {
        match self {
            Self::InvalidCountryCode(_) => Self::INVALID_COUNTRY_CODE,
            Self::NotANumber(_) => Self::NOT_A_NUMBER,
            Self::TooShortAfterIdd(_) => Self::TOO_SHORT_AFTER_IDD,
            Self::TooShortNsn(_) => Self::TOO_SHORT_NSN,
            Self::TooLong(_) => Self::TOO_LONG,
        }
    }

    /// Returns the human-readable error message without the leading `"(code) "` prefix.
    #[inline]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::InvalidCountryCode(msg)
            | Self::NotANumber(msg)
            | Self::TooShortAfterIdd(msg)
            | Self::TooShortNsn(msg)
            | Self::TooLong(msg) => msg,
        }
    }

    /// Constructs a [`NumberParseError`] from an upstream numeric error code and static message.
    #[inline]
    pub const fn from_code_and_message(code: i32, msg: &'static str) -> Option<Self> {
        match code {
            Self::INVALID_COUNTRY_CODE => Some(Self::InvalidCountryCode(msg)),
            Self::NOT_A_NUMBER => Some(Self::NotANumber(msg)),
            Self::TOO_SHORT_AFTER_IDD => Some(Self::TooShortAfterIdd(msg)),
            Self::TOO_SHORT_NSN => Some(Self::TooShortNsn(msg)),
            Self::TOO_LONG => Some(Self::TooLong(msg)),
            _ => None,
        }
    }

    /// Upstream message when no valid default region is supplied and number lacks `+`.
    #[inline]
    pub const fn missing_or_invalid_default_region() -> Self {
        Self::InvalidCountryCode("Missing or invalid default region.")
    }

    /// Upstream message when an extracted country calling code is unknown.
    #[inline]
    pub const fn country_code_not_recognised() -> Self {
        Self::InvalidCountryCode("Country calling code supplied was not recognised.")
    }

    /// Upstream message when digits after `+` still fail to identify a calling code.
    #[inline]
    pub const fn could_not_interpret_after_plus() -> Self {
        Self::InvalidCountryCode("Could not interpret numbers after plus-sign.")
    }

    /// Upstream message when `None` is supplied in Python.
    #[inline]
    pub const fn none_supplied() -> Self {
        Self::NotANumber("The phone number supplied was None.")
    }

    /// Upstream message when input fails the viable phone number check.
    #[inline]
    pub const fn not_a_phone_number() -> Self {
        Self::NotANumber("The string supplied did not seem to be a phone number.")
    }

    /// Upstream message when an RFC 3966 `;phone-context=` value is invalid.
    #[inline]
    pub const fn invalid_phone_context() -> Self {
        Self::NotANumber("The phone-context value is invalid")
    }

    /// Upstream message when digits remaining after IDD or `+` are `<= MIN_LENGTH_FOR_NSN`.
    #[inline]
    pub const fn too_short_after_idd() -> Self {
        Self::TooShortAfterIdd(
            "Phone number had an IDD, but after this was not long enough to be a viable phone number.",
        )
    }

    /// Upstream message when normalized national number is shorter than `MIN_LENGTH_FOR_NSN`.
    #[inline]
    pub const fn too_short_nsn() -> Self {
        Self::TooShortNsn("The string supplied is too short to be a phone number.")
    }

    /// Upstream message when raw input exceeds `MAX_INPUT_STRING_LENGTH`.
    #[inline]
    pub const fn too_long_to_parse() -> Self {
        Self::TooLong("The string supplied was too long to parse.")
    }

    /// Upstream message when normalized national number exceeds `MAX_LENGTH_FOR_NSN`.
    #[inline]
    pub const fn too_long_to_be_phone_number() -> Self {
        Self::TooLong("The string supplied is too long to be a phone number.")
    }
}

#[cfg(test)]
mod tests {
    use super::NumberParseError;

    #[test]
    fn error_codes_and_display_match_upstream() {
        let cases = [
            (
                NumberParseError::missing_or_invalid_default_region(),
                0,
                "(0) Missing or invalid default region.",
            ),
            (
                NumberParseError::country_code_not_recognised(),
                0,
                "(0) Country calling code supplied was not recognised.",
            ),
            (
                NumberParseError::could_not_interpret_after_plus(),
                0,
                "(0) Could not interpret numbers after plus-sign.",
            ),
            (
                NumberParseError::none_supplied(),
                1,
                "(1) The phone number supplied was None.",
            ),
            (
                NumberParseError::not_a_phone_number(),
                1,
                "(1) The string supplied did not seem to be a phone number.",
            ),
            (
                NumberParseError::invalid_phone_context(),
                1,
                "(1) The phone-context value is invalid",
            ),
            (
                NumberParseError::too_short_after_idd(),
                2,
                "(2) Phone number had an IDD, but after this was not long enough to be a viable phone number.",
            ),
            (
                NumberParseError::too_short_nsn(),
                3,
                "(3) The string supplied is too short to be a phone number.",
            ),
            (
                NumberParseError::too_long_to_parse(),
                4,
                "(4) The string supplied was too long to parse.",
            ),
            (
                NumberParseError::too_long_to_be_phone_number(),
                4,
                "(4) The string supplied is too long to be a phone number.",
            ),
        ];

        for (err, expected_code, expected_display) in cases {
            assert_eq!(err.error_type_code(), expected_code);
            assert_eq!(err.to_string(), expected_display);
            assert_eq!(
                NumberParseError::from_code_and_message(expected_code, err.message()),
                Some(err)
            );
        }
        assert_eq!(NumberParseError::from_code_and_message(99, "bad"), None);
    }
}
