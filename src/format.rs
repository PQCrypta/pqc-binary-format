//! Core binary format implementation with serialization and validation.

use crate::{
    PQC_BINARY_VERSION, PQC_MAGIC, Result, algorithm::Algorithm, error::CryptoError,
    metadata::PqcMetadata,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Fixed header size in bytes: magic(4) + version(1) + algorithm_id(2) +
/// flags(1) + metadata_len(4) + data_len(8) is split across the metadata
/// section, so the bytes preceding the metadata section total 12.
const HEADER_SIZE: usize = 12;

/// SHA-256 checksum size in bytes.
const CHECKSUM_SIZE: usize = 32;

/// Size in bytes of the tag an authenticated envelope (flag bit 2) carries
/// after its checksum: KMAC256 with a 256-bit output.
pub const AUTH_TAG_SIZE: usize = 32;

/// The shortest key an authenticated envelope is written or read with: 32
/// bytes, KMAC256's 256-bit security strength.
pub const AUTH_KEY_MIN_SIZE: usize = 32;

/// KMAC256's customization string S for the tag (NIST SP 800-185 §4.2): a
/// key that is also used elsewhere gives this format other tags than it gives
/// that use.
const AUTH_CUSTOMIZATION: &[u8] = b"PQC binary format v1 authentication tag";

/// The flag bits version 1 defines: compression, streaming, authenticated,
/// experimental. The other four are reserved and must be zero.
const DEFINED_FLAGS: u8 = 0x0F;

/// Equality of two 32-byte values in constant time (`subtle`): neither a
/// checksum nor a tag comparison tells through its timing how many bytes
/// matched.
fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    bool::from(a[..].ct_eq(&b[..]))
}

/// PQC Binary Format v1.0 specification
///
/// This structure represents encrypted data in a standardized, self-describing format
/// compatible across all post-quantum cryptographic algorithms.
///
/// # Example
///
/// ```
/// use pqc_binary_format::{PqcBinaryFormat, Algorithm, PqcMetadata, EncParameters};
/// use std::collections::HashMap;
///
/// let metadata = PqcMetadata {
///     enc_params: EncParameters {
///         iv: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
///         tag: vec![1; 16],
///         params: HashMap::new(),
///     },
///     ..Default::default()
/// };
///
/// let format = PqcBinaryFormat::new(
///     Algorithm::Hybrid,
///     metadata,
///     vec![1, 2, 3, 4, 5],
///);
///
/// // Serialize to bytes
/// let bytes = format.to_bytes().unwrap();
///
/// // Deserialize and verify
/// let recovered = PqcBinaryFormat::from_bytes(&bytes).unwrap();
/// assert_eq!(format, recovered);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PqcBinaryFormat {
    /// Magic bytes - always "PQC\x01"
    pub magic: [u8; 4],
    /// Format version - currently 0x01
    pub version: u8,
    /// Algorithm identifier
    pub algorithm: Algorithm,
    /// Feature flags
    pub flags: u8,
    /// Algorithm-specific metadata
    pub metadata: PqcMetadata,
    /// Encrypted data payload
    pub data: Vec<u8>,
    /// SHA-256 checksum of the entire structure (excluding this field)
    pub checksum: [u8; 32],
}

/// Feature flags for PQC Binary Format
///
/// Indicates optional features used in the encrypted data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatFlags(u8);

impl FormatFlags {
    /// Create new flags with all features disabled
    #[must_use]
    pub const fn new() -> Self {
        Self(0)
    }

    /// Enable compression flag (bit 0)
    #[must_use]
    pub const fn with_compression(mut self) -> Self {
        self.0 |= 0x01;
        self
    }

    /// Enable streaming flag (bit 1)
    #[must_use]
    pub const fn with_streaming(mut self) -> Self {
        self.0 |= 0x02;
        self
    }

