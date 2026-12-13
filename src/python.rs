//! Python bindings for PQC Binary Format using PyO3
//!
//! This module provides Python bindings for the PQC Binary Format library.
//! All core functionality is exposed through Python classes and methods.

#![allow(non_local_definitions)]
#![allow(missing_docs)]

use pyo3::prelude::*;
use pyo3::types::PyBytes;
use std::collections::HashMap;

use crate::{
    Algorithm, CompressionParameters, EncParameters, FormatFlags, KemParameters, PqcBinaryFormat,
    PqcMetadata, SigParameters,
};

/// Python wrapper for Algorithm enum
#[pyclass(name = "Algorithm", from_py_object)]
#[derive(Clone)]
pub struct PyAlgorithm {
    inner: Algorithm,
}

#[pymethods]
impl PyAlgorithm {
    #[new]
    fn new(name: &str) -> PyResult<Self> {
        let inner = Algorithm::from_name(name).ok_or_else(|| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Unknown algorithm: {}", name))
        })?;
        Ok(Self { inner })
    }

    #[getter]
    fn name(&self) -> String {
        self.inner.name().to_string()
    }

    #[getter]
    fn id(&self) -> u16 {
        self.inner.as_id()
    }

    fn __str__(&self) -> String {
        self.name()
    }

    fn __repr__(&self) -> String {
        format!("Algorithm('{}')", self.name())
    }
}

/// Python wrapper for EncParameters
#[pyclass(name = "EncParameters", from_py_object)]
#[derive(Clone)]
pub struct PyEncParameters {
    #[pyo3(get, set)]
    pub iv: Vec<u8>,
    #[pyo3(get, set)]
    pub tag: Vec<u8>,
    /// Further named parameters, as bytes
    #[pyo3(get, set)]
    pub params: HashMap<String, Vec<u8>>,
}

#[pymethods]
impl PyEncParameters {
    #[new]
    #[pyo3(signature = (iv, tag, params=None))]
    fn new(iv: Vec<u8>, tag: Vec<u8>, params: Option<HashMap<String, Vec<u8>>>) -> Self {
        Self {
            iv,
            tag,
            params: params.unwrap_or_default(),
        }
    }

    fn to_dict(&self) -> HashMap<String, Vec<u8>> {
        let mut map = self.params.clone();
        map.insert("iv".to_string(), self.iv.clone());
        map.insert("tag".to_string(), self.tag.clone());
        map
    }
}

/// Python wrapper for KemParameters
#[pyclass(name = "KemParameters", from_py_object)]
#[derive(Clone)]
pub struct PyKemParameters {
    #[pyo3(get, set)]
    pub public_key: Vec<u8>,
    #[pyo3(get, set)]
    pub ciphertext: Vec<u8>,
    /// Further named parameters, as bytes
    #[pyo3(get, set)]
    pub params: HashMap<String, Vec<u8>>,
}

#[pymethods]
impl PyKemParameters {
    #[new]
    #[pyo3(signature = (public_key, ciphertext, params=None))]
    fn new(
        public_key: Vec<u8>,
        ciphertext: Vec<u8>,
        params: Option<HashMap<String, Vec<u8>>>,
    ) -> Self {
        Self {
            public_key,
            ciphertext,
            params: params.unwrap_or_default(),
        }
    }
}

/// Python wrapper for SigParameters
#[pyclass(name = "SigParameters", from_py_object)]
#[derive(Clone)]
pub struct PySigParameters {
    #[pyo3(get, set)]
    pub public_key: Vec<u8>,
    #[pyo3(get, set)]
    pub signature: Vec<u8>,
    /// Further named parameters, as bytes
    #[pyo3(get, set)]
    pub params: HashMap<String, Vec<u8>>,
}

#[pymethods]
impl PySigParameters {
    #[new]
    #[pyo3(signature = (public_key, signature, params=None))]
    fn new(
        public_key: Vec<u8>,
        signature: Vec<u8>,
        params: Option<HashMap<String, Vec<u8>>>,
    ) -> Self {
        Self {
            public_key,
            signature,
            params: params.unwrap_or_default(),
        }
    }
}

/// Python wrapper for CompressionParameters
#[pyclass(name = "CompressionParameters", from_py_object)]
#[derive(Clone)]
pub struct PyCompressionParameters {
    #[pyo3(get, set)]
    pub algorithm: String,
    #[pyo3(get, set)]
    pub level: u8,
    #[pyo3(get, set)]
    pub original_size: u64,
    /// Further named parameters, as bytes
    #[pyo3(get, set)]
    pub params: HashMap<String, Vec<u8>>,
}

#[pymethods]
impl PyCompressionParameters {
    #[new]
    #[pyo3(signature = (algorithm, level, original_size, params=None))]
    fn new(
        algorithm: String,
        level: u8,
        original_size: u64,
        params: Option<HashMap<String, Vec<u8>>>,
    ) -> Self {
        Self {
            algorithm,
            level,
            original_size,
            params: params.unwrap_or_default(),
        }
    }
}

