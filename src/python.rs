//! PyO3 bindings for the CPython extension tier: the transport queries and
//! the round trips, mirroring the magnus tier's module functions.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

#[pyfunction]
fn abi_version() -> u32 {
    crate::transport::ABI_VERSION
}

#[pyfunction]
fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[pyfunction]
fn v3_round_trip(input: &str) -> PyResult<String> {
    crate::transport::round_trip(3, input).map_err(PyValueError::new_err)
}

#[cfg(feature = "v4")]
#[pyfunction]
fn v4_round_trip(input: &str) -> PyResult<String> {
    crate::transport::round_trip(4, input).map_err(PyValueError::new_err)
}

/// Defines the transport functions on the extension's module.
pub fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_wrapped(wrap_pyfunction!(abi_version))?;
    module.add_wrapped(wrap_pyfunction!(engine_version))?;
    module.add_wrapped(wrap_pyfunction!(v3_round_trip))?;
    #[cfg(feature = "v4")]
    module.add_wrapped(wrap_pyfunction!(v4_round_trip))?;
    Ok(())
}