    /// Enable additional authentication (bit 2): the envelope carries a
    /// KMAC256 tag under a shared key after its checksum, and is written with
    /// [`PqcBinaryFormat::to_bytes_authenticated`] and read with
    /// [`PqcBinaryFormat::from_bytes_authenticated`]
    #[must_use]
    pub const fn with_additional_auth(mut self) -> Self {
        self.0 |= 0x04;
        self
    }

    /// Enable experimental features flag (bit 3)
    #[must_use]
    pub const fn with_experimental(mut self) -> Self {
        self.0 |= 0x08;
        self
    }

    /// Check if compression is enabled
    #[must_use]
    pub const fn has_compression(self) -> bool {
        (self.0 & 0x01) != 0
    }

    /// Check if streaming is enabled
    #[must_use]
    pub const fn has_streaming(self) -> bool {
        (self.0 & 0x02) != 0
    }

    /// Check if additional authentication is enabled: the envelope is written
    /// and read with a key
    #[must_use]
    pub const fn has_additional_auth(self) -> bool {
        (self.0 & 0x04) != 0
    }

    /// Check if experimental features are enabled
    #[must_use]
    pub const fn has_experimental(self) -> bool {
        (self.0 & 0x08) != 0
    }

    /// Get raw flags value
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self.0
    }

    /// Create flags from u8 value
    #[must_use]
    pub const fn from_u8(value: u8) -> Self {
        Self(value)
    }
}

impl Default for FormatFlags {
    fn default() -> Self {
        Self::new()
    }
}

impl PqcBinaryFormat {
    /// Create a new PQC binary format structure with default flags
    ///
    /// The checksum is automatically calculated and set.
    ///
    /// # Example
    ///
    /// ```
    /// use pqc_binary_format::{PqcBinaryFormat, Algorithm, PqcMetadata, EncParameters};
    /// use std::collections::HashMap;
    ///
    /// let metadata = PqcMetadata {
    ///     enc_params: EncParameters {
    ///         iv: vec![1; 12],
    ///         tag: vec![1; 16],
    ///         params: HashMap::new(),
    ///     },
    ///     ..Default::default()
    /// };
    ///
    /// let format = PqcBinaryFormat::new(
    ///     Algorithm::PostQuantum,
    ///     metadata,
    ///     vec![1, 2, 3],
    /// );
    /// ```
    #[must_use]
    pub fn new(algorithm: Algorithm, metadata: PqcMetadata, data: Vec<u8>) -> Self {
        let mut format = Self {
            magic: PQC_MAGIC,
            version: PQC_BINARY_VERSION,
            algorithm,
            flags: FormatFlags::new().as_u8(),
            metadata,
            data,
            checksum: [0u8; 32],
        };

        // Calculate and set checksum
        format.checksum = format.calculate_checksum();
        format
    }

    /// Create with specific flags
    ///
    /// # Example
    ///
    /// ```
    /// use pqc_binary_format::{PqcBinaryFormat, Algorithm, PqcMetadata, FormatFlags, EncParameters};
    /// use std::collections::HashMap;
    ///
    /// let metadata = PqcMetadata {
    ///     enc_params: EncParameters {
    ///         iv: vec![1; 12],
    ///         tag: vec![1; 16],
    ///         params: HashMap::new(),
    ///     },
    ///     ..Default::default()
    /// };
    ///
    /// let flags = FormatFlags::new().with_compression().with_streaming();
    ///
    /// let format = PqcBinaryFormat::with_flags(
    ///     Algorithm::Hybrid,
    ///     flags,
    ///     metadata,
    ///     vec![1, 2, 3],
    /// );
    ///
    /// assert!(format.flags().has_compression());
    /// assert!(format.flags().has_streaming());
    /// ```
    #[must_use]
    pub fn with_flags(
        algorithm: Algorithm,
        flags: FormatFlags,
        metadata: PqcMetadata,
        data: Vec<u8>,
    ) -> Self {
        let mut format = Self {
            magic: PQC_MAGIC,
            version: PQC_BINARY_VERSION,
            algorithm,
            flags: flags.as_u8(),
            metadata,
            data,
            checksum: [0u8; 32],
        };

        format.checksum = format.calculate_checksum();
        format
    }

