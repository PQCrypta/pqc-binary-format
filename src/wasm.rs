//! WebAssembly bindings for PQC Binary Format
//!
//! This module provides WASM bindings for use in JavaScript/TypeScript environments.

use std::collections::HashMap;
use wasm_bindgen::prelude::*;

use crate::{
    Algorithm, CompressionParameters, EncParameters, FormatFlags, KemParameters, PqcBinaryFormat,
    PqcMetadata, SigParameters,
};

/// WebAssembly wrapper for Algorithm
#[wasm_bindgen]
pub struct WasmAlgorithm {
    inner: Algorithm,
}

#[wasm_bindgen]
impl WasmAlgorithm {
    /// Create a new algorithm from name
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<WasmAlgorithm, JsValue> {
        // Every algorithm in the registry, by its canonical name or a compact
        // alias ("ml-kem-1024", "mlkem1024"), as the other bindings take it
        let inner = Algorithm::from_name(name)
            .ok_or_else(|| JsValue::from_str(&format!("Unknown algorithm: {name}")))?;
        Ok(Self { inner })
    }

    /// Get algorithm name
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.inner.name().to_string()
    }

    /// Get algorithm ID
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> u16 {
        self.inner.as_id()
    }

    /// Get all supported algorithm names
    #[wasm_bindgen(js_name = supportedAlgorithms)]
    pub fn supported_algorithms() -> Vec<JsValue> {
        // Every algorithm in the registry, by its canonical name
        Algorithm::ALL
            .iter()
            .map(|a| JsValue::from_str(a.canonical_name()))
            .collect()
    }
}

/// WebAssembly wrapper for EncParameters
#[wasm_bindgen]
#[derive(Clone)]
pub struct WasmEncParameters {
    inner: EncParameters,
}

#[wasm_bindgen]
impl WasmEncParameters {
    /// Create new encryption parameters
    #[wasm_bindgen(constructor)]
    pub fn new(iv: Vec<u8>, tag: Vec<u8>) -> Self {
        Self {
            inner: EncParameters {
                iv,
                tag,
                params: HashMap::new(),
            },
        }
    }

    /// Get IV/nonce
    #[wasm_bindgen(getter)]
    pub fn iv(&self) -> Vec<u8> {
        self.inner.iv.clone()
    }

    /// Set IV/nonce
    #[wasm_bindgen(setter)]
    pub fn set_iv(&mut self, iv: Vec<u8>) {
        self.inner.iv = iv;
    }

    /// Get authentication tag
    #[wasm_bindgen(getter)]
    pub fn tag(&self) -> Vec<u8> {
        self.inner.tag.clone()
    }

    /// Set authentication tag
    #[wasm_bindgen(setter)]
    pub fn set_tag(&mut self, tag: Vec<u8>) {
        self.inner.tag = tag;
    }
}

/// WebAssembly wrapper for KemParameters
#[wasm_bindgen]
#[derive(Clone)]
pub struct WasmKemParameters {
    inner: KemParameters,
}

#[wasm_bindgen]
impl WasmKemParameters {
    /// Create new KEM parameters
    #[wasm_bindgen(constructor)]
    pub fn new(public_key: Vec<u8>, ciphertext: Vec<u8>) -> Self {
        Self {
            inner: KemParameters {
                public_key,
                ciphertext,
                params: HashMap::new(),
            },
        }
    }

    /// Get public key
    #[wasm_bindgen(getter)]
    pub fn public_key(&self) -> Vec<u8> {
        self.inner.public_key.clone()
    }

    /// Get ciphertext
    #[wasm_bindgen(getter)]
    pub fn ciphertext(&self) -> Vec<u8> {
        self.inner.ciphertext.clone()
    }
}

/// WebAssembly wrapper for SigParameters
#[wasm_bindgen]
#[derive(Clone)]
pub struct WasmSigParameters {
    inner: SigParameters,
}

#[wasm_bindgen]
impl WasmSigParameters {
    /// Create new signature parameters
    #[wasm_bindgen(constructor)]
    pub fn new(public_key: Vec<u8>, signature: Vec<u8>) -> Self {
        Self {
            inner: SigParameters {
                public_key,
                signature,
                params: HashMap::new(),
            },
        }
    }

    /// Get public key
    #[wasm_bindgen(getter)]
    pub fn public_key(&self) -> Vec<u8> {
        self.inner.public_key.clone()
    }

    /// Get signature
    #[wasm_bindgen(getter)]
    pub fn signature(&self) -> Vec<u8> {
        self.inner.signature.clone()
    }
}

/// WebAssembly wrapper for CompressionParameters
#[wasm_bindgen]
#[derive(Clone)]
pub struct WasmCompressionParameters {
    inner: CompressionParameters,
}

