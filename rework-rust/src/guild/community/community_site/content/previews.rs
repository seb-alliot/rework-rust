//! What opens a draft to whoever has the link, for a week: what it opens, the end in base
//! 36, then a signature only Kotbo can write. Nothing is stored; the bot, which serves the
//! site, checks it (`sitePreview.ts`).
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{
    chrono::TimeDelta,
    hmac::{Hmac, KeyInit, Mac},
    prelude::*,
};

use base_settings::SETTINGS;
use base_writing::format::number_in_base_36;

const PREVIEWED_FOR: TimeDelta = TimeDelta::days(7);

pub(crate) struct Preview {
    pub token: String,
    pub ends_at: NaiveDateTime,
}

/// Opens the whole site before it is online. `None` without the secret that signs it.
pub(crate) fn of_site(site_id: &str) -> Option<Preview> {
    signed("site-preview-all", &format!("site.{site_id}"))
}

/// Opens the draft of a page.
pub(crate) fn of_page(page_id: &str) -> Option<Preview> {
    signed("site-preview", page_id)
}

fn signed(purpose: &str, opened: &str) -> Option<Preview> {
    if SETTINGS.jwt_secret.is_empty() {
        return None;
    }
    let end = Utc::now() + PREVIEWED_FOR;
    let written = number_in_base_36(end.timestamp_millis().unsigned_abs());
    let named = format!("{opened}.{written}");
    let secret = format!("{purpose}:{}", SETTINGS.jwt_secret);
    let mut signed =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    signed.update(named.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(signed.finalize().into_bytes());
    Some(Preview {
        token: format!("{named}.{signature}"),
        ends_at: end.naive_utc(),
    })
}
