//! Signed tokens (JWT, HS256), as the bot's `jsonwebtoken` writes and reads
//! them.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{
    hmac::Mac,
    prelude::{
        Deserialize, Utc,
        serde_json::{self, Value},
    },
    serde::de::DeserializeOwned,
};

use super::crypto::keyed;

/// The only way of signing written and read here.
const ALGORITHM: &str = "HS256";
const HEADER: &str = r#"{"alg":"HS256","typ":"JWT"}"#;

#[derive(Deserialize)]
struct Header {
    alg: String,
}

fn part<T: DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(text).ok()?).ok()
}

/// The token telling `claims`, signed with `secret`.
pub fn sign(secret: &str, claims: &Value) -> String {
    let header = URL_SAFE_NO_PAD.encode(HEADER);
    let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
    let signed = format!("{header}.{claims}");
    let signature = URL_SAFE_NO_PAD.encode(keyed(secret, &signed).finalize().into_bytes());
    format!("{signed}.{signature}")
}

/// What `token` tells; `None` when it wasn't signed with `secret`, has ended
/// or isn't in use yet.
pub fn read(secret: &str, token: &str) -> Option<Value> {
    let (signed, signature) = token.rsplit_once('.')?;
    let (header, claims) = signed.split_once('.')?;
    if part::<Header>(header)?.alg != ALGORITHM {
        return None;
    }
    let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
    // Compared in constant time.
    keyed(secret, signed).verify_slice(&signature).ok()?;

    let claims: Value = part(claims)?;
    let now = Utc::now().timestamp() as f64;
    let is_current = match claims.get("exp") {
        None => true,
        Some(end) => end.as_f64().is_some_and(|end| now < end),
    } && match claims.get("nbf") {
        None => true,
        Some(start) => start.as_f64().is_some_and(|start| start <= now),
    };
    is_current.then_some(claims)
}
