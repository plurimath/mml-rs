//! PyO3 bindings for the CPython extension tier: the transport queries, the
//! owned-model surface the native C ABI serves (runtime info, parse, the
//! generated presence-aware snapshot and XML serialization) for both MathML
//! v3 and v4 in one module, and the structured native error.

use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString};
use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard};

// The native exception: `details` carries the error fields (contract errors:
// reason/model_id/attribute/format/rule/location/klass/detail; snapshot
// failures: category and detail) and `reason` is the details reason (or
// category) the message falls back to.
create_exception!(
    mml_native,
    NativeError,
    PyValueError,
    "A structured failure returned by the native model or XML codec."
);

/// An owned typed MathML model: one parsed `Math` or `Mi` root whose snapshot
/// and XML projections share the same model. Closing it releases the model;
/// every later projection raises `ValueError`.
#[pyclass(module = "mml._native")]
pub struct NativeModel {
    inner: Mutex<Option<Model>>,
    version: u32,
    model: &'static str,
}

enum Model {
    V3Math(crate::v3::models::Mml_V3_Math),
    V3Mi(crate::v3::models::Mml_V3_Mi),
    #[cfg(feature = "v4")]
    V4Math(crate::v4::models::Mml_V4_Math),
    #[cfg(feature = "v4")]
    V4Mi(crate::v4::models::Mml_V4_Mi),
}

fn closed() -> PyErr {
    PyValueError::new_err("Native model is closed")
}

fn contract(error: Box<lutaml_rs::contracts::ContractError>) -> Value {
    serde_json::to_value(error).expect("contract errors have a JSON representation")
}

/// Build the structured native exception from its details object.
fn native_error(py: Python<'_>, details: Value) -> PyErr {
    let reason = match details.get("reason") {
        Some(value) => value.clone(),
        None => details.get("category").cloned().unwrap_or(Value::Null),
    };
    let detail = details
        .get("detail")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty());
    let reason_text = match &reason {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    let error = NativeError::new_err(detail.map(str::to_owned).unwrap_or(reason_text));
    if let Ok(details) = to_python(py, details) {
        let value = error.value(py);
        let _ = value.setattr("details", details);
        if let Ok(reason) = to_python(py, reason) {
            let _ = value.setattr("reason", reason);
        }
    }
    error
}

/// Convert a snapshot value into the Python objects `json.loads` produces:
/// objects become insertion-ordered dicts, arrays lists, and numbers exact
/// ints or IEEE doubles (snapshot numbers are exact JSON spellings).
fn to_python(py: Python<'_>, value: Value) -> PyResult<Py<PyAny>> {
    Ok(match value {
        Value::Null => py.None(),
        Value::Bool(flag) => PyBool::new(py, flag).to_owned().into_any().unbind(),
        Value::Number(number) => {
            if let Some(value) = number.as_i64() {
                PyInt::new(py, value).into_any().unbind()
            } else if let Some(value) = number.as_u64() {
                PyInt::new(py, value).into_any().unbind()
            } else if let Some(value) = number.as_f64() {
                PyFloat::new(py, value).into_any().unbind()
            } else {
                return Err(PyValueError::new_err(format!(
                    "snapshot number is not representable: {number}"
                )));
            }
        }
        Value::String(text) => PyString::new(py, &text).into_any().unbind(),
        Value::Array(items) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                values.push(to_python(py, item)?);
            }
            PyList::new(py, values)?.into_any().unbind()
        }
        Value::Object(map) => {
            let dict = PyDict::new(py);
            for (key, item) in map {
                dict.set_item(key, to_python(py, item)?)?;
            }
            dict.into_any().unbind()
        }
    })
}

fn info_value(version: u32) -> Result<Value, Value> {
    match version {
        3 => {}
        #[cfg(feature = "v4")]
        4 => {}
        other => {
            return Err(json!({
                "category": "invalid_argument",
                "detail": format!("unsupported MathML version {other}"),
            }))
        }
    }
    Ok(json!({
        "version": version,
        "snapshot": "mml-typed-model-snapshot-v1",
        "scalar_encoding": "portable-exact-json-v1",
        "presence": "absent omitted; null and present empty values retained",
        "ordered_content": "lml-ordered-content-v1",
        "model_manifest": serde_json::from_slice::<Value>(crate::MODEL_MANIFEST)
            .expect("embedded source manifest is JSON"),
    }))
}

fn parse_model(version: u32, kind: u32, input: &[u8]) -> Result<Model, Value> {
    let unknown = || json!({"category": "invalid_argument", "detail": "unknown root model"});
    match version {
        3 => match kind {
            0 => crate::v3::from_xml(input)
                .map(Model::V3Math)
                .map_err(contract),
            1 => crate::v3::xml_codecs::read_Mml_V3_Mi_xml(input)
                .map(Model::V3Mi)
                .map_err(contract),
            _ => Err(unknown()),
        },
        #[cfg(feature = "v4")]
        4 => match kind {
            0 => crate::v4::from_xml(input)
                .map(Model::V4Math)
                .map_err(contract),
            1 => crate::v4::xml_codecs::read_Mml_V4_Mi_xml(input)
                .map(Model::V4Mi)
                .map_err(contract),
            _ => Err(unknown()),
        },
        other => Err(json!({
            "category": "invalid_argument",
            "detail": format!("unsupported MathML version {other}"),
        })),
    }
}

