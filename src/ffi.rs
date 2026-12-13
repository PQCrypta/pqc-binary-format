//! C/C++ FFI bindings for PQC Binary Format
//!
//! This module provides C-compatible foreign function interface (FFI)
//! for use in C/C++ applications and Go (via cgo).

#![allow(missing_docs)]

use std::collections::HashMap;
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_uchar};
use std::ptr;
use std::slice;

use crate::{Algorithm, EncParameters, FormatFlags, KemParameters, PqcBinaryFormat, PqcMetadata};

/// The empty buffer an error returns
const NULL_BUFFER: ByteBuffer = ByteBuffer {
    data: ptr::null_mut(),
    len: 0,
    capacity: 0,
};

/// Opaque handle to PqcBinaryFormat
#[repr(C)]
pub struct PqcFormatHandle {
    _private: [u8; 0],
}

/// C-compatible byte buffer
#[repr(C)]
pub struct ByteBuffer {
    pub data: *mut c_uchar,
    pub len: usize,
    pub capacity: usize,
}

impl ByteBuffer {
    fn from_vec(vec: Vec<u8>) -> Self {
        let mut vec = vec;
        let data = vec.as_mut_ptr();
        let len = vec.len();
        let capacity = vec.capacity();
        std::mem::forget(vec);
        Self {
            data,
            len,
            capacity,
        }
    }
}

/// Free a byte buffer allocated by this library
///
/// # Safety
/// The buffer must have been allocated by this library
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_free_buffer(buffer: ByteBuffer) {
    unsafe {
        if !buffer.data.is_null() {
            drop(Vec::from_raw_parts(
                buffer.data,
                buffer.len,
                buffer.capacity,
            ));
        }
    }
}

/// Free a string allocated by this library
///
/// # Safety
/// The string must have been allocated by this library
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_free_string(s: *mut c_char) {
    unsafe {
        if !s.is_null() {
            drop(CString::from_raw(s));
        }
    }
}

/// Create a new PQC Binary Format structure
///
/// # Parameters
/// - `algorithm_id`: Algorithm identifier (see Algorithm enum)
/// - `iv`: IV/nonce bytes
/// - `iv_len`: Length of IV
/// - `tag`: Authentication tag bytes
/// - `tag_len`: Length of tag
/// - `data`: Encrypted data bytes
/// - `data_len`: Length of encrypted data
///
/// # Returns
/// Opaque handle to PqcBinaryFormat, or NULL on error
///
/// # Safety
/// All pointers must be valid. The returned handle must be freed with `pqc_format_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_new(
    algorithm_id: u16,
    iv: *const c_uchar,
    iv_len: usize,
    tag: *const c_uchar,
    tag_len: usize,
    data: *const c_uchar,
    data_len: usize,
) -> *mut PqcFormatHandle {
    unsafe {
        // Validate pointers
        if iv.is_null() || tag.is_null() || data.is_null() {
            return ptr::null_mut();
        }

        // Convert algorithm ID
        let algorithm = match Algorithm::from_id(algorithm_id) {
            Some(a) => a,
            None => return ptr::null_mut(),
        };

        // Convert byte slices
        let iv_vec = slice::from_raw_parts(iv, iv_len).to_vec();
        let tag_vec = slice::from_raw_parts(tag, tag_len).to_vec();
        let data_vec = slice::from_raw_parts(data, data_len).to_vec();

        // Create metadata
        let metadata = PqcMetadata {
            enc_params: EncParameters {
                iv: iv_vec,
                tag: tag_vec,
                params: HashMap::new(),
            },
            kem_params: None,
            sig_params: None,
            compression_params: None,
            custom: HashMap::new(),
        };

        // Create format
        let format = PqcBinaryFormat::new(algorithm, metadata, data_vec);

        Box::into_raw(Box::new(format)) as *mut PqcFormatHandle
    }
}

