//! A page as it is sent, checked.
use runique::sea_orm::SqlErr;
use runique::{
    prelude::{serde_json::Value, *},
    translation::{t, tf},
};

use super::refused;
use crate::feature_pages::text::{Content, texts};
use base_web::response::Failure;
use base_writing::sent_values;

const LONGEST_KEY: usize = 60;

const LONGEST_SLUG: usize = 80;

const MOST_MODULES: usize = 10;

const LONGEST_MODULE: usize = 60;

/// A page's key: lowercase letters, digits and `_`.
pub(super) fn key_in(body: &Value) -> Result<String, Failure> {
    let key = sent_values::text(body.get("key")).to_lowercase();
    let is_plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
    if key.is_empty() || key.len() > LONGEST_KEY || !key.bytes().all(is_plain) {
        return Err(refused(&t("api.feature_page_key_invalid")));
    }
    Ok(key)
}

/// A page's address in a language: words of letters and digits joined by `-`.
pub(super) fn slug_in(sent: Option<&Value>, why: &str) -> Result<String, Failure> {
    let slug = sent_values::text(sent).to_lowercase();
    let is_word = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    };
    if slug.len() > LONGEST_SLUG || !slug.split('-').all(is_word) {
        return Err(refused(&t(why)));
    }
    Ok(slug)
}

pub(super) fn modules_in(body: &Value) -> Vec<String> {
    let mut known = HashSet::new();
    let mut names = texts(body, "modules", MOST_MODULES, LONGEST_MODULE);
    names.retain(|name| known.insert(name.clone()));
    names
}

/// The place sent, when it is a whole number.
pub(super) fn position_in(body: &Value) -> Option<i32> {
    let position = body.get("position")?.as_f64()?;
    let limits = f64::from(i32::MIN)..=f64::from(i32::MAX);
    (position.fract() == 0.0 && limits.contains(&position)).then_some(position as i32)
}

pub(super) fn check_complete(content: &Content) -> Result<(), Failure> {
    let missing = content.missing();
    if missing.is_empty() {
        return Ok(());
    }
    let why = tf("api.feature_page_incomplete", &[&missing.join(", ")]);
    Err(refused(&why))
}

/// Two pages share neither their key nor an address.
pub(super) fn conflict(error: DbErr) -> Failure {
    let why = match error.sql_err() {
        // Every message says "duplicate key": the constraint tells which.
        Some(SqlErr::UniqueConstraintViolation(what)) if what.contains("pages_key") => {
            "api.feature_page_key_taken"
        }
        Some(SqlErr::UniqueConstraintViolation(_)) => "api.feature_page_slug_taken",
        _ => return error.into(),
    };
    Failure::refused(StatusCode::CONFLICT, &t(why))
}
