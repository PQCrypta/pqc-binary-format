//! KMAC256 (NIST SP 800-185 §4), the keyed function behind an authenticated
//! envelope's tag (flag bit 2): cSHAKE256 with the function name "KMAC" over
//! bytepad(encode_string(K), 136) ‖ X ‖ right_encode(L).
//!
//! SHA-3 based, so a quantum adversary's Grover search leaves a 256-bit key
//! 128 bits of security, as it leaves the format's ML-KEM-1024 and AES-256.

use cshake::CShake256;
use cshake::digest::{ExtendableOutput, Update, XofReader};
use zeroize::Zeroize;

/// cSHAKE256's rate in bytes: the block bytepad() pads the key to.
const RATE: usize = 136;

/// KMAC256(`key`, the concatenation of `data`, 8 × `out.len()` bits,
/// `customization`) into `out`. The padded key is wiped once absorbed.
pub(crate) fn kmac256(key: &[u8], data: &[&[u8]], out: &mut [u8], customization: &[u8]) {
    let mut xof = CShake256::new_with_function_name(b"KMAC", customization);
    let mut prefix = left_encode(RATE as u64);
    prefix.extend_from_slice(&left_encode(key.len() as u64 * 8));
    prefix.extend_from_slice(key);
    prefix.resize(prefix.len().div_ceil(RATE) * RATE, 0);
    xof.update(&prefix);
    prefix.zeroize();
    for part in data {
        xof.update(part);
    }
    xof.update(&right_encode(out.len() as u64 * 8));
    xof.finalize_xof().read(out);
}

/// left_encode (SP 800-185 §2.3.1): the byte count n, then x in n bytes.
fn left_encode(x: u64) -> Vec<u8> {
    let bytes = x.to_be_bytes();
    let skip = bytes.iter().take_while(|&&b| b == 0).count().min(7);
    let mut out = Vec::with_capacity(9);
    out.push(byte_count(skip));
    out.extend_from_slice(&bytes[skip..]);
    out
}

/// right_encode (SP 800-185 §2.3.1): x in n bytes, then the byte count n.
fn right_encode(x: u64) -> Vec<u8> {
    let bytes = x.to_be_bytes();
    let skip = bytes.iter().take_while(|&&b| b == 0).count().min(7);
    let mut out = bytes[skip..].to_vec();
    out.push(byte_count(skip));
    out
}

/// The count n of an encoding that leaves out `skip` (at most 7) of a u64's
/// eight leading bytes.
fn byte_count(skip: usize) -> u8 {
    u8::try_from(8 - skip).expect("at most 7 bytes are skipped")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// NIST's KMAC samples 4 to 6 (KMAC256, L = 512): key 0x40..0x5F, the
    /// short and the long input, with and without a customization string
    #[test]
    fn kmac256_matches_the_nist_samples() {
        let key: Vec<u8> = (0x40..=0x5F).collect();
        let long: Vec<u8> = (0x00..=0xC7).collect();
        for (data, custom, expected) in [
            (
                &[0u8, 1, 2, 3][..],
                &b"My Tagged Application"[..],
                "20c570c31346f703c9ac36c61c03cb64c3970d0cfc787e9b79599d273a68d2f7f69d4cc3de9d104a351689f27cf6f5951f0103f33f4f24871024d9c27773a8dd",
            ),
            (
                &long[..],
                &b""[..],
                "75358cf39e41494e949707927cee0af20a3ff553904c86b08f21cc414bcfd691589d27cf5e15369cbbff8b9a4c2eb17800855d0235ff635da82533ec6b759b69",
            ),
            (
                &long[..],
                &b"My Tagged Application"[..],
                "b58618f71f92e1d56c1b8c55ddd7cd188b97b4ca4d99831eb2699a837da2e4d970fbacfde50033aea585f1a2708510c32d07880801bd182898fe476876fc8965",
            ),
        ] {
            let mut tag = [0u8; 64];
            kmac256(&key, &[data], &mut tag, custom);
            assert_eq!(tag.to_vec(), unhex(expected));
            // The input split in two gives the same tag
            let (a, b) = data.split_at(data.len() / 2);
            let mut split = [0u8; 64];
            kmac256(&key, &[a, b], &mut split, custom);
            assert_eq!(split, tag);
        }
    }

    #[test]
    fn encodings_follow_sp_800_185() {
        assert_eq!(left_encode(0), vec![1, 0]);
        assert_eq!(left_encode(136), vec![1, 136]);
        assert_eq!(left_encode(256), vec![2, 1, 0]);
        assert_eq!(right_encode(0), vec![0, 1]);
        assert_eq!(right_encode(512), vec![2, 0, 2]);
    }
}