/// Create PQC Binary Format with KEM parameters
///
/// # Safety
/// All pointers must be valid
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_new_with_kem(
    algorithm_id: u16,
    iv: *const c_uchar,
    iv_len: usize,
    tag: *const c_uchar,
    tag_len: usize,
    kem_public_key: *const c_uchar,
    kem_public_key_len: usize,
    kem_ciphertext: *const c_uchar,
    kem_ciphertext_len: usize,
    data: *const c_uchar,
    data_len: usize,
) -> *mut PqcFormatHandle {
    unsafe {
        if iv.is_null()
            || tag.is_null()
            || kem_public_key.is_null()
            || kem_ciphertext.is_null()
            || data.is_null()
        {
            return ptr::null_mut();
        }

        let algorithm = match Algorithm::from_id(algorithm_id) {
            Some(a) => a,
            None => return ptr::null_mut(),
        };

        let metadata = PqcMetadata {
            enc_params: EncParameters {
                iv: slice::from_raw_parts(iv, iv_len).to_vec(),
                tag: slice::from_raw_parts(tag, tag_len).to_vec(),
                params: HashMap::new(),
            },
            kem_params: Some(KemParameters {
                public_key: slice::from_raw_parts(kem_public_key, kem_public_key_len).to_vec(),
                ciphertext: slice::from_raw_parts(kem_ciphertext, kem_ciphertext_len).to_vec(),
                params: HashMap::new(),
            }),
            sig_params: None,
            compression_params: None,
            custom: HashMap::new(),
        };

        let data_vec = slice::from_raw_parts(data, data_len).to_vec();
        let format = PqcBinaryFormat::new(algorithm, metadata, data_vec);

        Box::into_raw(Box::new(format)) as *mut PqcFormatHandle
    }
}

/// Serialize PQC Binary Format to bytes
///
/// # Parameters
/// - `handle`: Handle to PqcBinaryFormat
///
/// # Returns
/// ByteBuffer containing serialized data, or NULL buffer on error
///
/// # Safety
/// Handle must be valid. Returned buffer must be freed with `pqc_free_buffer`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_to_bytes(handle: *const PqcFormatHandle) -> ByteBuffer {
    unsafe {
        if handle.is_null() {
            return ByteBuffer {
                data: ptr::null_mut(),
                len: 0,
                capacity: 0,
            };
        }

        let format = &*(handle as *const PqcBinaryFormat);

        match format.to_bytes() {
            Ok(bytes) => ByteBuffer::from_vec(bytes),
            Err(_) => ByteBuffer {
                data: ptr::null_mut(),
                len: 0,
                capacity: 0,
            },
        }
    }
}

/// Deserialize PQC Binary Format from bytes
///
/// # Parameters
/// - `data`: Bytes to deserialize
/// - `len`: Length of data
///
/// # Returns
/// Handle to PqcBinaryFormat, or NULL on error
///
/// # Safety
/// Data pointer must be valid. Returned handle must be freed with `pqc_format_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_from_bytes(
    data: *const c_uchar,
    len: usize,
) -> *mut PqcFormatHandle {
    unsafe {
        if data.is_null() {
            return ptr::null_mut();
        }

        let bytes = slice::from_raw_parts(data, len);

        match PqcBinaryFormat::from_bytes(bytes) {
            Ok(format) => Box::into_raw(Box::new(format)) as *mut PqcFormatHandle,
            Err(_) => ptr::null_mut(),
        }
    }
}

