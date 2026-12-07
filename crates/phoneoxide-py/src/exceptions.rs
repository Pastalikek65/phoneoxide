//! Cached Python `NumberParseException` construction via `PyOnceLock`.

use phoneoxide_core::error::NumberParseError;
use pyo3::prelude::*;
use pyo3::sync::GILOnceCell;
use pyo3::types::PyType;

static NUMBER_PARSE_EXCEPTION: GILOnceCell<Py<PyType>> = GILOnceCell::new();

fn number_parse_exception_type(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    let cls = NUMBER_PARSE_EXCEPTION.get_or_try_init(py, || -> PyResult<Py<PyType>> {
        let exc_mod = py.import("phoneoxide._exceptions")?;
        let cls = exc_mod
            .getattr("NumberParseException")?
            .downcast_into::<PyType>()?;
        Ok(cls.unbind())
    })?;
    Ok(cls.bind(py))
}

/// Converts a [`NumberParseError`] into an exact `phoneoxide._exceptions.NumberParseException`
/// Python exception instance preserving `.error_type` and `._msg`.
pub(crate) fn to_parse_err(py: Python<'_>, err: &NumberParseError) -> PyErr {
    match number_parse_exception_type(py) {
        Ok(cls) => match cls.call1((err.error_type_code(), err.message())) {
            Ok(instance) => PyErr::from_value(instance),
            Err(e) => e,
        },
        Err(e) => e,
    }
}