#[wasm_bindgen]
impl WasmCompressionParameters {
    /// Create new compression parameters
    #[wasm_bindgen(constructor)]
    pub fn new(algorithm: String, level: u8, original_size: u64) -> Self {
        Self {
            inner: CompressionParameters {
                algorithm,
                level,
                original_size,
                params: HashMap::new(),
            },
        }
    }

    /// Get compression algorithm
    #[wasm_bindgen(getter)]
    pub fn algorithm(&self) -> String {
        self.inner.algorithm.clone()
    }

    /// Get compression level
    #[wasm_bindgen(getter)]
    pub fn level(&self) -> u8 {
        self.inner.level
    }

    /// Get original size
    #[wasm_bindgen(getter)]
    pub fn original_size(&self) -> u64 {
        self.inner.original_size
    }
}

/// `getParam(name)` and `setParam(name, value)` on a parameter wrapper: its
/// further named parameters, as bytes
macro_rules! named_params {
    ($wrapper:ident) => {
        #[wasm_bindgen]
        impl $wrapper {
            /// A named parameter, or undefined
            #[wasm_bindgen(js_name = getParam)]
            pub fn get_param(&self, name: &str) -> Option<Vec<u8>> {
                self.inner.params.get(name).cloned()
            }

            /// Set a named parameter
            #[wasm_bindgen(js_name = setParam)]
            pub fn set_param(&mut self, name: String, value: Vec<u8>) {
                self.inner.params.insert(name, value);
            }

            /// The named parameters' names, sorted
            #[wasm_bindgen(js_name = paramNames)]
            pub fn param_names(&self) -> Vec<String> {
                let mut names: Vec<String> = self.inner.params.keys().cloned().collect();
                names.sort();
                names
            }
        }
    };
}

named_params!(WasmEncParameters);
named_params!(WasmKemParameters);
named_params!(WasmSigParameters);
named_params!(WasmCompressionParameters);

/// WebAssembly wrapper for PqcMetadata
#[wasm_bindgen]
#[derive(Clone)]
pub struct WasmPqcMetadata {
    enc_params: WasmEncParameters,
    kem_params: Option<WasmKemParameters>,
    sig_params: Option<WasmSigParameters>,
    compression_params: Option<WasmCompressionParameters>,
    custom: HashMap<String, Vec<u8>>,
}

#[wasm_bindgen]
impl WasmPqcMetadata {
    /// Create new metadata
    #[wasm_bindgen(constructor)]
    pub fn new(enc_params: &WasmEncParameters) -> Self {
        Self {
            enc_params: enc_params.clone(),
            kem_params: None,
            sig_params: None,
            compression_params: None,
            custom: HashMap::new(),
        }
    }

    /// The encryption parameters (IV, tag)
    #[wasm_bindgen(getter, js_name = encParams)]
    pub fn enc_params(&self) -> WasmEncParameters {
        self.enc_params.clone()
    }

    /// The KEM parameters, or undefined
    #[wasm_bindgen(getter, js_name = kemParams)]
    pub fn kem_params(&self) -> Option<WasmKemParameters> {
        self.kem_params.clone()
    }

    /// The signature parameters, or undefined
    #[wasm_bindgen(getter, js_name = sigParams)]
    pub fn sig_params(&self) -> Option<WasmSigParameters> {
        self.sig_params.clone()
    }

    /// The compression parameters, or undefined
    #[wasm_bindgen(getter, js_name = compressionParams)]
    pub fn compression_params(&self) -> Option<WasmCompressionParameters> {
        self.compression_params.clone()
    }

    /// Add a custom field, written into the envelope's metadata
    #[wasm_bindgen(js_name = addCustom)]
    pub fn add_custom(&mut self, key: String, value: Vec<u8>) {
        self.custom.insert(key, value);
    }

    /// A custom field, or undefined
    #[wasm_bindgen(js_name = getCustom)]
    pub fn get_custom(&self, key: &str) -> Option<Vec<u8>> {
        self.custom.get(key).cloned()
    }