/// Create a PQC Binary Format from its parts: the algorithm, the flags byte
/// and the metadata as the JSON section the envelope carries (every field:
/// encryption, KEM, signature and compression parameters, custom fields;
/// byte values base64-encoded), as `pqc_format_get_metadata_json` returns it
///
/// # Returns
/// Handle to PqcBinaryFormat, or NULL for an unknown algorithm, metadata that
/// does not parse, or a reserved flag bit
///
/// # Safety
/// Pointers must be valid for their lengths. The handle must be freed with
/// `pqc_format_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_new_from_parts(
    algorithm_id: u16,
    flags: u8,
    metadata_json: *const c_uchar,
    metadata_json_len: usize,
    data: *const c_uchar,
    data_len: usize,
) -> *mut PqcFormatHandle {
    unsafe {
        if metadata_json.is_null() || data.is_null() {
            return ptr::null_mut();
        }
        let Some(algorithm) = Algorithm::from_id(algorithm_id) else {
            return ptr::null_mut();
        };
        let Ok(metadata) =
            PqcMetadata::from_json_bytes(slice::from_raw_parts(metadata_json, metadata_json_len))
        else {
            return ptr::null_mut();
        };
        let format = PqcBinaryFormat::with_flags(
            algorithm,
            FormatFlags::from_u8(flags),
            metadata,
            slice::from_raw_parts(data, data_len).to_vec(),
        );
        if format.validate().is_err() {
            return ptr::null_mut();
        }
        Box::into_raw(Box::new(format)) as *mut PqcFormatHandle
    }
}

/// Serialize an authenticated envelope (flag bit 2): the layout
/// `pqc_format_to_bytes` writes, then a KMAC256 tag under `key`
///
/// # Returns
/// ByteBuffer with the envelope, or an empty one if the flag is clear, the
/// key is shorter than 32 bytes or the format does not validate
///
/// # Safety
/// Handle and key must be valid. The buffer must be freed with `pqc_free_buffer`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_to_bytes_authenticated(
    handle: *const PqcFormatHandle,
    key: *const c_uchar,
    key_len: usize,
) -> ByteBuffer {
    unsafe {
        if handle.is_null() || key.is_null() {
            return NULL_BUFFER;
        }
        let format = &*(handle as *const PqcBinaryFormat);
        match format.to_bytes_authenticated(slice::from_raw_parts(key, key_len)) {
            Ok(bytes) => ByteBuffer::from_vec(bytes),
            Err(_) => NULL_BUFFER,
        }
    }
}

/// Deserialize an authenticated envelope, its checksum and its KMAC256 tag
/// under `key` checked before its metadata is read. A reader that requires
/// authentication calls this, never `pqc_format_from_bytes`
///
/// # Returns
/// Handle to PqcBinaryFormat, or NULL if the envelope does not authenticate
/// under the key, is not authenticated, or does not parse
///
/// # Safety
/// Pointers must be valid for their lengths. The handle must be freed with
/// `pqc_format_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_from_bytes_authenticated(
    data: *const c_uchar,
    len: usize,
    key: *const c_uchar,
    key_len: usize,
) -> *mut PqcFormatHandle {
    unsafe {
        if data.is_null() || key.is_null() {
            return ptr::null_mut();
        }
        match PqcBinaryFormat::from_bytes_authenticated(
            slice::from_raw_parts(data, len),
            slice::from_raw_parts(key, key_len),
        ) {
            Ok(format) => Box::into_raw(Box::new(format)) as *mut PqcFormatHandle,
            Err(_) => ptr::null_mut(),
        }
    }
}

/// Write the associated data a writer gives its AEAD for an algorithm and a
/// flags byte (the envelope's first eight bytes) into `out`
///
/// # Returns
/// 0, or -1 for an unknown algorithm or a NULL `out`
///
/// # Safety
/// `out` must be valid for 8 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_associated_data(
    algorithm_id: u16,
    flags: u8,
    out: *mut c_uchar,
) -> c_int {
    unsafe {
        let Some(algorithm) = Algorithm::from_id(algorithm_id) else {
            return -1;
        };
        if out.is_null() {
            return -1;
        }
        let aad = PqcBinaryFormat::associated_data(algorithm, FormatFlags::from_u8(flags));
        ptr::copy_nonoverlapping(aad.as_ptr(), out, aad.len());
        0
    }
}

/// Get the flags byte
///
/// # Safety
/// Handle must be valid
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_get_flags(handle: *const PqcFormatHandle) -> u8 {
    unsafe {
        if handle.is_null() {
            return 0;
        }
        (*(handle as *const PqcBinaryFormat)).flags
    }
}

