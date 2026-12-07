//! Core `PyO3` module functions mirroring `phonenumbers` (`v9.0.45`).

use phoneoxide_core::consts;
use phoneoxide_core::error::NumberParseError;
use phoneoxide_core::formatter;
use phoneoxide_core::metadata;
use phoneoxide_core::parser;
use phoneoxide_core::types::{PhoneNumber as CorePhoneNumber, PhoneNumberFormat, PhoneNumberType};
use phoneoxide_core::validator;
use pyo3::exceptions::{PyException, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PySet, PyString, PyTuple};

use crate::exceptions::to_parse_err;
use crate::types::{extract_phone_number, try_extract_phone_number, PyPhoneNumber};

#[inline]
fn parse_phone_format(num_format: i32) -> PyResult<PhoneNumberFormat> {
    PhoneNumberFormat::from_i32(num_format)
        .ok_or_else(|| PyValueError::new_err(format!("invalid PhoneNumberFormat: {num_format}")))
}

#[inline]
fn parse_phone_type_lenient(num_type: i32) -> PhoneNumberType {
    PhoneNumberType::from_i32(num_type).unwrap_or(PhoneNumberType::Unknown)
}

#[pyfunction]
#[allow(clippy::used_underscore_binding)]
#[pyo3(signature = (number, region = None, keep_raw_input = false, numobj = None, _check_region = true))]
pub(crate) fn parse(
    py: Python<'_>,
    number: Option<&str>,
    region: Option<&str>,
    keep_raw_input: bool,
    numobj: Option<&Bound<'_, PyPhoneNumber>>,
    _check_region: bool,
) -> PyResult<Py<PyPhoneNumber>> {
    let Some(num_str) = number else {
        return Err(to_parse_err(py, &NumberParseError::none_supplied()));
    };

    if let Some(existing) = numobj {
        parser::parse_into(
            num_str,
            region,
            keep_raw_input,
            _check_region,
            &mut existing.borrow_mut().inner,
        )
        .map_err(|e| to_parse_err(py, &e))?;
        return Ok(existing.clone().unbind());
    }

    let mut parsed = CorePhoneNumber::new();
    parser::parse_into(num_str, region, keep_raw_input, _check_region, &mut parsed)
        .map_err(|e| to_parse_err(py, &e))?;
    Py::new(py, PyPhoneNumber::from_core(parsed))
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn is_valid_number(numobj: &Bound<'_, PyAny>) -> PyResult<bool> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::is_valid_number(&num))
}

#[pyfunction]
#[pyo3(signature = (numobj, region_code))]
pub(crate) fn is_valid_number_for_region(
    numobj: &Bound<'_, PyAny>,
    region_code: Option<&str>,
) -> PyResult<bool> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::is_valid_number_for_region(&num, region_code))
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn is_possible_number(numobj: &Bound<'_, PyAny>) -> PyResult<bool> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::is_possible_number(&num))
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn is_possible_number_with_reason(numobj: &Bound<'_, PyAny>) -> PyResult<i32> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::is_possible_number_with_reason(&num).as_i32())
}

#[pyfunction]
#[pyo3(signature = (numobj, numtype))]
pub(crate) fn is_possible_number_for_type(
    numobj: &Bound<'_, PyAny>,
    numtype: i32,
) -> PyResult<bool> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::is_possible_number_for_type(
        &num,
        parse_phone_type_lenient(numtype),
    ))
}

#[pyfunction]
#[pyo3(signature = (numobj, numtype))]
pub(crate) fn is_possible_number_for_type_with_reason(
    numobj: &Bound<'_, PyAny>,
    numtype: i32,
) -> PyResult<i32> {
    let num = extract_phone_number(numobj)?;
    Ok(
        validator::is_possible_number_for_type_with_reason(&num, parse_phone_type_lenient(numtype))
            .as_i32(),
    )
}

#[pyfunction]
#[pyo3(signature = (number, region_dialing_from))]
pub(crate) fn is_possible_number_string(number: &str, region_dialing_from: &str) -> bool {
    parser::is_possible_number_string(number, region_dialing_from)
}

