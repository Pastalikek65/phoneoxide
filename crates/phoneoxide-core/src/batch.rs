//! High-throughput batch parsing, validation, and formatting powered by optional Rayon parallelism.
//!
//! Batches smaller than [`PARALLEL_THRESHOLD`] (`256` items) execute sequentially to avoid
//! thread-pool scheduling overhead, matching the OXIDE Series batching convention.

#[cfg(feature = "rayon")]
use rayon::prelude::*;

use crate::error::NumberParseError;
use crate::formatter;
use crate::parser;
use crate::types::{PhoneNumber, PhoneNumberFormat};
use crate::validator;

/// Minimum batch length before dispatching work across the Rayon thread pool.
pub const PARALLEL_THRESHOLD: usize = 256;

/// Error-handling policy for batch parsing operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchErrorMode {
    /// Convert parse errors into `None` entries in the result vector.
    None,
    /// Abort and return the failing `(index, NumberParseError)`.
    Raise,
}

/// Error-handling policy for batch string formatting operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatErrorMode {
    /// Convert parse errors into `None` entries in the result vector.
    None,
    /// Preserve the original unformatted input string when parsing fails.
    Original,
    /// Abort and return the failing `(index, NumberParseError)`.
    Raise,
}

#[inline]
fn parse_one_opt(
    item: Option<&str>,
    default_region: Option<&str>,
    keep_raw_input: bool,
) -> Result<Option<PhoneNumber>, NumberParseError> {
    match item {
        None => Ok(None),
        Some(s) => parser::parse_with_options(s, default_region, keep_raw_input, true).map(Some),
    }
}

#[inline]
fn validate_one_str(item: Option<&str>, default_region: Option<&str>) -> bool {
    let Some(s) = item else {
        return false;
    };
    parser::parse_with_options(s, default_region, false, true)
        .is_ok_and(|num| validator::is_valid_number(&num))
}

#[inline]
fn format_one_str(
    index: usize,
    item: Option<&str>,
    num_format: PhoneNumberFormat,
    default_region: Option<&str>,
    on_error: FormatErrorMode,
) -> Result<Option<String>, (usize, NumberParseError)> {
    let Some(s) = item else {
        return Ok(None);
    };
    match parser::parse_with_options(s, default_region, false, true) {
        Ok(num) => Ok(Some(formatter::format_number(&num, num_format))),
        Err(err) => match on_error {
            FormatErrorMode::None => Ok(None),
            FormatErrorMode::Original => Ok(Some(s.to_owned())),
            FormatErrorMode::Raise => Err((index, err)),
        },
    }
}

/// Parses a slice of optional phone strings, returning per-item [`Result`] entries.
///
/// Uses Rayon parallelism when the `rayon` feature is enabled and `inputs.len() >= 256`.
pub fn parse_batch(
    inputs: &[Option<&str>],
    default_region: Option<&str>,
    keep_raw_input: bool,
) -> Vec<Result<Option<PhoneNumber>, NumberParseError>> {
    #[cfg(feature = "rayon")]
    if inputs.len() >= PARALLEL_THRESHOLD {
        return inputs
            .par_iter()
            .map(|&item| parse_one_opt(item, default_region, keep_raw_input))
            .collect();
    }

    inputs
        .iter()
        .map(|&item| parse_one_opt(item, default_region, keep_raw_input))
        .collect()
}

/// Leniently parses a slice of optional phone strings, mapping parse errors to `None`.
pub fn parse_batch_lenient(
    inputs: &[Option<&str>],
    default_region: Option<&str>,
    keep_raw_input: bool,
) -> Vec<Option<PhoneNumber>> {
    #[cfg(feature = "rayon")]
    if inputs.len() >= PARALLEL_THRESHOLD {
        return inputs
            .par_iter()
            .map(|&item| {
                parse_one_opt(item, default_region, keep_raw_input)
                    .ok()
                    .flatten()
            })
            .collect();
    }

    inputs
        .iter()
        .map(|&item| {
            parse_one_opt(item, default_region, keep_raw_input)
                .ok()
                .flatten()
        })
        .collect()
}

/// Strictly parses a slice of optional phone strings, returning the first failing
/// `(index, NumberParseError)` if any non-`None` input fails to parse.
pub fn parse_batch_strict(
    inputs: &[Option<&str>],
    default_region: Option<&str>,
    keep_raw_input: bool,
) -> Result<Vec<Option<PhoneNumber>>, (usize, NumberParseError)> {
    #[cfg(feature = "rayon")]
    if inputs.len() >= PARALLEL_THRESHOLD {
        return inputs
            .par_iter()
            .enumerate()
            .map(|(idx, &item)| {
                parse_one_opt(item, default_region, keep_raw_input).map_err(|err| (idx, err))
            })
            .collect();
    }

    inputs
        .iter()
        .enumerate()
        .map(|(idx, &item)| {
            parse_one_opt(item, default_region, keep_raw_input).map_err(|err| (idx, err))
        })
        .collect()
}

/// Parses and validates a slice of optional phone strings directly inside Rust,
/// returning `false` for `None` or unparseable entries.
pub fn validate_strings_batch(inputs: &[Option<&str>], default_region: Option<&str>) -> Vec<bool> {
    #[cfg(feature = "rayon")]
    if inputs.len() >= PARALLEL_THRESHOLD {
        return inputs
            .par_iter()
            .map(|&item| validate_one_str(item, default_region))
            .collect();
    }

    inputs
        .iter()
        .map(|&item| validate_one_str(item, default_region))
        .collect()
}

