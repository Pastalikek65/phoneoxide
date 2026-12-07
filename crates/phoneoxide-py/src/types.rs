//! `PyO3` classes mirroring `PhoneNumber`, `FrozenPhoneNumber`, `PhoneNumberMatch`,
//! `PhoneNumberMatcher`, and `AsYouTypeFormatter`.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use phoneoxide_core::as_you_type::AsYouTypeFormatter as CoreAsYouTypeFormatter;
use phoneoxide_core::matcher::PhoneNumberMatcher as CorePhoneNumberMatcher;
use phoneoxide_core::types::{
    CountryCodeSource, Leniency, PhoneNumber as CorePhoneNumber,
    PhoneNumberMatch as CorePhoneNumberMatch,
};
use pyo3::basic::CompareOp;
use pyo3::exceptions::{PyStopIteration, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyString;

const IMMUTABLE_MSG: &str = "Can't modify immutable instance";

type ReduceState = (
    Option<i32>,
    Option<u64>,
    Option<String>,
    Option<bool>,
    Option<i32>,
    Option<String>,
    i32,
    Option<String>,
);

/// Extracts a cloned [`CorePhoneNumber`] from either `PhoneNumber` or `FrozenPhoneNumber`.
pub(crate) fn extract_phone_number(obj: &Bound<'_, PyAny>) -> PyResult<CorePhoneNumber> {
    if let Ok(pn) = obj.downcast::<PyPhoneNumber>() {
        return Ok(pn.borrow().inner.clone());
    }
    if let Ok(fpn) = obj.downcast::<PyFrozenPhoneNumber>() {
        return Ok(fpn.get().inner.clone());
    }
    Err(PyTypeError::new_err(
        "expected a PhoneNumber or FrozenPhoneNumber instance",
    ))
}

/// Attempts to extract a [`CorePhoneNumber`] without raising an error for unrelated types.
pub(crate) fn try_extract_phone_number(obj: &Bound<'_, PyAny>) -> Option<CorePhoneNumber> {
    if let Ok(pn) = obj.downcast::<PyPhoneNumber>() {
        return Some(pn.borrow().inner.clone());
    }
    if let Ok(fpn) = obj.downcast::<PyFrozenPhoneNumber>() {
        return Some(fpn.get().inner.clone());
    }
    None
}

fn parse_country_code_source(value: Option<i32>) -> PyResult<CountryCodeSource> {
    match value {
        None => Ok(CountryCodeSource::Unspecified),
        Some(v) => CountryCodeSource::from_i32(v)
            .ok_or_else(|| PyValueError::new_err(format!("Invalid CountryCodeSource value: {v}"))),
    }
}

fn format_opt_str_repr(py: Python<'_>, value: Option<&str>) -> PyResult<String> {
    match value {
        None => Ok("None".to_owned()),
        Some(s) => Ok(PyString::new(py, s).repr()?.to_cow()?.into_owned()),
    }
}

fn format_opt_i32(value: Option<i32>) -> String {
    value.map_or_else(|| "None".to_owned(), |v| v.to_string())
}

fn format_opt_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "None".to_owned(), |v| v.to_string())
}

fn format_opt_bool(value: Option<bool>) -> &'static str {
    match value {
        None => "None",
        Some(true) => "True",
        Some(false) => "False",
    }
}

pub(crate) fn format_phone_repr(
    py: Python<'_>,
    type_name: &str,
    inner: &CorePhoneNumber,
) -> PyResult<String> {
    let ext_repr = format_opt_str_repr(py, inner.extension.as_deref())?;
    let carrier_repr = format_opt_str_repr(py, inner.preferred_domestic_carrier_code.as_deref())?;
    Ok(format!(
        "{type_name}(country_code={}, national_number={}, extension={ext_repr}, \
         italian_leading_zero={}, number_of_leading_zeros={}, \
         country_code_source={}, preferred_domestic_carrier_code={carrier_repr})",
        format_opt_i32(inner.country_code),
        format_opt_u64(inner.national_number),
        format_opt_bool(inner.italian_leading_zero),
        format_opt_i32(inner.number_of_leading_zeros),
        inner.country_code_source.as_i32(),
    ))
}

