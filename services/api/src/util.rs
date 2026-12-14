use hmac::{Hmac, Mac};
use rand::Rng;
use sha2::{Digest, Sha256};

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}
pub fn sha256_hex(s: impl AsRef<[u8]>) -> String {
    hex(&Sha256::digest(s.as_ref()))
}
pub fn hmac(key: &[u8], msg: &str) -> [u8; 32] {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    m.update(msg.as_bytes());
    m.finalize().into_bytes().into()
}
/// Opaque identifier with 128 bits of randomness.
pub fn id(prefix: &str) -> String {
    format!("{prefix}_{}", hex(&rand::rng().random::<[u8; 16]>()))
}
/// Bearer secret with 256 bits of randomness.
pub fn secret(prefix: &str) -> String {
    format!("{prefix}_{}", hex(&rand::rng().random::<[u8; 32]>()))
}

/// Bank of Mexico CLABE check digit.
pub fn valid_clabe(s: &str) -> bool {
    let d: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() != 18 || s.len() != 18 {
        return false;
    }
    let sum: u32 = d[..17].iter().zip([3, 7, 1].iter().cycle()).map(|(a, w)| a * w % 10).sum();
    (10 - sum % 10) % 10 == d[17]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clabe_check_digit() {
        assert!(valid_clabe("012180000000000002")); // Pey's published test account
        assert!(!valid_clabe("012180015826225714"));
        assert!(!valid_clabe("12180000000000002"));
    }
    #[test]
    fn hex_round_trip() {
        assert_eq!(unhex::<2>(&hex(&[0, 255])), Some([0, 255]));
        assert_eq!(unhex::<2>("zzzz"), None);
    }
}