/// Get the metadata as the JSON section the envelope carries: the
/// encryption, KEM, signature and compression parameters and the custom
/// fields, byte values base64-encoded
///
/// # Safety
/// Handle must be valid. The buffer must be freed with `pqc_free_buffer`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_get_metadata_json(
    handle: *const PqcFormatHandle,
) -> ByteBuffer {
    unsafe {
        if handle.is_null() {
            return NULL_BUFFER;
        }
        let format = &*(handle as *const PqcBinaryFormat);
        ByteBuffer::from_vec(format.metadata().to_json_bytes())
    }
}

/// Get algorithm ID from format
///
/// # Safety
/// Handle must be valid
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_get_algorithm_id(handle: *const PqcFormatHandle) -> u16 {
    unsafe {
        if handle.is_null() {
            return 0;
        }

        let format = &*(handle as *const PqcBinaryFormat);
        format.algorithm().as_id()
    }
}

/// Get algorithm name from format
///
/// # Returns
/// Null-terminated string. Must be freed with `pqc_free_string`.
///
/// # Safety
/// Handle must be valid
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_get_algorithm_name(
    handle: *const PqcFormatHandle,
) -> *mut c_char {
    unsafe {
        if handle.is_null() {
            return ptr::null_mut();
        }

        let format = &*(handle as *const PqcBinaryFormat);
        let name = format.algorithm().name();

        match CString::new(name) {
            Ok(cstr) => cstr.into_raw(),
            Err(_) => ptr::null_mut(),
        }
    }
}

/// Get encrypted data from format
///
/// # Returns
/// ByteBuffer containing data. Must be freed with `pqc_free_buffer`.
///
/// # Safety
/// Handle must be valid
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_get_data(handle: *const PqcFormatHandle) -> ByteBuffer {
    unsafe {
        if handle.is_null() {
            return ByteBuffer {
                data: ptr::null_mut(),
                len: 0,
                capacity: 0,
            };
        }

        let format = &*(handle as *const PqcBinaryFormat);
        ByteBuffer::from_vec(format.data().to_vec())
    }
}

/// Validate format structure
///
/// # Returns
/// 0 on success, -1 on error
///
/// # Safety
/// Handle must be valid
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_validate(handle: *const PqcFormatHandle) -> c_int {
    unsafe {
        if handle.is_null() {
            return -1;
        }

        let format = &*(handle as *const PqcBinaryFormat);

        match format.validate() {
            Ok(()) => 0,
            Err(_) => -1,
        }
    }
}

/// Get total size of serialized format
///
/// # Safety
/// Handle must be valid
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_get_total_size(handle: *const PqcFormatHandle) -> usize {
    unsafe {
        if handle.is_null() {
            return 0;
        }

        let format = &*(handle as *const PqcBinaryFormat);
        format.total_size()
    }
}

/// Free a PqcBinaryFormat handle
///
/// # Safety
/// Handle must have been allocated by this library and not previously freed
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pqc_format_free(handle: *mut PqcFormatHandle) {
    unsafe {
        if !handle.is_null() {
            drop(Box::from_raw(handle as *mut PqcBinaryFormat));
        }
    }
}

/// Get library version string
///
/// # Returns
/// Null-terminated version string. Must be freed with `pqc_free_string`.
#[unsafe(no_mangle)]
pub extern "C" fn pqc_get_version() -> *mut c_char {
    match CString::new(crate::VERSION) {
        Ok(cstr) => cstr.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

/// Get binary format version
#[unsafe(no_mangle)]
pub extern "C" fn pqc_get_binary_version() -> u8 {
    crate::PQC_BINARY_VERSION
}

// Algorithm ID constants for C/C++: generated from the registry in
// `algorithm.rs`, one per algorithm, and re-exported here.
pub use crate::algorithm::c_constants::*;