#[pyfunction]
#[pyo3(signature = (numobj, num_format))]
pub(crate) fn format_number(numobj: &Bound<'_, PyAny>, num_format: i32) -> PyResult<String> {
    let num = extract_phone_number(numobj)?;
    let fmt = parse_phone_format(num_format)?;
    Ok(formatter::format_number(&num, fmt))
}

#[pyfunction]
#[pyo3(signature = (numobj, region_calling_from))]
pub(crate) fn format_in_original_format(
    numobj: &Bound<'_, PyAny>,
    region_calling_from: &str,
) -> PyResult<String> {
    let num = extract_phone_number(numobj)?;
    Ok(formatter::format_in_original_format(
        &num,
        region_calling_from,
    ))
}

#[pyfunction]
#[pyo3(signature = (numobj, region_calling_from))]
pub(crate) fn format_out_of_country_calling_number(
    numobj: &Bound<'_, PyAny>,
    region_calling_from: &str,
) -> PyResult<String> {
    let num = extract_phone_number(numobj)?;
    Ok(formatter::format_out_of_country_calling_number(
        &num,
        region_calling_from,
    ))
}

#[pyfunction]
#[pyo3(signature = (numobj, region_calling_from))]
pub(crate) fn format_out_of_country_keeping_alpha_chars(
    numobj: &Bound<'_, PyAny>,
    region_calling_from: &str,
) -> PyResult<String> {
    let num = extract_phone_number(numobj)?;
    Ok(formatter::format_out_of_country_keeping_alpha_chars(
        &num,
        region_calling_from,
    ))
}

#[pyfunction]
#[pyo3(signature = (numobj, carrier_code))]
pub(crate) fn format_national_number_with_carrier_code(
    numobj: &Bound<'_, PyAny>,
    carrier_code: &str,
) -> PyResult<String> {
    let num = extract_phone_number(numobj)?;
    Ok(formatter::format_national_number_with_carrier_code(
        &num,
        carrier_code,
    ))
}

#[pyfunction]
#[pyo3(signature = (numobj, fallback_carrier_code))]
pub(crate) fn format_national_number_with_preferred_carrier_code(
    numobj: &Bound<'_, PyAny>,
    fallback_carrier_code: &str,
) -> PyResult<String> {
    let num = extract_phone_number(numobj)?;
    Ok(formatter::format_national_number_with_preferred_carrier_code(&num, fallback_carrier_code))
}

#[pyfunction]
#[pyo3(signature = (numobj, region_calling_from, with_formatting))]
pub(crate) fn format_number_for_mobile_dialing(
    numobj: &Bound<'_, PyAny>,
    region_calling_from: &str,
    with_formatting: bool,
) -> PyResult<String> {
    let num = extract_phone_number(numobj)?;
    Ok(formatter::format_number_for_mobile_dialing(
        &num,
        region_calling_from,
        with_formatting,
    ))
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn number_type(numobj: &Bound<'_, PyAny>) -> PyResult<i32> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::number_type(&num).as_i32())
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn region_code_for_number(numobj: &Bound<'_, PyAny>) -> PyResult<Option<&'static str>> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::region_code_for_number(&num))
}

#[pyfunction]
#[pyo3(signature = (country_code))]
pub(crate) fn region_code_for_country_code(country_code: i32) -> &'static str {
    u16::try_from(country_code).map_or(
        metadata::UNKNOWN_REGION,
        metadata::region_code_for_country_code,
    )
}

#[pyfunction]
#[pyo3(signature = (country_code))]
pub(crate) fn region_codes_for_country_code(
    py: Python<'_>,
    country_code: i32,
) -> PyResult<Bound<'_, PyTuple>> {
    let Ok(cc) = u16::try_from(country_code) else {
        return Ok(PyTuple::empty(py));
    };
    let codes: Vec<&'static str> = metadata::region_codes_for_country_code(cc).collect();
    PyTuple::new(py, codes)
}

