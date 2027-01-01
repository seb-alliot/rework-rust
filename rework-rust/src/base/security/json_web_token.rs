//! Signed tokens (JWT, HS256), as the bot's `jsonwebtoken` reads them.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{hmac::Mac, prelude::serde_json::Value};

use super::crypto::keyed;

const HEADER: &str = r#"{"alg":"HS256","typ":"JWT"}"#;

/// The token telling `claims`, signed with `secret`.
pub fn sign(secret: &str, claims: &Value) -> String {
    let header = URL_SAFE_NO_PAD.encode(HEADER);
    let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
    let signed = format!("{header}.{claims}");
    let signature = URL_SAFE_NO_PAD.encode(keyed(secret, &signed).finalize().into_bytes());
    format!("{signed}.{signature}")
}