fn reduce_state(inner: &CorePhoneNumber) -> ReduceState {
    (
        inner.country_code,
        inner.national_number,
        inner.extension.clone(),
        inner.italian_leading_zero,
        inner.number_of_leading_zeros,
        inner.raw_input.clone(),
        inner.country_code_source.as_i32(),
        inner.preferred_domestic_carrier_code.clone(),
    )
}

fn richcmp_phone_number(
    py: Python<'_>,
    lhs: &CorePhoneNumber,
    other: &Bound<'_, PyAny>,
    op: CompareOp,
) -> PyResult<Py<PyAny>> {
    match op {
        CompareOp::Eq => {
            if let Some(rhs) = try_extract_phone_number(other) {
                Ok((lhs == &rhs)
                    .into_pyobject(py)?
                    .to_owned()
                    .into_any()
                    .unbind())
            } else {
                Ok(py.NotImplemented())
            }
        }
        CompareOp::Ne => {
            if let Some(rhs) = try_extract_phone_number(other) {
                Ok((lhs != &rhs)
                    .into_pyobject(py)?
                    .to_owned()
                    .into_any()
                    .unbind())
            } else {
                Ok(py.NotImplemented())
            }
        }
        CompareOp::Lt | CompareOp::Le | CompareOp::Gt | CompareOp::Ge => Ok(py.NotImplemented()),
    }
}

/// Mutable international telephone number mirroring `phonenumbers.PhoneNumber`.
#[pyclass(name = "PhoneNumber", module = "phoneoxide._phoneoxide", subclass)]
#[derive(Debug, Clone)]
pub struct PyPhoneNumber {
    pub(crate) inner: CorePhoneNumber,
}

