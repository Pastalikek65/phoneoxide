//! GIL-free Rayon batch APIs (`parse_batch`, `validate_batch`, `format_batch`,
//! `normalize_e164_batch`).

use phoneoxide_core::batch::{self, BatchErrorMode, FormatErrorMode, PARALLEL_THRESHOLD};
use phoneoxide_core::error::NumberParseError;
use phoneoxide_core::formatter;
use phoneoxide_core::parser;
use phoneoxide_core::types::{PhoneNumber as CorePhoneNumber, PhoneNumberFormat};
use phoneoxide_core::validator;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyBytes, PyList, PyString};
use rayon::prelude::*;

use crate::exceptions::to_parse_err;
use crate::types::{try_extract_phone_number, PyPhoneNumber};

fn reject_bare_string_or_bytes(inputs: &Bound<'_, PyAny>) -> PyResult<()> {
    if inputs.is_instance_of::<PyString>()
        || inputs.is_instance_of::<PyBytes>()
        || inputs.is_instance_of::<PyByteArray>()
    {
        return Err(PyTypeError::new_err(
            "inputs must be a sequence or iterable of phone values, not a bare str or bytes",
        ));
    }
    Ok(())
}

fn parse_batch_error_mode(on_error: &str) -> PyResult<BatchErrorMode> {
    match on_error {
        "none" => Ok(BatchErrorMode::None),
        "raise" => Ok(BatchErrorMode::Raise),
        other => Err(PyValueError::new_err(format!(
            "invalid on_error mode {other:?}; expected 'none' or 'raise'"
        ))),
    }
}

fn parse_format_error_mode(on_error: &str) -> PyResult<FormatErrorMode> {
    match on_error {
        "none" => Ok(FormatErrorMode::None),
        "original" => Ok(FormatErrorMode::Original),
        "raise" => Ok(FormatErrorMode::Raise),
        other => Err(PyValueError::new_err(format!(
            "invalid on_error mode {other:?}; expected 'none', 'original', or 'raise'"
        ))),
    }
}

fn parse_phone_format(num_format: i32) -> PyResult<PhoneNumberFormat> {
    PhoneNumberFormat::from_i32(num_format)
        .ok_or_else(|| PyValueError::new_err(format!("invalid PhoneNumberFormat: {num_format}")))
}

enum MixedBatchItem {
    None,
    Str(String),
    Number(CorePhoneNumber),
}

enum ExtractedInputs {
    Strings(Vec<Option<String>>),
    Mixed(Vec<MixedBatchItem>),
}

fn extract_string_inputs(inputs: &Bound<'_, PyAny>) -> PyResult<Vec<Option<String>>> {
    reject_bare_string_or_bytes(inputs)?;
    let iter = inputs.try_iter()?;
    let cap = inputs.len().unwrap_or(0);
    let mut out = Vec::with_capacity(cap);
    for item in iter {
        let elem = item?;
        if elem.is_none() {
            out.push(None);
        } else if let Ok(s) = elem.downcast::<PyString>() {
            out.push(Some(s.to_cow()?.into_owned()));
        } else {
            return Err(PyTypeError::new_err(
                "parse_batch elements must be str or None",
            ));
        }
    }
    Ok(out)
}

