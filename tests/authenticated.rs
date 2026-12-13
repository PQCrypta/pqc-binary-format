//! Authenticated envelopes (flag bit 2): a KMAC256 tag under a shared key
//! after the checksum. What the tag adds over the checksum is that changing
//! a byte and recomputing the checksum, which anyone can do, no longer gives
//! an envelope the reader accepts.

use std::collections::HashMap;

use pqc_binary_format::{
    AUTH_KEY_MIN_SIZE, AUTH_TAG_SIZE, Algorithm, CryptoError, EncParameters, FormatFlags,
    PqcBinaryFormat, PqcMetadata,
};
use sha2::{Digest, Sha256};

/// The known-answer envelope's key: 0x00..0x1F
fn key() -> Vec<u8> {
    (0u8..32).collect()
}

fn envelope(flags: FormatFlags) -> PqcBinaryFormat {
    let metadata = PqcMetadata {
        enc_params: EncParameters {
            iv: vec![0x11; 12],
            tag: vec![0x22; 16],
            params: HashMap::new(),
        },
        ..Default::default()
    };
    PqcBinaryFormat::with_flags(
        Algorithm::MlKem1024,
        flags,
        metadata,
        b"PQC binary format".to_vec(),
    )
}

fn authenticated() -> PqcBinaryFormat {
    envelope(FormatFlags::new().with_additional_auth())
}