/// Validates a slice of optional [`PhoneNumber`] references, returning `false` for `None`.
pub fn validate_numbers_batch(inputs: &[Option<&PhoneNumber>]) -> Vec<bool> {
    #[cfg(feature = "rayon")]
    if inputs.len() >= PARALLEL_THRESHOLD {
        return inputs
            .par_iter()
            .map(|&item| item.is_some_and(validator::is_valid_number))
            .collect();
    }

    inputs
        .iter()
        .map(|&item| item.is_some_and(validator::is_valid_number))
        .collect()
}

/// Parses and formats a slice of optional phone strings directly inside Rust according to
/// `on_error` ([`FormatErrorMode`]).
pub fn format_strings_batch(
    inputs: &[Option<&str>],
    num_format: PhoneNumberFormat,
    default_region: Option<&str>,
    on_error: FormatErrorMode,
) -> Result<Vec<Option<String>>, (usize, NumberParseError)> {
    #[cfg(feature = "rayon")]
    if inputs.len() >= PARALLEL_THRESHOLD {
        return inputs
            .par_iter()
            .enumerate()
            .map(|(idx, &item)| format_one_str(idx, item, num_format, default_region, on_error))
            .collect();
    }

    inputs
        .iter()
        .enumerate()
        .map(|(idx, &item)| format_one_str(idx, item, num_format, default_region, on_error))
        .collect()
}

/// Formats a slice of optional [`PhoneNumber`] references into `num_format`.
pub fn format_numbers_batch(
    inputs: &[Option<&PhoneNumber>],
    num_format: PhoneNumberFormat,
) -> Vec<Option<String>> {
    #[cfg(feature = "rayon")]
    if inputs.len() >= PARALLEL_THRESHOLD {
        return inputs
            .par_iter()
            .map(|&item| item.map(|num| formatter::format_number(num, num_format)))
            .collect();
    }

    inputs
        .iter()
        .map(|&item| item.map(|num| formatter::format_number(num, num_format)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        format_numbers_batch, format_strings_batch, parse_batch, parse_batch_lenient,
        parse_batch_strict, validate_numbers_batch, validate_strings_batch, FormatErrorMode,
        PARALLEL_THRESHOLD,
    };
    use crate::types::PhoneNumberFormat;

    #[test]
    fn small_batch_parse_validate_format_paths() {
        let inputs = [
            Some("+1 650 253 0000"),
            None,
            Some("not-a-number"),
            Some("0532 123 45 67"),
        ];

        let raw = parse_batch(&inputs, Some("TR"), false);
        assert!(raw[0].as_ref().is_ok_and(Option::is_some));
        assert!(raw[1].as_ref().is_ok_and(Option::is_none));
        assert!(raw[2].is_err());
        assert!(raw[3].as_ref().is_ok_and(Option::is_some));

        let lenient = parse_batch_lenient(&inputs, Some("TR"), false);
        assert!(lenient[0].is_some());
        assert!(lenient[1].is_none());
        assert!(lenient[2].is_none());
        assert!(lenient[3].is_some());

        let strict_err = parse_batch_strict(&inputs, Some("TR"), false).unwrap_err();
        assert_eq!(strict_err.0, 2);

        let valid_flags = validate_strings_batch(&inputs, Some("TR"));
        assert_eq!(valid_flags, vec![true, false, false, true]);

        let refs: Vec<Option<&_>> = lenient.iter().map(Option::as_ref).collect();
        assert_eq!(
            validate_numbers_batch(&refs),
            vec![true, false, false, true]
        );

        let formatted_none = format_strings_batch(
            &inputs,
            PhoneNumberFormat::E164,
            Some("TR"),
            FormatErrorMode::None,
        )
        .unwrap();
        assert_eq!(
            formatted_none,
            vec![
                Some("+16502530000".to_owned()),
                None,
                None,
                Some("+905321234567".to_owned()),
            ]
        );

        let formatted_orig = format_strings_batch(
            &inputs,
            PhoneNumberFormat::E164,
            Some("TR"),
            FormatErrorMode::Original,
        )
        .unwrap();
        assert_eq!(formatted_orig[2].as_deref(), Some("not-a-number"));

        assert!(format_strings_batch(
            &inputs,
            PhoneNumberFormat::E164,
            Some("TR"),
            FormatErrorMode::Raise,
        )
        .is_err());

        let fmt_nums = format_numbers_batch(&refs, PhoneNumberFormat::E164);
        assert_eq!(fmt_nums, formatted_none);
    }

    #[test]
    fn large_batch_exercises_rayon_threshold() {
        let count = PARALLEL_THRESHOLD + 64;
        let inputs: Vec<Option<&str>> = (0..count)
            .map(|i| {
                if i % 3 == 0 {
                    Some("+1 650 253 0000")
                } else if i % 3 == 1 {
                    Some("+44 20 7946 0000")
                } else {
                    None
                }
            })
            .collect();

        let strict = parse_batch_strict(&inputs, None, false).unwrap();
        assert_eq!(strict.len(), count);
        let flags = validate_strings_batch(&inputs, None);
        assert_eq!(flags.len(), count);
        for (i, flag) in flags.iter().enumerate() {
            assert_eq!(*flag, i % 3 != 2);
        }
    }
}