    /// Serialize to binary format
    ///
    /// # Errors
    ///
    /// Returns [`CryptoError::BinaryFormatError`] if:
    /// - Format validation fails
    /// - Binary serialization fails
    ///
    /// # Example
    ///
    /// ```
    /// use pqc_binary_format::{PqcBinaryFormat, Algorithm, PqcMetadata, EncParameters};
    /// use std::collections::HashMap;
    ///
    /// # let metadata = PqcMetadata {
    /// #     enc_params: EncParameters {
    /// #         iv: vec![1; 12],
    /// #         tag: vec![1; 16],
    /// #         params: HashMap::new(),
    /// #     },
    /// #     ..Default::default()
    /// # };
    /// # let format = PqcBinaryFormat::new(Algorithm::Hybrid, metadata, vec![1, 2, 3]);
    /// let bytes = format.to_bytes().unwrap();
    /// // Send bytes over network or save to file
    /// ```
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        // Validate format before serialization
        self.validate()?;
        if self.flags().has_additional_auth() {
            return Err(CryptoError::AuthenticationKeyRequired);
        }
        Ok(self.serialize_with_checksum())
    }

    /// Serialize an authenticated envelope (flag bit 2): the layout
    /// [`to_bytes`](Self::to_bytes) writes, then a 32-byte tag,
    /// KMAC256(`key`, every byte before the tag, 256 bits, "PQC binary format
    /// v1 authentication tag") (NIST SP 800-185).
    ///
    /// Unlike the checksum, which anyone can recompute after changing a byte,
    /// the tag can be made only with the key: a reader holding the key knows
    /// the header, the metadata and the payload are as the writer wrote them.
    ///
    /// # Errors
    ///
    /// [`CryptoError::NotAuthenticated`] if the flags do not set
    /// [`FormatFlags::with_additional_auth`], [`CryptoError::InvalidInput`] for
    /// a key shorter than [`AUTH_KEY_MIN_SIZE`], or what
    /// [`validate`](Self::validate) returns.
    ///
    /// # Example
    ///
    /// ```
    /// use pqc_binary_format::{Algorithm, EncParameters, FormatFlags, PqcBinaryFormat, PqcMetadata};
    ///
    /// let metadata = PqcMetadata {
    ///     enc_params: EncParameters { iv: vec![1; 12], tag: vec![2; 16], params: Default::default() },
    ///     ..Default::default()
    /// };
    /// let flags = FormatFlags::new().with_additional_auth();
    /// let format = PqcBinaryFormat::with_flags(Algorithm::MlKem1024, flags, metadata, vec![3; 64]);
    ///
    /// let key = [7u8; 32];
    /// let bytes = format.to_bytes_authenticated(&key).unwrap();
    /// assert_eq!(PqcBinaryFormat::from_bytes_authenticated(&bytes, &key).unwrap(), format);
    /// // Without the key, or with another, it does not read
    /// assert!(PqcBinaryFormat::from_bytes(&bytes).is_err());
    /// assert!(PqcBinaryFormat::from_bytes_authenticated(&bytes, &[8u8; 32]).is_err());
    /// ```
    pub fn to_bytes_authenticated(&self, key: &[u8]) -> Result<Vec<u8>> {
        self.validate()?;
        if !self.flags().has_additional_auth() {
            return Err(CryptoError::NotAuthenticated);
        }
        check_auth_key(key)?;
        let mut buf = self.serialize_with_checksum();
        let mut tag = [0u8; AUTH_TAG_SIZE];
        crate::auth::kmac256(key, &[&buf], &mut tag, AUTH_CUSTOMIZATION);
        buf.extend_from_slice(&tag);
        Ok(buf)
    }

    /// The packed little-endian layout of the specification (PQC-001,
    /// section 3): magic[4] | version[1] | algorithm_id[2 LE] | flags[1]
    /// | metadata_len[4 LE] | metadata(JSON) | data_len[8 LE] | data
    /// | checksum[32]
    fn serialize_with_checksum(&self) -> Vec<u8> {
        let mut buf = self.serialize_prefix();
        let checksum: [u8; 32] = Sha256::digest(&buf).into();
        buf.extend_from_slice(&checksum);
        buf
    }

    /// The associated data a writer gives its AEAD (AES-256-GCM,
    /// ChaCha20-Poly1305) when it encrypts the payload: the envelope's first
    /// eight bytes, magic ‖ version ‖ algorithm_id (LE) ‖ flags, which are
    /// known before the ciphertext is.
    ///
    /// Bound so, the payload decrypts only under the header it was written
    /// with: an envelope whose algorithm identifier was swapped for another,
    /// or whose flags were changed (the authentication flag cleared and its
    /// tag dropped, say), fails the AEAD's own tag check, though its checksum
    /// was recomputed.
    ///
    /// # Example
    ///
    /// ```
    /// use pqc_binary_format::{Algorithm, FormatFlags, PqcBinaryFormat};
    ///
    /// let aad = PqcBinaryFormat::associated_data(Algorithm::MlKem1024, FormatFlags::new());
    /// assert_eq!(aad, [0x50, 0x51, 0x43, 0x01, 0x01, 0x02, 0x02, 0x00]);
    /// ```
    #[must_use]
    pub fn associated_data(algorithm: Algorithm, flags: FormatFlags) -> [u8; 8] {
        let id = algorithm.as_id().to_le_bytes();
        [
            PQC_MAGIC[0],
            PQC_MAGIC[1],
            PQC_MAGIC[2],
            PQC_MAGIC[3],
            PQC_BINARY_VERSION,
            id[0],
            id[1],
            flags.as_u8(),
        ]
    }

    /// This envelope's associated data ([`associated_data`](Self::associated_data)):
    /// what a reader gives its AEAD when it decrypts the payload.
    #[must_use]
    pub fn header_associated_data(&self) -> [u8; 8] {
        Self::associated_data(self.algorithm, self.flags())
    }

    /// Serialize every field preceding the checksum, in spec order. The SHA-256
    /// of this byte sequence is the integrity checksum.
    ///
    /// Lengths are written as the spec's fixed-width little-endian integers. A
    /// metadata section larger than `u32::MAX` (4 GB) is saturated to `u32::MAX`;
    /// such inputs are rejected by the practical size limits in any caller.
    fn serialize_prefix(&self) -> Vec<u8> {
        let metadata = self.metadata.to_json_bytes();
        let mut buf = Vec::with_capacity(HEADER_SIZE + metadata.len() + self.data.len());
        buf.extend_from_slice(&self.magic);
        buf.push(self.version);
        buf.extend_from_slice(&self.algorithm.as_id().to_le_bytes());
        buf.push(self.flags);
        let metadata_len = u32::try_from(metadata.len()).unwrap_or(u32::MAX);
        buf.extend_from_slice(&metadata_len.to_le_bytes());
        buf.extend_from_slice(&metadata);
        buf.extend_from_slice(&(self.data.len() as u64).to_le_bytes());
        buf.extend_from_slice(&self.data);
        buf
    }

    /// Deserialize from binary format with checksum verification
    ///
    /// # Errors
    ///
    /// Returns [`CryptoError::BinaryFormatError`] if:
    /// - Binary deserialization fails
    /// - Format validation fails after deserialization
    /// - Checksum verification fails
    ///
    /// # Example
    ///
    /// ```
    /// use pqc_binary_format::PqcBinaryFormat;
    ///
    /// # use pqc_binary_format::{Algorithm, PqcMetadata, EncParameters};
    /// # use std::collections::HashMap;
    /// # let metadata = PqcMetadata {
    /// #     enc_params: EncParameters {
    /// #         iv: vec![1; 12],
    /// #         tag: vec![1; 16],
    /// #         params: HashMap::new(),
    /// #     },
    /// #     ..Default::default()
    /// # };
    /// # let format = PqcBinaryFormat::new(Algorithm::Hybrid, metadata, vec![1, 2, 3]);
    /// # let bytes = format.to_bytes().unwrap();
    /// let recovered = PqcBinaryFormat::from_bytes(&bytes).unwrap();
    /// ```
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::parse(data, None)
    }

    /// Deserialize an authenticated envelope (flag bit 2), checking its
    /// checksum and then its KMAC256 tag under `key` before its metadata is
    /// parsed: nothing of an envelope that does not authenticate is read.
    ///
    /// A reader that requires authentication calls this, never
    /// [`from_bytes`](Self::from_bytes): an envelope whose flag was cleared,
    /// its tag dropped and its checksum recomputed is refused here
    /// ([`CryptoError::NotAuthenticated`]), though `from_bytes` would read it.
    ///
    /// # Errors
    ///
    /// [`CryptoError::AuthenticationFailed`] if the tag is not this key's for
    /// these bytes, [`CryptoError::NotAuthenticated`] if the envelope does not
    /// set the flag, [`CryptoError::InvalidInput`] for a key shorter than
    /// [`AUTH_KEY_MIN_SIZE`], and what [`from_bytes`](Self::from_bytes)
    /// returns.
    pub fn from_bytes_authenticated(data: &[u8], key: &[u8]) -> Result<Self> {
        check_auth_key(key)?;
        Self::parse(data, Some(key))
    }

    /// Both readers: the fixed fields and lengths, the checksum, the tag where
    /// `key` is given, and only then the metadata and the payload.
    fn parse(data: &[u8], key: Option<&[u8]>) -> Result<Self> {
        // What follows the payload: the checksum, and the tag if authenticated
        let trailer = CHECKSUM_SIZE + if key.is_some() { AUTH_TAG_SIZE } else { 0 };
        // Smallest valid envelope: 12-byte pre-metadata header + 0-byte metadata
        // + 8-byte data length + 0-byte data + the trailer (52 bytes, or 84
        // authenticated).
        let min_size = HEADER_SIZE + 8 + trailer;
        if data.len() < min_size {
            return Err(CryptoError::BinaryFormatError(format!(
                "Buffer too small: {} bytes, minimum {min_size}",
                data.len(),
            )));
        }

        // Magic bytes
        let magic: [u8; 4] = [data[0], data[1], data[2], data[3]];
        if magic != PQC_MAGIC {
            return Err(CryptoError::InvalidMagic);
        }

        // Version
        let version = data[4];
        if version != PQC_BINARY_VERSION {
            return Err(CryptoError::UnsupportedVersion(version));
        }

        // Algorithm ID (little-endian) + flags
        let algorithm_id = u16::from_le_bytes([data[5], data[6]]);
        let algorithm = Algorithm::from_id(algorithm_id).ok_or_else(|| {
            CryptoError::UnknownAlgorithm(format!("Invalid algorithm ID: {algorithm_id:#x}"))
        })?;
        let flags = data[7];
        check_flags(flags)?;
        match (FormatFlags(flags).has_additional_auth(), key.is_some()) {
            (true, false) => return Err(CryptoError::AuthenticationKeyRequired),
            (false, true) => return Err(CryptoError::NotAuthenticated),
            _ => {}
        }

        // Metadata length (little-endian); the section is parsed once the
        // bytes are verified
        let metadata_len = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
        let meta_start = HEADER_SIZE;
        let meta_end = meta_start
            .checked_add(metadata_len)
            .ok_or_else(|| CryptoError::BinaryFormatError("Metadata length overflow".into()))?;
        if meta_end.saturating_add(trailer) > data.len() {
            return Err(CryptoError::BinaryFormatError(
                "Metadata length exceeds buffer".into(),
            ));
        }

        // Data length (little-endian) + data section
        let len_end = meta_end + 8;
        if len_end.saturating_add(trailer) > data.len() {
            return Err(CryptoError::BinaryFormatError(
                "Truncated before data length".into(),
            ));
        }
        let mut data_len_bytes = [0u8; 8];
        data_len_bytes.copy_from_slice(&data[meta_end..len_end]);
        let data_len = usize::try_from(u64::from_le_bytes(data_len_bytes))
            .map_err(|_| CryptoError::BinaryFormatError("Data length exceeds usize".into()))?;
        let data_end = len_end
            .checked_add(data_len)
            .ok_or_else(|| CryptoError::BinaryFormatError("Data length overflow".into()))?;
        let expected = data_end
            .checked_add(trailer)
            .ok_or_else(|| CryptoError::BinaryFormatError("Data length overflow".into()))?;
        if expected != data.len() {
            return Err(CryptoError::BinaryFormatError(format!(
                "Length mismatch: expected {expected} bytes, got {}",
                data.len()
            )));
        }

        // Verify checksum over everything preceding it (constant-time compare).
        // The exact-length check above guarantees the trailer's bytes.
        let checksum_end = data_end + CHECKSUM_SIZE;
        let mut stored = [0u8; 32];
        stored.copy_from_slice(&data[data_end..checksum_end]);
        let calculated: [u8; 32] = Sha256::digest(&data[..data_end]).into();
        if !constant_time_eq(&stored, &calculated) {
            return Err(CryptoError::ChecksumMismatch);
        }

        // The tag over everything preceding it, checksum included
        if let Some(key) = key {
            let mut tag = [0u8; AUTH_TAG_SIZE];
            crate::auth::kmac256(key, &[&data[..checksum_end]], &mut tag, AUTH_CUSTOMIZATION);
            let mut carried = [0u8; AUTH_TAG_SIZE];
            carried.copy_from_slice(&data[checksum_end..]);
            if !constant_time_eq(&carried, &tag) {
                return Err(CryptoError::AuthenticationFailed);
            }
        }

        let metadata = PqcMetadata::from_json_bytes(&data[meta_start..meta_end])?;
        let payload = data[len_end..data_end].to_vec();

        let format = Self {
            magic,
            version,
            algorithm,
            flags,
            metadata,
            data: payload,
            checksum: stored,
        };
        format.validate()?;
        Ok(format)
    }

    /// Validate the binary format structure
    ///
    /// # Errors
    ///
    /// Returns [`CryptoError`] if:
    /// - Magic bytes are invalid
    /// - Version is unsupported
    /// - Algorithm ID is invalid
    /// - Metadata validation fails
    pub fn validate(&self) -> Result<()> {
        // Check magic bytes
        if self.magic != PQC_MAGIC {
            return Err(CryptoError::InvalidMagic);
        }

        // Check version
        if self.version != PQC_BINARY_VERSION {
            return Err(CryptoError::UnsupportedVersion(self.version));
        }

        check_flags(self.flags)?;

        // Validate algorithm
        if Algorithm::from_id(self.algorithm.as_id()).is_none() {
            return Err(CryptoError::UnknownAlgorithm(format!(
                "Invalid algorithm ID: {:#x}",
                self.algorithm.as_id()
            )));
        }

        // Validate metadata
        self.metadata.validate()?;

        Ok(())
    }

    /// Update the checksum field with the calculated checksum
    ///
    /// Call this after modifying any fields to maintain integrity.
    pub fn update_checksum(&mut self) {
        self.checksum = self.calculate_checksum();
    }

    /// Calculate the SHA-256 integrity checksum over all fields preceding it.
    ///
    /// Equivalent to `SHA-256(serialize_prefix())`, where the metadata is the
    /// canonical (sorted-key) JSON section — matching the deterministic checksum
    /// definition in Section 3.3 of the specification.
    fn calculate_checksum(&self) -> [u8; 32] {
        Sha256::digest(self.serialize_prefix()).into()
    }

    /// Get format flags
    #[must_use]
    pub fn flags(&self) -> FormatFlags {
        FormatFlags(self.flags)
    }

    /// Get algorithm
    #[must_use]
    pub const fn algorithm(&self) -> Algorithm {
        self.algorithm
    }

    /// Get encrypted data
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Get metadata
    #[must_use]
    pub const fn metadata(&self) -> &PqcMetadata {
        &self.metadata
    }

    /// Get total size of the binary format when serialized: with the tag for
    /// an authenticated envelope, 0 for one that does not validate
    #[must_use]
    pub fn total_size(&self) -> usize {
        if self.validate().is_err() {
            return 0;
        }
        let tag = if self.flags().has_additional_auth() {
            AUTH_TAG_SIZE
        } else {
            0
        };
        self.serialize_prefix().len() + CHECKSUM_SIZE + tag
    }
}