    /// The custom fields' names, sorted
    #[wasm_bindgen(js_name = customKeys)]
    pub fn custom_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.custom.keys().cloned().collect();
        keys.sort();
        keys
    }

    /// Set KEM parameters
    #[wasm_bindgen(js_name = setKemParams)]
    pub fn set_kem_params(&mut self, kem_params: &WasmKemParameters) {
        self.kem_params = Some(kem_params.clone());
    }

    /// Set signature parameters
    #[wasm_bindgen(js_name = setSigParams)]
    pub fn set_sig_params(&mut self, sig_params: &WasmSigParameters) {
        self.sig_params = Some(sig_params.clone());
    }

    /// Set compression parameters
    #[wasm_bindgen(js_name = setCompressionParams)]
    pub fn set_compression_params(&mut self, compression_params: &WasmCompressionParameters) {
        self.compression_params = Some(compression_params.clone());
    }

    fn to_rust(&self) -> PqcMetadata {
        PqcMetadata {
            kem_params: self.kem_params.as_ref().map(|k| k.inner.clone()),
            sig_params: self.sig_params.as_ref().map(|s| s.inner.clone()),
            enc_params: self.enc_params.inner.clone(),
            compression_params: self.compression_params.as_ref().map(|c| c.inner.clone()),
            custom: self.custom.clone(),
        }
    }

    /// A parsed envelope's metadata, every field of it
    fn from_rust(metadata: &PqcMetadata) -> Self {
        Self {
            enc_params: WasmEncParameters {
                inner: metadata.enc_params.clone(),
            },
            kem_params: metadata
                .kem_params
                .clone()
                .map(|inner| WasmKemParameters { inner }),
            sig_params: metadata
                .sig_params
                .clone()
                .map(|inner| WasmSigParameters { inner }),
            compression_params: metadata
                .compression_params
                .clone()
                .map(|inner| WasmCompressionParameters { inner }),
            custom: metadata.custom.clone(),
        }
    }
}

/// WebAssembly wrapper for FormatFlags
#[wasm_bindgen]
pub struct WasmFormatFlags {
    inner: FormatFlags,
}

#[wasm_bindgen]
impl WasmFormatFlags {
    /// Create new empty flags
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: FormatFlags::new(),
        }
    }

    /// Enable compression flag
    #[wasm_bindgen(js_name = withCompression)]
    pub fn with_compression(&self) -> WasmFormatFlags {
        Self {
            inner: self.inner.with_compression(),
        }
    }

    /// Enable streaming flag
    #[wasm_bindgen(js_name = withStreaming)]
    pub fn with_streaming(&self) -> WasmFormatFlags {
        Self {
            inner: self.inner.with_streaming(),
        }
    }

    /// Enable additional auth flag
    #[wasm_bindgen(js_name = withAdditionalAuth)]
    pub fn with_additional_auth(&self) -> WasmFormatFlags {
        Self {
            inner: self.inner.with_additional_auth(),
        }
    }

    /// Enable experimental features flag
    #[wasm_bindgen(js_name = withExperimental)]
    pub fn with_experimental(&self) -> WasmFormatFlags {
        Self {
            inner: self.inner.with_experimental(),
        }
    }

    /// Check if compression is enabled
    #[wasm_bindgen(js_name = hasCompression)]
    pub fn has_compression(&self) -> bool {
        self.inner.has_compression()
    }

    /// Check if streaming is enabled
    #[wasm_bindgen(js_name = hasStreaming)]
    pub fn has_streaming(&self) -> bool {
        self.inner.has_streaming()
    }

    /// Check if additional auth is enabled
    #[wasm_bindgen(js_name = hasAdditionalAuth)]
    pub fn has_additional_auth(&self) -> bool {
        self.inner.has_additional_auth()
    }

    /// Check if experimental features are enabled
    #[wasm_bindgen(js_name = hasExperimental)]
    pub fn has_experimental(&self) -> bool {
        self.inner.has_experimental()
    }
}

/// WebAssembly wrapper for PqcBinaryFormat
#[wasm_bindgen]
pub struct WasmPqcBinaryFormat {
    inner: PqcBinaryFormat,
}

#[wasm_bindgen]
impl WasmPqcBinaryFormat {
    /// Create a new PQC Binary Format structure
    ///
    /// @param {WasmAlgorithm} algorithm - Algorithm to use
    /// @param {WasmPqcMetadata} metadata - Metadata container
    /// @param {Uint8Array} data - Encrypted data bytes
    /// @returns {WasmPqcBinaryFormat} New instance
    #[wasm_bindgen(constructor)]
    pub fn new(
        algorithm: &WasmAlgorithm,
        metadata: &WasmPqcMetadata,
        data: Vec<u8>,
    ) -> WasmPqcBinaryFormat {
        let rust_metadata = metadata.to_rust();
        let inner = PqcBinaryFormat::new(algorithm.inner, rust_metadata, data);
        Self { inner }
    }