impl PyPhoneNumber {
    #[inline]
    pub(crate) const fn from_core(inner: CorePhoneNumber) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyPhoneNumber {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        country_code = None,
        national_number = None,
        extension = None,
        italian_leading_zero = None,
        number_of_leading_zeros = None,
        raw_input = None,
        country_code_source = Some(0),
        preferred_domestic_carrier_code = None
    ))]
    fn new(
        country_code: Option<i32>,
        national_number: Option<u64>,
        extension: Option<String>,
        italian_leading_zero: Option<&Bound<'_, PyAny>>,
        number_of_leading_zeros: Option<i32>,
        raw_input: Option<String>,
        country_code_source: Option<i32>,
        preferred_domestic_carrier_code: Option<String>,
    ) -> PyResult<Self> {
        let ilz = match italian_leading_zero {
            None => None,
            Some(obj) if obj.is_none() => None,
            Some(obj) => Some(obj.is_truthy()?),
        };
        let ccs = parse_country_code_source(country_code_source)?;
        Ok(Self {
            inner: CorePhoneNumber {
                country_code,
                national_number,
                extension,
                italian_leading_zero: ilz,
                number_of_leading_zeros,
                raw_input,
                country_code_source: ccs,
                preferred_domestic_carrier_code,
            },
        })
    }

    #[getter]
    fn country_code(&self) -> Option<i32> {
        self.inner.country_code
    }

    #[setter]
    fn set_country_code(&mut self, value: Option<i32>) {
        self.inner.country_code = value;
    }

    #[getter]
    fn national_number(&self) -> Option<u64> {
        self.inner.national_number
    }

    #[setter]
    fn set_national_number(&mut self, value: Option<u64>) {
        self.inner.national_number = value;
    }

    #[getter]
    fn extension(&self) -> Option<&str> {
        self.inner.extension.as_deref()
    }

    #[setter]
    fn set_extension(&mut self, value: Option<String>) {
        self.inner.extension = value;
    }

    #[getter]
    fn italian_leading_zero(&self) -> Option<bool> {
        self.inner.italian_leading_zero
    }

    #[setter]
    fn set_italian_leading_zero(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.inner.italian_leading_zero = match value {
            None => None,
            Some(obj) if obj.is_none() => None,
            Some(obj) => Some(obj.is_truthy()?),
        };
        Ok(())
    }

    #[getter]
    fn number_of_leading_zeros(&self) -> Option<i32> {
        self.inner.number_of_leading_zeros
    }

    #[setter]
    fn set_number_of_leading_zeros(&mut self, value: Option<i32>) {
        self.inner.number_of_leading_zeros = value;
    }

    #[getter]
    fn raw_input(&self) -> Option<&str> {
        self.inner.raw_input.as_deref()
    }

    #[setter]
    fn set_raw_input(&mut self, value: Option<String>) {
        self.inner.raw_input = value;
    }

    #[getter]
    fn country_code_source(&self) -> i32 {
        self.inner.country_code_source.as_i32()
    }

    #[setter]
    fn set_country_code_source(&mut self, value: Option<i32>) -> PyResult<()> {
        self.inner.country_code_source = parse_country_code_source(value)?;
        Ok(())
    }

    #[getter]
    fn preferred_domestic_carrier_code(&self) -> Option<&str> {
        self.inner.preferred_domestic_carrier_code.as_deref()
    }

    #[setter]
    fn set_preferred_domestic_carrier_code(&mut self, value: Option<String>) {
        self.inner.preferred_domestic_carrier_code = value;
    }

    fn clear(&mut self) {
        self.inner.clear();
    }

    #[pyo3(signature = (other))]
    fn merge_from(slf: &Bound<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<()> {
        if slf.as_ptr() == other.as_ptr() {
            return Ok(());
        }
        let other_core = extract_phone_number(other)?;
        slf.borrow_mut().inner.merge_from(&other_core);
        Ok(())
    }

    fn __richcmp__(
        &self,
        py: Python<'_>,
        other: &Bound<'_, PyAny>,
        op: CompareOp,
    ) -> PyResult<Py<PyAny>> {
        richcmp_phone_number(py, &self.inner, other, op)
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let type_name = slf.get_type().name()?;
        format_phone_repr(slf.py(), &type_name.to_cow()?, &slf.borrow().inner)
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __copy__(&self) -> Self {
        self.clone()
    }

    fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> Self {
        self.clone()
    }

    fn __reduce__(slf: &Bound<'_, Self>) -> (Py<PyAny>, ReduceState) {
        let state = reduce_state(&slf.borrow().inner);
        (slf.get_type().into_any().unbind(), state)
    }
}

/// Immutable, hashable version of [`PyPhoneNumber`] mirroring `phonenumbers.FrozenPhoneNumber`.
#[pyclass(name = "FrozenPhoneNumber", module = "phoneoxide._phoneoxide", frozen)]
#[derive(Debug, Clone)]
pub struct PyFrozenPhoneNumber {
    pub(crate) inner: CorePhoneNumber,
}

#[pymethods]
impl PyFrozenPhoneNumber {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        country_code = None,
        national_number = None,
        extension = None,
        italian_leading_zero = None,
        number_of_leading_zeros = None,
        raw_input = None,
        country_code_source = Some(0),
        preferred_domestic_carrier_code = None
    ))]
    fn new(
        country_code: Option<&Bound<'_, PyAny>>,
        national_number: Option<u64>,
        extension: Option<String>,
        italian_leading_zero: Option<&Bound<'_, PyAny>>,
        number_of_leading_zeros: Option<i32>,
        raw_input: Option<String>,
        country_code_source: Option<i32>,
        preferred_domestic_carrier_code: Option<String>,
    ) -> PyResult<Self> {
        if let Some(first) = country_code {
            if let Some(copied) = try_extract_phone_number(first) {
                return Ok(Self { inner: copied });
            }
        }

        let cc = match country_code {
            None => None,
            Some(obj) if obj.is_none() => None,
            Some(obj) => Some(obj.extract::<i32>()?),
        };
        let ilz = match italian_leading_zero {
            None => None,
            Some(obj) if obj.is_none() => None,
            Some(obj) => Some(obj.is_truthy()?),
        };
        let ccs = parse_country_code_source(country_code_source)?;
        Ok(Self {
            inner: CorePhoneNumber {
                country_code: cc,
                national_number,
                extension,
                italian_leading_zero: ilz,
                number_of_leading_zeros,
                raw_input,
                country_code_source: ccs,
                preferred_domestic_carrier_code,
            },
        })
    }

    #[getter]
    fn country_code(&self) -> Option<i32> {
        self.inner.country_code
    }

    #[getter]
    fn national_number(&self) -> Option<u64> {
        self.inner.national_number
    }

    #[getter]
    fn extension(&self) -> Option<&str> {
        self.inner.extension.as_deref()
    }

    #[getter]
    fn italian_leading_zero(&self) -> Option<bool> {
        self.inner.italian_leading_zero
    }

    #[getter]
    fn number_of_leading_zeros(&self) -> Option<i32> {
        self.inner.number_of_leading_zeros
    }

    #[getter]
    fn raw_input(&self) -> Option<&str> {
        self.inner.raw_input.as_deref()
    }

    #[getter]
    fn country_code_source(&self) -> i32 {
        self.inner.country_code_source.as_i32()
    }

    #[getter]
    fn preferred_domestic_carrier_code(&self) -> Option<&str> {
        self.inner.preferred_domestic_carrier_code.as_deref()
    }

    #[allow(clippy::unused_self)]
    fn clear(&self) -> PyResult<()> {
        Err(PyTypeError::new_err(IMMUTABLE_MSG))
    }

    #[allow(clippy::unused_self)]
    #[pyo3(signature = (other))]
    fn merge_from(&self, other: &Bound<'_, PyAny>) -> PyResult<()> {
        let _ = other;
        Err(PyTypeError::new_err(IMMUTABLE_MSG))
    }

    #[allow(clippy::unused_self)]
    fn __setattr__(&self, _name: &str, _value: &Bound<'_, PyAny>) -> PyResult<()> {
        Err(PyTypeError::new_err(IMMUTABLE_MSG))
    }

    #[allow(clippy::unused_self)]
    fn __delattr__(&self, _name: &str) -> PyResult<()> {
        Err(PyTypeError::new_err(IMMUTABLE_MSG))
    }

    fn __richcmp__(
        &self,
        py: Python<'_>,
        other: &Bound<'_, PyAny>,
        op: CompareOp,
    ) -> PyResult<Py<PyAny>> {
        richcmp_phone_number(py, &self.inner, other, op)
    }

    fn __hash__(&self) -> isize {
        let mut hasher = DefaultHasher::new();
        self.inner.hash(&mut hasher);
        hasher.finish() as isize
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let type_name = slf.get_type().name()?;
        format_phone_repr(slf.py(), &type_name.to_cow()?, &slf.get().inner)
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __copy__(&self) -> Self {
        self.clone()
    }

    fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> Self {
        self.clone()
    }

    fn __reduce__(slf: &Bound<'_, Self>) -> (Py<PyAny>, ReduceState) {
        let state = reduce_state(&slf.get().inner);
        (slf.get_type().into_any().unbind(), state)
    }
}