/// Python wrapper for PqcMetadata
#[pyclass(name = "PqcMetadata", from_py_object)]
#[derive(Clone)]
pub struct PyPqcMetadata {
    #[pyo3(get, set)]
    pub enc_params: PyEncParameters,
    #[pyo3(get, set)]
    pub kem_params: Option<PyKemParameters>,
    #[pyo3(get, set)]
    pub sig_params: Option<PySigParameters>,
    #[pyo3(get, set)]
    pub compression_params: Option<PyCompressionParameters>,
    /// Custom fields, as bytes
    #[pyo3(get, set)]
    pub custom: HashMap<String, Vec<u8>>,
}

#[pymethods]
impl PyPqcMetadata {
    #[new]
    #[pyo3(signature = (enc_params, kem_params=None, sig_params=None, compression_params=None, custom=None))]
    fn new(
        enc_params: PyEncParameters,
        kem_params: Option<PyKemParameters>,
        sig_params: Option<PySigParameters>,
        compression_params: Option<PyCompressionParameters>,
        custom: Option<HashMap<String, Vec<u8>>>,
    ) -> Self {
        Self {
            enc_params,
            kem_params,
            sig_params,
            compression_params,
            custom: custom.unwrap_or_default(),
        }
    }

    /// Add a custom field, written into the envelope's metadata
    fn add_custom(&mut self, key: String, value: Vec<u8>) {
        self.custom.insert(key, value);
    }

    /// A custom field, or None
    fn get_custom(&self, key: &str) -> Option<Vec<u8>> {
        self.custom.get(key).cloned()
    }
}

impl PyPqcMetadata {
    fn to_rust(&self) -> PqcMetadata {
        PqcMetadata {
            kem_params: self.kem_params.as_ref().map(|k| KemParameters {
                public_key: k.public_key.clone(),
                ciphertext: k.ciphertext.clone(),
                params: k.params.clone(),
            }),
            sig_params: self.sig_params.as_ref().map(|s| SigParameters {
                public_key: s.public_key.clone(),
                signature: s.signature.clone(),
                params: s.params.clone(),
            }),
            enc_params: EncParameters {
                iv: self.enc_params.iv.clone(),
                tag: self.enc_params.tag.clone(),
                params: self.enc_params.params.clone(),
            },
            compression_params: self
                .compression_params
                .as_ref()
                .map(|c| CompressionParameters {
                    algorithm: c.algorithm.clone(),
                    level: c.level,
                    original_size: c.original_size,
                    params: c.params.clone(),
                }),
            custom: self.custom.clone(),
        }
    }

    /// A parsed envelope's metadata, every field of it
    fn from_rust(metadata: &PqcMetadata) -> Self {
        Self {
            enc_params: PyEncParameters {
                iv: metadata.enc_params.iv.clone(),
                tag: metadata.enc_params.tag.clone(),
                params: metadata.enc_params.params.clone(),
            },
            kem_params: metadata.kem_params.as_ref().map(|k| PyKemParameters {
                public_key: k.public_key.clone(),
                ciphertext: k.ciphertext.clone(),
                params: k.params.clone(),
            }),
            sig_params: metadata.sig_params.as_ref().map(|s| PySigParameters {
                public_key: s.public_key.clone(),
                signature: s.signature.clone(),
                params: s.params.clone(),
            }),
            compression_params: metadata.compression_params.as_ref().map(|c| {
                PyCompressionParameters {
                    algorithm: c.algorithm.clone(),
                    level: c.level,
                    original_size: c.original_size,
                    params: c.params.clone(),
                }
            }),
            custom: metadata.custom.clone(),
        }
    }
}

/// Python wrapper for FormatFlags
#[pyclass(name = "FormatFlags", from_py_object)]
#[derive(Clone)]
pub struct PyFormatFlags {
    inner: FormatFlags,
}

#[pymethods]
impl PyFormatFlags {
    #[new]
    fn new() -> Self {
        Self {
            inner: FormatFlags::new(),
        }
    }

    fn with_compression(&mut self) -> Self {
        Self {
            inner: self.inner.with_compression(),
        }
    }

    fn with_streaming(&mut self) -> Self {
        Self {
            inner: self.inner.with_streaming(),
        }
    }

    fn with_additional_auth(&mut self) -> Self {
        Self {
            inner: self.inner.with_additional_auth(),
        }
    }

    fn with_experimental(&mut self) -> Self {
        Self {
            inner: self.inner.with_experimental(),
        }
    }

    #[getter]
    fn has_compression(&self) -> bool {
        self.inner.has_compression()
    }

    #[getter]
    fn has_streaming(&self) -> bool {
        self.inner.has_streaming()
    }

    #[getter]
    fn has_additional_auth(&self) -> bool {
        self.inner.has_additional_auth()
    }

    #[getter]
    fn has_experimental(&self) -> bool {
        self.inner.has_experimental()
    }
}

/// Python wrapper for PqcBinaryFormat
#[pyclass(name = "PqcBinaryFormat")]
pub struct PyPqcBinaryFormat {
    inner: PqcBinaryFormat,
}