    /// Create with specific flags
    ///
    /// @param {WasmAlgorithm} algorithm - Algorithm to use
    /// @param {WasmFormatFlags} flags - Format flags
    /// @param {WasmPqcMetadata} metadata - Metadata container
    /// @param {Uint8Array} data - Encrypted data bytes
    /// @returns {WasmPqcBinaryFormat} New instance
    #[wasm_bindgen(js_name = withFlags)]
    pub fn with_flags(
        algorithm: &WasmAlgorithm,
        flags: &WasmFormatFlags,
        metadata: &WasmPqcMetadata,
        data: Vec<u8>,
    ) -> WasmPqcBinaryFormat {
        let rust_metadata = metadata.to_rust();
        let inner = PqcBinaryFormat::with_flags(algorithm.inner, flags.inner, rust_metadata, data);
        Self { inner }
    }

    /// Serialize to bytes
    ///
    /// @returns {Uint8Array} Serialized bytes
    /// @throws {Error} If serialization fails
    #[wasm_bindgen(js_name = toBytes)]
    pub fn to_bytes(&self) -> Result<Vec<u8>, JsValue> {
        self.inner
            .to_bytes()
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Deserialize from bytes
    ///
    /// @param {Uint8Array} data - Bytes to deserialize
    /// @returns {WasmPqcBinaryFormat} Deserialized instance
    /// @throws {Error} If deserialization fails
    #[wasm_bindgen(js_name = fromBytes)]
    pub fn from_bytes(data: &[u8]) -> Result<WasmPqcBinaryFormat, JsValue> {
        let inner =
            PqcBinaryFormat::from_bytes(data).map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(Self { inner })
    }

    /// Serialize an authenticated envelope (flags `withAdditionalAuth()`):
    /// the layout `toBytes()` writes, then a KMAC256 tag under `key` (at
    /// least 32 bytes)
    #[wasm_bindgen(js_name = toBytesAuthenticated)]
    pub fn to_bytes_authenticated(&self, key: &[u8]) -> Result<Vec<u8>, JsValue> {
        self.inner
            .to_bytes_authenticated(key)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Deserialize an authenticated envelope, its checksum and its KMAC256
    /// tag under `key` checked before its metadata is read. A reader that
    /// requires authentication calls this, never `fromBytes()`
    #[wasm_bindgen(js_name = fromBytesAuthenticated)]
    pub fn from_bytes_authenticated(
        data: &[u8],
        key: &[u8],
    ) -> Result<WasmPqcBinaryFormat, JsValue> {
        let inner = PqcBinaryFormat::from_bytes_authenticated(data, key)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(Self { inner })
    }

    /// The associated data a writer gives its AEAD for this algorithm and
    /// these flags: the envelope's first eight bytes
    #[wasm_bindgen(js_name = associatedData)]
    pub fn associated_data(algorithm: &WasmAlgorithm, flags: &WasmFormatFlags) -> Vec<u8> {
        PqcBinaryFormat::associated_data(algorithm.inner, flags.inner).to_vec()
    }

    /// This envelope's associated data: what a reader gives its AEAD
    #[wasm_bindgen(js_name = headerAssociatedData)]
    pub fn header_associated_data(&self) -> Vec<u8> {
        self.inner.header_associated_data().to_vec()
    }

    /// The metadata: the encryption, KEM, signature and compression
    /// parameters and the custom fields a reader needs
    #[wasm_bindgen(getter)]
    pub fn metadata(&self) -> WasmPqcMetadata {
        WasmPqcMetadata::from_rust(self.inner.metadata())
    }

    /// Validate the format structure
    ///
    /// @throws {Error} If validation fails
    pub fn validate(&self) -> Result<(), JsValue> {
        self.inner
            .validate()
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Get algorithm
    ///
    /// @returns {WasmAlgorithm} Algorithm used
    #[wasm_bindgen(getter)]
    pub fn algorithm(&self) -> WasmAlgorithm {
        WasmAlgorithm {
            inner: self.inner.algorithm(),
        }
    }

    /// Get encrypted data
    ///
    /// @returns {Uint8Array} Encrypted data
    #[wasm_bindgen(getter)]
    pub fn data(&self) -> Vec<u8> {
        self.inner.data().to_vec()
    }

    /// Get format flags
    ///
    /// @returns {WasmFormatFlags} Format flags
    #[wasm_bindgen(getter)]
    pub fn flags(&self) -> WasmFormatFlags {
        WasmFormatFlags {
            inner: self.inner.flags(),
        }
    }

    /// Get total serialized size
    ///
    /// @returns {number} Size in bytes
    #[wasm_bindgen(js_name = totalSize)]
    pub fn total_size(&self) -> usize {
        self.inner.total_size()
    }
}

/// Get the PQC Binary Format version
#[wasm_bindgen(js_name = getVersion)]
pub fn get_version() -> String {
    crate::VERSION.to_string()
}

/// Get the PQC Binary Format spec version
#[wasm_bindgen(js_name = getBinaryVersion)]
pub fn get_binary_version() -> u8 {
    crate::PQC_BINARY_VERSION
}