fn extract_mixed_inputs(inputs: &Bound<'_, PyAny>) -> PyResult<ExtractedInputs> {
    reject_bare_string_or_bytes(inputs)?;
    let iter = inputs.try_iter()?;
    let cap = inputs.len().unwrap_or(0);
    let mut strings: Vec<Option<String>> = Vec::with_capacity(cap);
    let mut mixed: Option<Vec<MixedBatchItem>> = None;

    for item in iter {
        let elem = item?;
        if let Some(ref mut vec) = mixed {
            if elem.is_none() {
                vec.push(MixedBatchItem::None);
            } else if let Ok(s) = elem.downcast::<PyString>() {
                vec.push(MixedBatchItem::Str(s.to_cow()?.into_owned()));
            } else if let Some(num) = try_extract_phone_number(&elem) {
                vec.push(MixedBatchItem::Number(num));
            } else {
                return Err(PyTypeError::new_err(
                    "batch elements must be str, PhoneNumber, FrozenPhoneNumber, or None",
                ));
            }
        } else if elem.is_none() {
            strings.push(None);
        } else if let Ok(s) = elem.downcast::<PyString>() {
            strings.push(Some(s.to_cow()?.into_owned()));
        } else if let Some(num) = try_extract_phone_number(&elem) {
            let mut vec = Vec::with_capacity(cap.max(strings.len() + 1));
            for prev in strings.drain(..) {
                vec.push(match prev {
                    None => MixedBatchItem::None,
                    Some(s) => MixedBatchItem::Str(s),
                });
            }
            vec.push(MixedBatchItem::Number(num));
            mixed = Some(vec);
        } else {
            return Err(PyTypeError::new_err(
                "batch elements must be str, PhoneNumber, FrozenPhoneNumber, or None",
            ));
        }
    }

    match mixed {
        Some(vec) => Ok(ExtractedInputs::Mixed(vec)),
        None => Ok(ExtractedInputs::Strings(strings)),
    }
}

#[inline]
fn validate_mixed_item(item: &MixedBatchItem, default_region: Option<&str>) -> bool {
    match item {
        MixedBatchItem::None => false,
        MixedBatchItem::Str(s) => parser::parse_with_options(s, default_region, false, true)
            .is_ok_and(|num| validator::is_valid_number(&num)),
        MixedBatchItem::Number(num) => validator::is_valid_number(num),
    }
}

#[inline]
fn format_mixed_item(
    idx: usize,
    item: &MixedBatchItem,
    num_format: PhoneNumberFormat,
    default_region: Option<&str>,
    mode: FormatErrorMode,
) -> Result<Option<String>, (usize, NumberParseError)> {
    match item {
        MixedBatchItem::None => Ok(None),
        MixedBatchItem::Number(num) => Ok(Some(formatter::format_number(num, num_format))),
        MixedBatchItem::Str(s) => {
            match parser::parse_with_options(s, default_region, false, true) {
                Ok(num) => Ok(Some(formatter::format_number(&num, num_format))),
                Err(err) => match mode {
                    FormatErrorMode::None => Ok(None),
                    FormatErrorMode::Original => Ok(Some(s.clone())),
                    FormatErrorMode::Raise => Err((idx, err)),
                },
            }
        }
    }
}

/// Parses an iterable of optional phone strings in parallel without holding the GIL.
#[pyfunction]
#[pyo3(signature = (inputs, region = None, *, keep_raw_input = false, on_error = "none"))]
pub(crate) fn parse_batch<'py>(
    py: Python<'py>,
    inputs: &Bound<'py, PyAny>,
    region: Option<&str>,
    keep_raw_input: bool,
    on_error: &str,
) -> PyResult<Bound<'py, PyList>> {
    let mode = parse_batch_error_mode(on_error)?;
    let extracted = extract_string_inputs(inputs)?;

    let parsed: Result<Vec<Option<CorePhoneNumber>>, (usize, NumberParseError)> =
        py.allow_threads(|| {
            let refs: Vec<Option<&str>> = extracted.iter().map(Option::as_deref).collect();
            match mode {
                BatchErrorMode::None => {
                    Ok(batch::parse_batch_lenient(&refs, region, keep_raw_input))
                }
                BatchErrorMode::Raise => batch::parse_batch_strict(&refs, region, keep_raw_input),
            }
        });

    let results = match parsed {
        Ok(vec) => vec,
        Err((_idx, err)) => return Err(to_parse_err(py, &err)),
    };

    let py_items: Vec<Option<PyPhoneNumber>> = results
        .into_iter()
        .map(|opt| opt.map(PyPhoneNumber::from_core))
        .collect();
    PyList::new(py, py_items)
}