/// Extracted phone number match from text mirroring `phonenumbers.PhoneNumberMatch`.
#[pyclass(name = "PhoneNumberMatch", module = "phoneoxide._phoneoxide", frozen)]
#[derive(Debug, Clone)]
pub struct PyPhoneNumberMatch {
    inner: CorePhoneNumberMatch,
}

impl PyPhoneNumberMatch {
    #[inline]
    pub(crate) const fn from_core(inner: CorePhoneNumberMatch) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyPhoneNumberMatch {
    #[new]
    #[pyo3(signature = (start, raw_string, numobj))]
    fn new(start: isize, raw_string: String, numobj: &Bound<'_, PyAny>) -> PyResult<Self> {
        if start < 0 {
            return Err(PyValueError::new_err("Start index not >= 0"));
        }
        let number = extract_phone_number(numobj)?;
        Ok(Self {
            inner: CorePhoneNumberMatch::new(start as usize, raw_string, number),
        })
    }

    #[getter]
    fn start(&self) -> usize {
        self.inner.start
    }

    #[getter]
    fn end(&self) -> usize {
        self.inner.end
    }

    #[getter]
    fn raw_string(&self) -> &str {
        &self.inner.raw_string
    }

    #[getter]
    fn number(&self) -> PyPhoneNumber {
        PyPhoneNumber::from_core(self.inner.number.clone())
    }

    fn __richcmp__(
        &self,
        py: Python<'_>,
        other: &Bound<'_, PyAny>,
        op: CompareOp,
    ) -> PyResult<Py<PyAny>> {
        match op {
            CompareOp::Eq => {
                if let Ok(rhs) = other.downcast::<Self>() {
                    Ok((self.inner == rhs.get().inner)
                        .into_pyobject(py)?
                        .to_owned()
                        .into_any()
                        .unbind())
                } else {
                    Ok(py.NotImplemented())
                }
            }
            CompareOp::Ne => {
                if let Ok(rhs) = other.downcast::<Self>() {
                    Ok((self.inner != rhs.get().inner)
                        .into_pyobject(py)?
                        .to_owned()
                        .into_any()
                        .unbind())
                } else {
                    Ok(py.NotImplemented())
                }
            }
            CompareOp::Lt | CompareOp::Le | CompareOp::Gt | CompareOp::Ge => {
                Ok(py.NotImplemented())
            }
        }
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let raw_repr = PyString::new(py, &self.inner.raw_string)
            .repr()?
            .to_cow()?
            .into_owned();
        let num_repr = format_phone_repr(py, "PhoneNumber", &self.inner.number)?;
        Ok(format!(
            "PhoneNumberMatch(start={}, raw_string={raw_repr}, numobj={num_repr})",
            self.inner.start
        ))
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }
}

/// Stateful text iterator finding phone numbers mirroring `phonenumbers.PhoneNumberMatcher`.
#[pyclass(name = "PhoneNumberMatcher", module = "phoneoxide._phoneoxide")]
pub struct PyPhoneNumberMatcher {
    inner: CorePhoneNumberMatcher,
}

#[pymethods]
impl PyPhoneNumberMatcher {
    #[new]
    #[pyo3(signature = (text, region, leniency = Some(1), max_tries = 65_535, min_candidate_length = 1))]
    fn new(
        text: Option<&str>,
        region: Option<&str>,
        leniency: Option<i32>,
        max_tries: i64,
        min_candidate_length: i64,
    ) -> PyResult<Self> {
        let leniency_val =
            leniency.ok_or_else(|| PyValueError::new_err("Need a leniency value"))?;
        let parsed_leniency = Leniency::from_i32(leniency_val).ok_or_else(|| {
            PyValueError::new_err(format!("Unsupported Leniency value {leniency_val}"))
        })?;
        if max_tries < 0 {
            return Err(PyValueError::new_err("Need max_tries to be positive int"));
        }
        let max_tries_usize = usize::try_from(max_tries).unwrap_or(usize::MAX);
        let min_len_usize = usize::try_from(min_candidate_length).unwrap_or(0);
        Ok(Self {
            inner: CorePhoneNumberMatcher::new(
                text.unwrap_or(""),
                region,
                parsed_leniency,
                max_tries_usize,
                min_len_usize,
            ),
        })
    }