#[pyfunction]
#[pyo3(signature = (region_code))]
pub(crate) fn country_code_for_region(region_code: Option<&str>) -> i32 {
    if !validator::is_valid_region_code(region_code) {
        return 0;
    }
    region_code.map_or(0, |code| i32::from(metadata::country_code_for_region(code)))
}

#[pyfunction]
#[pyo3(signature = (region_code))]
pub(crate) fn country_code_for_valid_region(region_code: &str) -> PyResult<i32> {
    metadata::territory_by_region(region_code)
        .map(|meta| i32::from(meta.country_code))
        .ok_or_else(|| PyException::new_err(format!("Invalid region code {region_code}")))
}

#[pyfunction]
#[pyo3(signature = (country_code))]
pub(crate) fn country_mobile_token(country_code: i32) -> &'static str {
    consts::country_mobile_token(country_code)
}

#[pyfunction]
#[pyo3(signature = (num1, num2))]
pub(crate) fn is_number_match(num1: &Bound<'_, PyAny>, num2: &Bound<'_, PyAny>) -> PyResult<i32> {
    let p1 = try_extract_phone_number(num1);
    let p2 = try_extract_phone_number(num2);

    let result = match (p1, p2) {
        (Some(a), Some(b)) => validator::is_number_match(&a, &b),
        (Some(a), None) => {
            let s2 = num2
                .downcast::<PyString>()
                .map_err(|_| {
                    PyTypeError::new_err(
                        "is_number_match arguments must be PhoneNumber, FrozenPhoneNumber, or str",
                    )
                })?
                .to_cow()?;
            validator::is_number_match_mixed(&a, &s2)
        }
        (None, Some(b)) => {
            let s1 = num1
                .downcast::<PyString>()
                .map_err(|_| {
                    PyTypeError::new_err(
                        "is_number_match arguments must be PhoneNumber, FrozenPhoneNumber, or str",
                    )
                })?
                .to_cow()?;
            validator::is_number_match_mixed(&b, &s1)
        }
        (None, None) => {
            let s1 = num1
                .downcast::<PyString>()
                .map_err(|_| {
                    PyTypeError::new_err(
                        "is_number_match arguments must be PhoneNumber, FrozenPhoneNumber, or str",
                    )
                })?
                .to_cow()?;
            let s2 = num2
                .downcast::<PyString>()
                .map_err(|_| {
                    PyTypeError::new_err(
                        "is_number_match arguments must be PhoneNumber, FrozenPhoneNumber, or str",
                    )
                })?
                .to_cow()?;
            validator::is_number_match_str(&s1, &s2)
        }
    };
    Ok(result.as_i32())
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn is_number_geographical(numobj: &Bound<'_, PyAny>) -> PyResult<bool> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::is_number_geographical(&num))
}

#[pyfunction]
#[pyo3(signature = (num_type, country_code))]
pub(crate) fn is_number_type_geographical(num_type: i32, country_code: i32) -> bool {
    validator::is_number_type_geographical(parse_phone_type_lenient(num_type), country_code)
}

#[pyfunction]
#[pyo3(signature = (region_code))]
pub(crate) fn is_nanpa_country(region_code: Option<&str>) -> bool {
    validator::is_nanpa_country(region_code)
}

#[pyfunction]
#[pyo3(signature = (number))]
pub(crate) fn is_alpha_number(number: &str) -> bool {
    validator::is_alpha_number(number)
}

#[pyfunction]
#[pyo3(signature = (region_code))]
pub(crate) fn is_mobile_number_portable_region(region_code: &str) -> bool {
    validator::is_mobile_number_portable_region(region_code)
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn can_be_internationally_dialled(numobj: &Bound<'_, PyAny>) -> PyResult<bool> {
    let num = extract_phone_number(numobj)?;
    Ok(validator::can_be_internationally_dialled(&num))
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn truncate_too_long_number(numobj: &Bound<'_, PyPhoneNumber>) -> bool {
    validator::truncate_too_long_number(&mut numobj.borrow_mut().inner)
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn length_of_geographical_area_code(numobj: &Bound<'_, PyAny>) -> PyResult<usize> {
    let num = extract_phone_number(numobj)?;
    Ok(formatter::length_of_geographical_area_code(&num))
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn length_of_national_destination_code(numobj: &Bound<'_, PyAny>) -> PyResult<usize> {
    let num = extract_phone_number(numobj)?;
    Ok(formatter::length_of_national_destination_code(&num))
}

#[pyfunction]
#[pyo3(signature = (region_code, strip_non_digits))]
pub(crate) fn ndd_prefix_for_region(
    region_code: Option<&str>,
    strip_non_digits: bool,
) -> Option<String> {
    formatter::ndd_prefix_for_region(region_code, strip_non_digits)
}

#[pyfunction]
#[pyo3(signature = (numobj))]
pub(crate) fn national_significant_number(numobj: &Bound<'_, PyAny>) -> PyResult<String> {
    let num = extract_phone_number(numobj)?;
    Ok(num.national_significant_number())
}

#[pyfunction]
#[pyo3(signature = (region_code))]
pub(crate) fn example_number(region_code: &str) -> Option<PyPhoneNumber> {
    validator::example_number(region_code).map(PyPhoneNumber::from_core)
}

#[pyfunction]
#[pyo3(signature = (region_code, num_type))]
pub(crate) fn example_number_for_type(
    region_code: Option<&str>,
    num_type: i32,
) -> Option<PyPhoneNumber> {
    let parsed_type = parse_phone_type_lenient(num_type);
    match region_code {
        None => {
            validator::example_number_anywhere_for_type(parsed_type).map(PyPhoneNumber::from_core)
        }
        Some(reg) => {
            validator::example_number_for_type(reg, parsed_type).map(PyPhoneNumber::from_core)
        }
    }
}

#[pyfunction]
#[pyo3(signature = (country_calling_code))]
pub(crate) fn example_number_for_non_geo_entity(
    country_calling_code: i32,
) -> Option<PyPhoneNumber> {
    validator::example_number_for_non_geo_entity(country_calling_code).map(PyPhoneNumber::from_core)
}

#[pyfunction]
#[pyo3(signature = (region_code))]
pub(crate) fn invalid_example_number(region_code: &str) -> Option<PyPhoneNumber> {
    validator::invalid_example_number(region_code).map(PyPhoneNumber::from_core)
}

#[pyfunction]
#[pyo3(signature = (number, keep_non_digits = false))]
pub(crate) fn normalize_digits_only(number: &str, keep_non_digits: bool) -> String {
    consts::normalize_digits(number, keep_non_digits)
}

#[pyfunction]
#[pyo3(signature = (number))]
pub(crate) fn normalize_diallable_chars_only(number: &str) -> String {
    consts::normalize_diallable_chars_only(number)
}

#[pyfunction]
#[pyo3(signature = (number))]
pub(crate) fn convert_alpha_characters_in_number(number: &str) -> String {
    consts::convert_alpha_characters_in_number(number)
}

#[pyfunction]
pub(crate) fn supported_calling_codes(py: Python<'_>) -> PyResult<Bound<'_, PySet>> {
    let codes: Vec<i32> = metadata::COUNTRY_CODE_INDEX
        .iter()
        .map(|&(cc, _)| i32::from(cc))
        .collect();
    PySet::new(py, codes)
}

#[pyfunction]
#[pyo3(signature = (region_code))]
pub(crate) fn supported_types_for_region<'py>(
    py: Python<'py>,
    region_code: &str,
) -> PyResult<Bound<'py, PySet>> {
    let types: Vec<i32> = validator::supported_types_for_region(region_code)
        .into_iter()
        .map(PhoneNumberType::as_i32)
        .collect();
    PySet::new(py, types)
}

#[pyfunction]
#[pyo3(signature = (country_code))]
pub(crate) fn supported_types_for_non_geo_entity(
    py: Python<'_>,
    country_code: i32,
) -> PyResult<Bound<'_, PySet>> {
    let types: Vec<i32> = validator::supported_types_for_non_geo_entity(country_code)
        .into_iter()
        .map(PhoneNumberType::as_i32)
        .collect();
    PySet::new(py, types)
}