/// The checksum recomputed over the bytes before it, as anyone can
fn rechecksum(bytes: &mut [u8], checksum_at: usize) {
    let sum: [u8; 32] = Sha256::digest(&bytes[..checksum_at]).into();
    bytes[checksum_at..checksum_at + 32].copy_from_slice(&sum);
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// The envelope every implementation writes for these inputs: the Go
/// binding's test holds it to the same bytes, and its tag was checked
/// against pycryptodome's KMAC256
const KNOWN_ANSWER: &str = concat!(
    "50514301010202045c0000007b22656e6372797074696f6e5f706172616d73223a7b226976223a22",
    "45524552455245524552455245524552222c22706172616d73223a7b7d2c22746167223a22496949",
    "694969496949694969496949694969496949673d3d227d7d11000000000000005051432062696e61",
    "727920666f726d61742c2b4c9454af0c5cf9ed26265337eef790ba9bcd27a5ff423b95b3cfadba63",
    "1a0803bfc211d08518d0fc992ffa6bd55d26024e74a2b84de319d952db7e41889c",
);

#[test]
fn the_known_answer_envelope() {
    let bytes = authenticated().to_bytes_authenticated(&key()).unwrap();
    assert_eq!(bytes, unhex(KNOWN_ANSWER));
    assert_eq!(
        PqcBinaryFormat::from_bytes_authenticated(&bytes, &key()).unwrap(),
        authenticated()
    );
}

#[test]
fn an_authenticated_envelope_round_trips_with_its_key() {
    let format = authenticated();
    let bytes = format.to_bytes_authenticated(&key()).unwrap();
    // The plain layout, then the tag
    let plain_len = envelope(FormatFlags::new()).to_bytes().unwrap().len();
    assert_eq!(bytes.len(), plain_len + AUTH_TAG_SIZE);
    assert_eq!(format.total_size(), bytes.len());
    assert_eq!(
        PqcBinaryFormat::from_bytes_authenticated(&bytes, &key()).unwrap(),
        format
    );
    // A longer key is a key too
    let long = vec![9u8; 64];
    let bytes = format.to_bytes_authenticated(&long).unwrap();
    assert_eq!(
        PqcBinaryFormat::from_bytes_authenticated(&bytes, &long).unwrap(),
        format
    );
}

#[test]
fn another_key_does_not_read_it() {
    let bytes = authenticated().to_bytes_authenticated(&key()).unwrap();
    let mut other = key();
    other[31] ^= 1;
    assert_eq!(
        PqcBinaryFormat::from_bytes_authenticated(&bytes, &other),
        Err(CryptoError::AuthenticationFailed)
    );
}

#[test]
fn a_changed_byte_with_its_checksum_recomputed_does_not_authenticate() {
    let bytes = authenticated().to_bytes_authenticated(&key()).unwrap();
    let checksum_at = bytes.len() - AUTH_TAG_SIZE - 32;
    // Every byte before the checksum: header, metadata and payload alike
    for i in 0..checksum_at {
        let mut changed = bytes.clone();
        changed[i] ^= 0x01;
        rechecksum(&mut changed, checksum_at);
        assert!(
            PqcBinaryFormat::from_bytes_authenticated(&changed, &key()).is_err(),
            "byte {i} changed and accepted"
        );
    }
    // The tag itself
    let mut changed = bytes.clone();
    *changed.last_mut().unwrap() ^= 0x80;
    assert_eq!(
        PqcBinaryFormat::from_bytes_authenticated(&changed, &key()),
        Err(CryptoError::AuthenticationFailed)
    );
}

/// The flag cleared, the tag dropped and the checksum recomputed: a plain
/// envelope again, which the keyed reader refuses, so a reader that requires
/// authentication is not talked out of it
#[test]
fn a_stripped_tag_is_refused_by_the_keyed_reader() {
    let mut bytes = authenticated().to_bytes_authenticated(&key()).unwrap();
    bytes.truncate(bytes.len() - AUTH_TAG_SIZE);
    bytes[7] &= !0x04;
    let checksum_at = bytes.len() - 32;
    rechecksum(&mut bytes, checksum_at);
    assert!(PqcBinaryFormat::from_bytes(&bytes).is_ok());
    assert_eq!(
        PqcBinaryFormat::from_bytes_authenticated(&bytes, &key()),
        Err(CryptoError::NotAuthenticated)
    );
}

#[test]
fn the_flag_and_the_key_go_together() {
    // An authenticated envelope is neither written nor read without a key
    assert_eq!(
        authenticated().to_bytes(),
        Err(CryptoError::AuthenticationKeyRequired)
    );
    let bytes = authenticated().to_bytes_authenticated(&key()).unwrap();
    assert_eq!(
        PqcBinaryFormat::from_bytes(&bytes),
        Err(CryptoError::AuthenticationKeyRequired)
    );
    // A plain one is neither written nor read with one
    let plain = envelope(FormatFlags::new());
    assert_eq!(
        plain.to_bytes_authenticated(&key()),
        Err(CryptoError::NotAuthenticated)
    );
    assert_eq!(
        PqcBinaryFormat::from_bytes_authenticated(&plain.to_bytes().unwrap(), &key()),
        Err(CryptoError::NotAuthenticated)
    );
}

#[test]
fn a_short_key_is_refused() {
    let short = vec![1u8; AUTH_KEY_MIN_SIZE - 1];
    assert!(matches!(
        authenticated().to_bytes_authenticated(&short),
        Err(CryptoError::InvalidInput(_))
    ));
    let bytes = authenticated().to_bytes_authenticated(&key()).unwrap();
    assert!(matches!(
        PqcBinaryFormat::from_bytes_authenticated(&bytes, &short),
        Err(CryptoError::InvalidInput(_))
    ));
}

#[test]
fn a_truncated_authenticated_envelope_is_refused() {
    let bytes = authenticated().to_bytes_authenticated(&key()).unwrap();
    for len in 0..bytes.len() {
        assert!(
            PqcBinaryFormat::from_bytes_authenticated(&bytes[..len], &key()).is_err(),
            "{len} bytes accepted"
        );
    }
}

#[test]
fn reserved_flag_bits_are_refused() {
    for bit in 4..8 {
        let flags = FormatFlags::from_u8(1 << bit);
        let format = envelope(flags);
        assert!(format.validate().is_err(), "bit {bit}");
        assert!(format.to_bytes().is_err(), "bit {bit}");
        // Set on the wire, with a right checksum
        let mut bytes = envelope(FormatFlags::new()).to_bytes().unwrap();
        bytes[7] = 1 << bit;
        let checksum_at = bytes.len() - 32;
        rechecksum(&mut bytes, checksum_at);
        assert!(PqcBinaryFormat::from_bytes(&bytes).is_err(), "bit {bit}");
    }
}

/// The header as the payload AEAD's associated data: the envelope's first
/// eight bytes, so a changed algorithm identifier or flags byte gives other
/// associated data, and the AEAD's tag no longer verifies
#[test]
fn the_associated_data_is_the_header() {
    let format = authenticated();
    let bytes = format.to_bytes_authenticated(&key()).unwrap();
    assert_eq!(format.header_associated_data(), bytes[..8]);
    assert_eq!(
        PqcBinaryFormat::associated_data(Algorithm::MlKem1024, format.flags()),
        bytes[..8]
    );
    assert_ne!(
        PqcBinaryFormat::associated_data(Algorithm::MlKem768, format.flags()),
        format.header_associated_data()
    );
    assert_ne!(
        PqcBinaryFormat::associated_data(Algorithm::MlKem1024, FormatFlags::new()),
        format.header_associated_data()
    );
}