    fn has_next(&mut self, py: Python<'_>) -> bool {
        py.allow_threads(|| self.inner.has_next())
    }

    fn next(&mut self, py: Python<'_>) -> PyResult<PyPhoneNumberMatch> {
        match py.allow_threads(|| self.inner.next_match()) {
            Some(m) => Ok(PyPhoneNumberMatch::from_core(m)),
            None => Err(PyStopIteration::new_err("No next match")),
        }
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> Option<PyPhoneNumberMatch> {
        py.allow_threads(|| self.inner.next_match())
            .map(PyPhoneNumberMatch::from_core)
    }
}

/// Incremental phone number formatter mirroring `phonenumbers.AsYouTypeFormatter`.
#[pyclass(name = "AsYouTypeFormatter", module = "phoneoxide._phoneoxide")]
pub struct PyAsYouTypeFormatter {
    inner: CoreAsYouTypeFormatter,
}

#[pymethods]
impl PyAsYouTypeFormatter {
    #[new]
    #[pyo3(signature = (region_code))]
    fn new(region_code: &str) -> Self {
        Self {
            inner: CoreAsYouTypeFormatter::new(region_code),
        }
    }

    fn clear(&mut self) {
        self.inner.clear();
    }

    #[pyo3(signature = (next_char, remember_position = false))]
    fn input_digit(&mut self, next_char: char, remember_position: bool) -> String {
        if remember_position {
            self.inner.input_digit_and_remember_position(next_char)
        } else {
            self.inner.input_digit(next_char)
        }
    }

    fn get_remembered_position(&self) -> usize {
        self.inner.get_remembered_position()
    }
}
