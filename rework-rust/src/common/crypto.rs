//! Random values and digests.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{prelude::Sha256, sha2::Digest};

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

pub fn sha256_hex(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
