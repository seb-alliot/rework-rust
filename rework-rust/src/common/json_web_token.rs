//! Signed tokens (JWT, HS256), as the bot's `jsonwebtoken` writes and reads
//! them.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{
    hmac::{Hmac, KeyInit, Mac},
    prelude::{
        Sha256, Utc,
        serde_json::{self, Value, json},
    },
};

fn keyed(secret: &str, signed: &str) -> Hmac<Sha256> {
    let mut hmac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    hmac.update(signed.as_bytes());
    hmac
}

/// The token telling `claims`, signed with `secret`.
pub fn sign(secret: &str, claims: &Value) -> String {
    let header = json!({ "alg": "HS256", "typ": "JWT" });
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let signed = format!("{}.{}", part(&header), part(claims));
    let signature = URL_SAFE_NO_PAD.encode(keyed(secret, &signed).finalize().into_bytes());
    format!("{signed}.{signature}")
}

/// What `token` tells; `None` when it wasn't signed with `secret`, has ended
/// or isn't in use yet.
pub fn read(secret: &str, token: &str) -> Option<Value> {
    let (signed, signature) = token.rsplit_once('.')?;
    let (header, claims) = signed.split_once('.')?;
    let part = |text: &str| -> Option<Value> {
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(text).ok()?).ok()
    };
    if part(header)?.get("alg")?.as_str()? != "HS256" {
        return None;
    }
    let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
    // Compared in constant time.
    keyed(secret, signed).verify_slice(&signature).ok()?;

    let claims = part(claims)?;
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