/// A flags byte version 1 accepts: no reserved bit set.
fn check_flags(flags: u8) -> Result<()> {
    if flags & !DEFINED_FLAGS == 0 {
        Ok(())
    } else {
        Err(CryptoError::BinaryFormatError(format!(
            "Reserved flag bits set: {flags:#04x}"
        )))
    }
}

/// A key an authenticated envelope accepts: at least [`AUTH_KEY_MIN_SIZE`] bytes.
fn check_auth_key(key: &[u8]) -> Result<()> {
    if key.len() >= AUTH_KEY_MIN_SIZE {
        Ok(())
    } else {
        Err(CryptoError::InvalidInput(format!(
            "An authentication key is at least {AUTH_KEY_MIN_SIZE} bytes, not {}",
            key.len()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EncParameters;
    use std::collections::HashMap;

    #[test]
    fn test_format_flags() {
        let flags = FormatFlags::new().with_compression().with_streaming();

        assert!(flags.has_compression());
        assert!(flags.has_streaming());
        assert!(!flags.has_additional_auth());
        assert!(!flags.has_experimental());
    }

    #[test]
    fn test_binary_format_roundtrip() {
        let metadata = PqcMetadata {
            enc_params: EncParameters {
                iv: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
                tag: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
                params: HashMap::new(),
            },
            ..Default::default()
        };

        let original = PqcBinaryFormat::new(Algorithm::Hybrid, metadata, vec![1, 2, 3, 4, 5]);

        let bytes = original.to_bytes().unwrap();
        let deserialized = PqcBinaryFormat::from_bytes(&bytes).unwrap();

        assert_eq!(original, deserialized);
    }

    #[test]
    fn test_checksum_validation() {
        let metadata = PqcMetadata {
            enc_params: EncParameters {
                iv: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
                tag: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
                params: HashMap::new(),
            },
            ..Default::default()
        };

        let format = PqcBinaryFormat::new(Algorithm::PostQuantum, metadata, vec![1, 2, 3, 4, 5]);

        let mut bytes = format.to_bytes().unwrap();

        // Corrupt the data
        if let Some(byte) = bytes.last_mut() {
            *byte = byte.wrapping_add(1);
        }

        // Should fail checksum validation
        assert!(PqcBinaryFormat::from_bytes(&bytes).is_err());
    }

    #[test]
    fn test_flags_roundtrip() {
        let metadata = PqcMetadata {
            enc_params: EncParameters {
                iv: vec![1; 12],
                tag: vec![1; 16],
                params: HashMap::new(),
            },
            ..Default::default()
        };

        let flags = FormatFlags::new()
            .with_compression()
            .with_streaming()
            .with_experimental();

        let format =
            PqcBinaryFormat::with_flags(Algorithm::QuadLayer, flags, metadata, vec![1, 2, 3]);

        let bytes = format.to_bytes().unwrap();
        let recovered = PqcBinaryFormat::from_bytes(&bytes).unwrap();

        assert!(recovered.flags().has_compression());
        assert!(recovered.flags().has_streaming());
        assert!(!recovered.flags().has_additional_auth());
        assert!(recovered.flags().has_experimental());
    }
}