#[pymethods]
impl PyPqcBinaryFormat {
    /// Create a new PQC Binary Format structure
    ///
    /// Args:
    ///     algorithm: Algorithm to use
    ///     metadata: Metadata container
    ///     data: Encrypted data bytes
    ///
    /// Returns:
    ///     New PqcBinaryFormat instance
    #[new]
    fn new(algorithm: PyAlgorithm, metadata: PyPqcMetadata, data: Vec<u8>) -> Self {
        let rust_metadata = metadata.to_rust();
        let inner = PqcBinaryFormat::new(algorithm.inner, rust_metadata, data);
        Self { inner }
    }

    /// Create with specific flags
    #[staticmethod]
    fn with_flags(
        algorithm: PyAlgorithm,
        flags: PyFormatFlags,
        metadata: PyPqcMetadata,
        data: Vec<u8>,
    ) -> Self {
        let rust_metadata = metadata.to_rust();
        let inner = PqcBinaryFormat::with_flags(algorithm.inner, flags.inner, rust_metadata, data);
        Self { inner }
    }

    /// Serialize to bytes
    ///
    /// Returns:
    ///     Bytes object containing serialized format
    fn to_bytes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = self
            .inner
            .to_bytes()
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// Deserialize from bytes
    ///
    /// Args:
    ///     data: Bytes to deserialize
    ///
    /// Returns:
    ///     PqcBinaryFormat instance
    #[staticmethod]
    fn from_bytes(data: &[u8]) -> PyResult<Self> {
        let inner = PqcBinaryFormat::from_bytes(data)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;
        Ok(Self { inner })
    }

    /// Serialize an authenticated envelope (flags with_additional_auth): the
    /// layout to_bytes writes, then a KMAC256 tag under `key` (at least 32
    /// bytes)
    fn to_bytes_authenticated<'py>(
        &self,
        py: Python<'py>,
        key: &[u8],
    ) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = self
            .inner
            .to_bytes_authenticated(key)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// Deserialize an authenticated envelope, its checksum and its KMAC256
    /// tag under `key` checked before its metadata is read. A reader that
    /// requires authentication calls this, never from_bytes
    #[staticmethod]
    fn from_bytes_authenticated(data: &[u8], key: &[u8]) -> PyResult<Self> {
        let inner = PqcBinaryFormat::from_bytes_authenticated(data, key)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))?;
        Ok(Self { inner })
    }

    /// The associated data a writer gives its AEAD for this algorithm and
    /// these flags: the envelope's first eight bytes
    #[staticmethod]
    fn associated_data(
        py: Python<'_>,
        algorithm: PyAlgorithm,
        flags: PyFormatFlags,
    ) -> Bound<'_, PyBytes> {
        PyBytes::new(
            py,
            &PqcBinaryFormat::associated_data(algorithm.inner, flags.inner),
        )
    }

    /// This envelope's associated data: what a reader gives its AEAD
    fn header_associated_data<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.inner.header_associated_data())
    }

    /// The metadata: the encryption, KEM, signature and compression
    /// parameters and the custom fields a reader needs
    #[getter]
    fn metadata(&self) -> PyPqcMetadata {
        PyPqcMetadata::from_rust(self.inner.metadata())
    }

    /// Validate the format structure
    fn validate(&self) -> PyResult<()> {
        self.inner
            .validate()
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// Get algorithm
    #[getter]
    fn algorithm(&self) -> PyAlgorithm {
        PyAlgorithm {
            inner: self.inner.algorithm(),
        }
    }

    /// Get encrypted data
    #[getter]
    fn data(&self) -> Vec<u8> {
        self.inner.data().to_vec()
    }

    /// Get format flags
    #[getter]
    fn flags(&self) -> PyFormatFlags {
        PyFormatFlags {
            inner: self.inner.flags(),
        }
    }

    /// Get total serialized size
    fn total_size(&self) -> usize {
        self.inner.total_size()
    }

    fn __repr__(&self) -> String {
        format!(
            "PqcBinaryFormat(algorithm='{}', data_len={})",
            self.inner.algorithm().name(),
            self.inner.data().len()
        )
    }
}

/// Python module initialization
#[pymodule]
fn pqc_binary_format(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyAlgorithm>()?;
    m.add_class::<PyEncParameters>()?;
    m.add_class::<PyKemParameters>()?;
    m.add_class::<PySigParameters>()?;
    m.add_class::<PyCompressionParameters>()?;
    m.add_class::<PyPqcMetadata>()?;
    m.add_class::<PyFormatFlags>()?;
    m.add_class::<PyPqcBinaryFormat>()?;

    // Add version constants
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("PQC_BINARY_VERSION", crate::PQC_BINARY_VERSION)?;
    m.add("AUTH_TAG_SIZE", crate::AUTH_TAG_SIZE)?;
    m.add("AUTH_KEY_MIN_SIZE", crate::AUTH_KEY_MIN_SIZE)?;

    Ok(())
}
