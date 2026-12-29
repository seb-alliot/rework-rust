//! Links signed for a while: the transcript of a ticket and the evidence of
//! a sanction are read through one, by whoever holds it. The signature and
//! its end date stand for signing in.
use runique::{
    axum::http::{HeaderValue, header},
    hmac::Mac,
    prelude::*,
};

use super::crypto::{hex, keyed};
use base_settings::SETTINGS;

/// Where the dashboard runs while it is being written.
const LOCAL_DASHBOARDS: &str = "http://localhost:5173 http://localhost:3000";

/// What a signed link carries in its address.
#[derive(Deserialize)]
pub struct Signed {
    #[serde(default)]
    pub sig: String,
    #[serde(default)]
    pub expires: String,
}

/// The signature of `signed` with the server's secret.
pub fn signature(secret: &str, signed: &str) -> String {
    hex(&keyed(secret, signed).finalize().into_bytes())
}

/// The end of a link that lasts `seconds` from now, and its signature of
/// `signed(end)`; `None` without a secret to sign with.
pub fn sign_for(seconds: i64, signed: impl Fn(i64) -> String) -> Option<(i64, String)> {
    let Some(secret) = SETTINGS.link_signing_secret.as_deref() else {
        tracing::warn!("lien signé impossible : ni TRANSCRIPT_SIGNING_SECRET ni JWT_SECRET");
        return None;
    };
    let end = Utc::now().timestamp() + seconds;
    Some((end, signature(secret, &signed(end))))
}

/// When a link ends, in seconds since 1970; `None` for one that has ended,
/// or whose signature isn't that of `signed(end)`.
pub fn end_of(sent_end: &str, sent_signature: &str, signed: impl Fn(i64) -> String) -> Option<i64> {
    let secret = SETTINGS.link_signing_secret.as_deref()?;
    let end = leading_whole_number(sent_end)?;
    if end < Utc::now().timestamp() {
        return None;
    }
    let expected = signature(secret, &signed(end));
    is_same(expected.as_bytes(), sent_signature.as_bytes()).then_some(end)
}

/// The whole number a text starts with, as the bot reads the end of a link.
fn leading_whole_number(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let length = text.bytes().take_while(u8::is_ascii_digit).count();
    text.get(..length)
        .filter(|digits| !digits.is_empty())?
        .parse()
        .ok()
}

/// Compares every byte, whatever the first difference: the time taken tells
/// nothing of how much of a signature is right.
pub fn is_same(expected: &[u8], sent: &[u8]) -> bool {
    expected.len() == sent.len()
        && expected
            .iter()
            .zip(sent)
            .fold(0, |differences, (one, other)| differences | (one ^ other))
            == 0
}

static FRAME_POLICY: LazyLock<Option<HeaderValue>> = LazyLock::new(|| {
    let policy = format!(
        "default-src 'none'; style-src 'unsafe-inline'; img-src https: data:; \
         media-src https:; frame-ancestors {} {LOCAL_DASHBOARDS}; base-uri 'none'; \
         form-action 'none'",
        SETTINGS.dashboard_origin
    );
    HeaderValue::from_str(&policy).ok()
});

/// `response` as the dashboard shows it in a frame: nothing loads but styles
/// written in the page and pictures, and only the dashboard may frame it.
pub fn framed_by_dashboard(mut response: Response) -> Response {
    if let Some(policy) = FRAME_POLICY.clone() {
        response
            .headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, policy);
    }
    response
}
