#![forbid(unsafe_code)]
//! `PyO3` (`abi3-py39`) native extension module `_phoneoxide`.

mod batch;
mod exceptions;
mod functions;
mod types;

use phoneoxide_core::metadata;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFrozenSet, PyTuple};

use crate::types::{
    PyAsYouTypeFormatter, PyFrozenPhoneNumber, PyPhoneNumber, PyPhoneNumberMatch,
    PyPhoneNumberMatcher,
};

fn register_constants(py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("METADATA_VERSION", metadata::METADATA_VERSION)?;
    m.add("UNKNOWN_REGION", metadata::UNKNOWN_REGION)?;
    m.add(
        "REGION_CODE_FOR_NON_GEO_ENTITY",
        metadata::REGION_CODE_FOR_NON_GEO_ENTITY,
    )?;

    let supported_regions = PyFrozenSet::new(py, metadata::supported_regions())?;
    m.add("SUPPORTED_REGIONS", supported_regions)?;

    let non_geo_codes: Vec<i32> = metadata::NON_GEO_INDEX
        .iter()
        .map(|&(cc, _)| i32::from(cc))
        .collect();
    m.add(
        "COUNTRY_CODES_FOR_NON_GEO_REGIONS",
        PyFrozenSet::new(py, non_geo_codes)?,
    )?;

    let cc_to_regions = PyDict::new(py);
    for &(cc, _) in metadata::COUNTRY_CODE_INDEX {
        let regions: Vec<&'static str> = metadata::region_codes_for_country_code(cc).collect();
        cc_to_regions.set_item(i32::from(cc), PyTuple::new(py, regions)?)?;
    }
    m.add("COUNTRY_CODE_TO_REGION_CODE", cc_to_regions)?;
    Ok(())
}

fn register_core_functions(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(functions::parse, m)?)?;
    m.add_function(wrap_pyfunction!(functions::is_valid_number, m)?)?;
    m.add_function(wrap_pyfunction!(functions::is_valid_number_for_region, m)?)?;
    m.add_function(wrap_pyfunction!(functions::is_possible_number, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::is_possible_number_with_reason,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::is_possible_number_for_type, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::is_possible_number_for_type_with_reason,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::is_possible_number_string, m)?)?;
    m.add_function(wrap_pyfunction!(functions::format_number, m)?)?;
    m.add_function(wrap_pyfunction!(functions::format_in_original_format, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::format_out_of_country_calling_number,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        functions::format_out_of_country_keeping_alpha_chars,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        functions::format_national_number_with_carrier_code,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        functions::format_national_number_with_preferred_carrier_code,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        functions::format_number_for_mobile_dialing,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::number_type, m)?)?;
    m.add_function(wrap_pyfunction!(functions::region_code_for_number, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::region_code_for_country_code,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        functions::region_codes_for_country_code,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::country_code_for_region, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::country_code_for_valid_region,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::country_mobile_token, m)?)?;
    m.add_function(wrap_pyfunction!(functions::is_number_match, m)?)?;
    m.add_function(wrap_pyfunction!(functions::is_number_geographical, m)?)?;
    m.add_function(wrap_pyfunction!(functions::is_number_type_geographical, m)?)?;
    m.add_function(wrap_pyfunction!(functions::is_nanpa_country, m)?)?;
    m.add_function(wrap_pyfunction!(functions::is_alpha_number, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::is_mobile_number_portable_region,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        functions::can_be_internationally_dialled,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::truncate_too_long_number, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::length_of_geographical_area_code,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        functions::length_of_national_destination_code,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::ndd_prefix_for_region, m)?)?;
    m.add_function(wrap_pyfunction!(functions::national_significant_number, m)?)?;
    m.add_function(wrap_pyfunction!(functions::example_number, m)?)?;
    m.add_function(wrap_pyfunction!(functions::example_number_for_type, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::example_number_for_non_geo_entity,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::invalid_example_number, m)?)?;
    m.add_function(wrap_pyfunction!(functions::normalize_digits_only, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::normalize_diallable_chars_only,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(
        functions::convert_alpha_characters_in_number,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(functions::supported_calling_codes, m)?)?;
    m.add_function(wrap_pyfunction!(functions::supported_types_for_region, m)?)?;
    m.add_function(wrap_pyfunction!(
        functions::supported_types_for_non_geo_entity,
        m
    )?)?;
    Ok(())
}

#[pymodule(name = "_phoneoxide")]
fn phoneoxide(py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    register_constants(py, m)?;

    m.add_class::<PyPhoneNumber>()?;
    m.add_class::<PyFrozenPhoneNumber>()?;
    m.add_class::<PyPhoneNumberMatch>()?;
    m.add_class::<PyPhoneNumberMatcher>()?;
    m.add_class::<PyAsYouTypeFormatter>()?;

    register_core_functions(m)?;

    m.add_function(wrap_pyfunction!(batch::parse_batch, m)?)?;
    m.add_function(wrap_pyfunction!(batch::validate_batch, m)?)?;
    m.add_function(wrap_pyfunction!(batch::format_batch, m)?)?;
    m.add_function(wrap_pyfunction!(batch::normalize_e164_batch, m)?)?;

    Ok(())
}