/// Validates an iterable of strings, `PhoneNumber`, `FrozenPhoneNumber`, or `None` in parallel
/// without holding the GIL. Pure string batches avoid allocating Python `PhoneNumber` objects.
#[pyfunction]
#[pyo3(signature = (inputs, region = None))]
pub(crate) fn validate_batch<'py>(
    py: Python<'py>,
    inputs: &Bound<'py, PyAny>,
    region: Option<&str>,
) -> PyResult<Bound<'py, PyList>> {
    let extracted = extract_mixed_inputs(inputs)?;

    let flags: Vec<bool> = py.allow_threads(|| match extracted {
        ExtractedInputs::Strings(ref strs) => {
            let refs: Vec<Option<&str>> = strs.iter().map(Option::as_deref).collect();
            batch::validate_strings_batch(&refs, region)
        }
        ExtractedInputs::Mixed(ref items) => {
            if items.len() >= PARALLEL_THRESHOLD {
                items
                    .par_iter()
                    .map(|item| validate_mixed_item(item, region))
                    .collect()
            } else {
                items
                    .iter()
                    .map(|item| validate_mixed_item(item, region))
                    .collect()
            }
        }
    });

    PyList::new(py, flags)
}

fn format_batch_impl<'py>(
    py: Python<'py>,
    inputs: &Bound<'py, PyAny>,
    fmt: PhoneNumberFormat,
    region: Option<&str>,
    mode: FormatErrorMode,
) -> PyResult<Bound<'py, PyList>> {
    let extracted = extract_mixed_inputs(inputs)?;

    let formatted: Result<Vec<Option<String>>, (usize, NumberParseError)> =
        py.allow_threads(|| match extracted {
            ExtractedInputs::Strings(ref strs) => {
                let refs: Vec<Option<&str>> = strs.iter().map(Option::as_deref).collect();
                batch::format_strings_batch(&refs, fmt, region, mode)
            }
            ExtractedInputs::Mixed(ref items) => {
                if items.len() >= PARALLEL_THRESHOLD {
                    items
                        .par_iter()
                        .enumerate()
                        .map(|(idx, item)| format_mixed_item(idx, item, fmt, region, mode))
                        .collect()
                } else {
                    items
                        .iter()
                        .enumerate()
                        .map(|(idx, item)| format_mixed_item(idx, item, fmt, region, mode))
                        .collect()
                }
            }
        });

    match formatted {
        Ok(vec) => PyList::new(py, vec),
        Err((_idx, err)) => Err(to_parse_err(py, &err)),
    }
}

/// Formats an iterable of strings, `PhoneNumber`, `FrozenPhoneNumber`, or `None` into
/// `num_format` in parallel without holding the GIL.
#[pyfunction]
#[pyo3(signature = (inputs, num_format, region = None, *, on_error = "none"))]
pub(crate) fn format_batch<'py>(
    py: Python<'py>,
    inputs: &Bound<'py, PyAny>,
    num_format: i32,
    region: Option<&str>,
    on_error: &str,
) -> PyResult<Bound<'py, PyList>> {
    let fmt = parse_phone_format(num_format)?;
    let mode = parse_format_error_mode(on_error)?;
    format_batch_impl(py, inputs, fmt, region, mode)
}

/// Normalizes an iterable of strings, `PhoneNumber`, `FrozenPhoneNumber`, or `None` directly to
/// E.164 strings in parallel without holding the GIL.
#[pyfunction]
#[pyo3(signature = (inputs, region = None, *, on_error = "none"))]
pub(crate) fn normalize_e164_batch<'py>(
    py: Python<'py>,
    inputs: &Bound<'py, PyAny>,
    region: Option<&str>,
    on_error: &str,
) -> PyResult<Bound<'py, PyList>> {
    let mode = parse_format_error_mode(on_error)?;
    format_batch_impl(py, inputs, PhoneNumberFormat::E164, region, mode)
}
