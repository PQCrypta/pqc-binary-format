//! Error types for PQC Binary Format operations.

use thiserror::Error;

/// Result type alias for PQC Binary Format operations
pub type Result<T> = std::result::Result<T, CryptoError>;

/// Comprehensive error type for binary format operations
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    /// Binary format parsing or validation error
    #[error("Binary format error: {0}")]
    BinaryFormatError(String),

    /// Invalid input parameters
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    /// Serialization failed
    #[error("Serialization failed: {0}")]
    SerializationFailed(String),

    /// Deserialization failed
    #[error("Deserialization failed: {0}")]
    DeserializationFailed(String),

    /// Invalid algorithm identifier
    #[error("Unknown algorithm: {0}")]
    UnknownAlgorithm(String),

    /// Checksum verification failed
    #[error("Checksum validation failed")]
    ChecksumMismatch,

    /// The envelope sets the authentication flag (bit 2): it is written with
    /// `to_bytes_authenticated` and read with `from_bytes_authenticated`
    #[error("The envelope is authenticated (flag 0x04): write and read it with a key")]
    AuthenticationKeyRequired,

    /// A keyed reader or writer was given an envelope without the
    /// authentication flag (bit 2): it carries no tag
    #[error("The envelope is not authenticated (flag 0x04 clear): it carries no tag")]
    NotAuthenticated,

    /// The authentication tag is not the given key's for these bytes
    #[error("Authentication tag verification failed")]
    AuthenticationFailed,

    /// Invalid magic bytes
    #[error("Invalid magic bytes")]
    InvalidMagic,

    /// Unsupported format version
    #[error("Unsupported version: {0:#x}")]
    UnsupportedVersion(u8),

    /// Metadata validation error
    #[error("Metadata validation error: {0}")]
    MetadataError(String),
}
