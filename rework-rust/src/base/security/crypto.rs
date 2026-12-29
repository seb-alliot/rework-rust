//! Random values and digests.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{
    hmac::{Hmac, KeyInit, Mac},
    prelude::Sha256,
    sha2::Digest,
};

/// `N` random bytes; `None` when the system gives none.
pub fn random_bytes<const N: usize>() -> Option<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes)
}

/// `N` random bytes in unpadded URL-safe base64.
pub fn random_text<const N: usize>() -> Option<String> {
    random_bytes::<N>().map(|bytes| URL_SAFE_NO_PAD.encode(bytes))
}

/// The same list in a drawn order.
pub fn shuffled<T>(mut list: Vec<T>) -> Vec<T> {
    for last in (1..list.len()).rev() {
        let Some(drawn) = random_bytes::<8>() else {
            break;
        };
        let other = usize::try_from(u64::from_le_bytes(drawn) % (last as u64 + 1)).unwrap_or(0);
        list.swap(last, other);
    }
    list
}

pub fn sha256_hex(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 15)]));
    }
    text
}

/// What signs `signed` with `secret`, or checks its signature.
pub(crate) fn keyed(secret: &str, signed: &str) -> Hmac<Sha256> {
    let mut hmac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    hmac.update(signed.as_bytes());
    hmac
}
