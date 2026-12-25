//! AES-256-GCM as the bot uses it: the key is the digest of a text.
use aes_gcm::{
    Aes256Gcm,
    aead::{Aead, KeyInit, Payload},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{
    prelude::{Deserialize, Serialize, Sha256},
    sha2::Digest,
};

use super::crypto::random_bytes;

const TAG_LENGTH: usize = 16;

/// Each part in unpadded URL-safe base64.
#[derive(Clone, Serialize, Deserialize)]
pub struct Encrypted {
    pub iv: String,
    pub tag: String,
    pub value: String,
}

fn cipher(key: &str) -> Option<Aes256Gcm> {
    Aes256Gcm::new_from_slice(&Sha256::digest(key)).ok()
}

/// `None` when the system gives no random bytes.
pub fn encrypt(key: &str, text: &str) -> Option<Encrypted> {
    encrypt_bound(key, "", text)
}

/// [`encrypt`] for a text bound to a `context`: it opens nowhere else.
pub fn encrypt_bound(key: &str, context: &str, text: &str) -> Option<Encrypted> {
    let iv = random_bytes::<12>()?;
    // The tag comes last; the bot keeps it apart.
    let text = Payload {
        msg: text.as_bytes(),
        aad: context.as_bytes(),
    };
    let sealed = cipher(key)?.encrypt(&iv.into(), text).ok()?;
    let (value, tag) = sealed.split_last_chunk::<TAG_LENGTH>()?;
    Some(Encrypted {
        iv: URL_SAFE_NO_PAD.encode(iv),
        tag: URL_SAFE_NO_PAD.encode(tag),
        value: URL_SAFE_NO_PAD.encode(value),
    })
}

/// `None` for a value altered or encrypted with another key.
pub fn decrypt(key: &str, encrypted: &Encrypted) -> Option<String> {
    decrypt_parts(key, &encrypted.iv, &encrypted.tag, &encrypted.value)
}

/// [`decrypt`] for parts read in a text, which stay in it.
pub fn decrypt_parts(key: &str, iv: &str, tag: &str, value: &str) -> Option<String> {
    decrypt_bound(key, "", iv, tag, value)
}

/// [`decrypt_parts`] for a text bound to a `context` when it was encrypted: it
/// doesn't open anywhere else.
pub fn decrypt_bound(key: &str, context: &str, iv: &str, tag: &str, value: &str) -> Option<String> {
    let iv: [u8; 12] = URL_SAFE_NO_PAD.decode(iv).ok()?.try_into().ok()?;
    let mut sealed = URL_SAFE_NO_PAD.decode(value).ok()?;
    sealed.extend(URL_SAFE_NO_PAD.decode(tag).ok()?);
    let sealed = Payload {
        msg: &sealed,
        aad: context.as_bytes(),
    };
    let text = cipher(key)?.decrypt(&iv.into(), sealed).ok()?;
    String::from_utf8(text).ok()
}