fn snapshot_value(model: &Model) -> Result<Value, Value> {
    let result = match model {
        Model::V3Math(math) => crate::v3::snapshots::Snapshot::snapshot(math),
        Model::V3Mi(mi) => crate::v3::snapshots::Snapshot::snapshot(mi),
        #[cfg(feature = "v4")]
        Model::V4Math(math) => crate::v4::snapshots::Snapshot::snapshot(math),
        #[cfg(feature = "v4")]
        Model::V4Mi(mi) => crate::v4::snapshots::Snapshot::snapshot(mi),
    };
    result
        .map_err(|error| json!({"category": "snapshot_serialization", "detail": error.to_string()}))
}

fn xml_string(model: &Model) -> Result<String, Value> {
    match model {
        Model::V3Math(math) => crate::v3::to_xml(math).map_err(contract),
        Model::V3Mi(mi) => crate::v3::xml_codecs::write_Mml_V3_Mi_xml(mi).map_err(contract),
        #[cfg(feature = "v4")]
        Model::V4Math(math) => crate::v4::to_xml(math).map_err(contract),
        #[cfg(feature = "v4")]
        Model::V4Mi(mi) => crate::v4::xml_codecs::write_Mml_V4_Mi_xml(mi).map_err(contract),
    }
}

impl NativeModel {
    fn lock(&self) -> MutexGuard<'_, Option<Model>> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[pymethods]
impl NativeModel {
    /// The MathML version (3 or 4) the model was parsed at.
    #[getter]
    fn version(&self) -> u32 {
        self.version
    }

    /// The root model name ("Math" or "Mi").
    #[getter]
    fn model(&self) -> &'static str {
        self.model
    }

    /// Return the presence-aware native fields and XML ordering metadata.
    fn snapshot(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let guard = self.lock();
        let model = guard.as_ref().ok_or_else(closed)?;
        let value = snapshot_value(model).map_err(|details| native_error(py, details))?;
        to_python(py, value)
    }

    /// Serialize XML from the same parsed typed model.
    fn to_xml(&self, py: Python<'_>) -> PyResult<String> {
        let guard = self.lock();
        let model = guard.as_ref().ok_or_else(closed)?;
        xml_string(model).map_err(|details| native_error(py, details))
    }

    /// Release the owned model; later projections raise ValueError.
    fn close(&self) -> PyResult<()> {
        self.lock().take();
        Ok(())
    }

    fn __enter__(slf: PyRef<'_, Self>) -> PyResult<PyRef<'_, Self>> {
        if slf.lock().is_none() {
            return Err(closed());
        }
        Ok(slf)
    }

    fn __exit__(
        &self,
        _exc_type: Option<&Bound<'_, PyAny>>,
        _exc_value: Option<&Bound<'_, PyAny>>,
        _traceback: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.lock().take();
        Ok(())
    }
}

/// Return the native runtime's source-model manifest and JSON profile.
#[pyfunction]
#[pyo3(signature = (version))]
fn runtime_info(py: Python<'_>, version: u32) -> PyResult<Py<PyAny>> {
    let value = info_value(version).map_err(|details| native_error(py, details))?;
    to_python(py, value)
}

/// Parse a UTF-8 XML buffer at MathML version 3 or 4. Kind 0 selects Math,
/// kind 1 selects Mi. The returned model owns the parsed tree.
#[pyfunction]
#[pyo3(signature = (xml, version, kind))]
fn parse(
    py: Python<'_>,
    xml: &Bound<'_, PyBytes>,
    version: u32,
    kind: u32,
) -> PyResult<NativeModel> {
    let model =
        parse_model(version, kind, xml.as_bytes()).map_err(|details| native_error(py, details))?;
    Ok(NativeModel {
        inner: Mutex::new(Some(model)),
        version,
        model: if kind == 0 { "Math" } else { "Mi" },
    })
}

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

/// Defines the transport functions, the owned-model surface and the native
/// error on the extension's module.
pub fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_wrapped(wrap_pyfunction!(abi_version))?;
    module.add_wrapped(wrap_pyfunction!(engine_version))?;
    module.add_wrapped(wrap_pyfunction!(v3_round_trip))?;
    #[cfg(feature = "v4")]
    module.add_wrapped(wrap_pyfunction!(v4_round_trip))?;
    module.add_wrapped(wrap_pyfunction!(runtime_info))?;
    module.add_wrapped(wrap_pyfunction!(parse))?;
    module.add_class::<NativeModel>()?;
    let error = module.py().get_type::<NativeError>();
    error.setattr("__module__", "mml._native")?;
    module.add("NativeError", error)?;
    Ok(())
}
