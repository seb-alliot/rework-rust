//! `PUT /api/shop-admin/{guild_id}/settings`: whether the shop is open,
//! where its orders go, and the look of its page on the web.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use crate::{
    common::{
        db::now,
        format::iso_date,
        request::JsonBody,
        response::Failure,
        sent_values::{cut, number},
    },
    entities::shop_settings::{self as settings, ActiveModel, Entity},
    guild::access::Own,
};

/// The days an unpaid subscription keeps its role at most.
const MOST_GRACE_DAYS: f64 = 14.0;
const LONGEST_TITLE: usize = 100;
const LONGEST_DESCRIPTION: usize = 400;
const LONGEST_BANNER_URL: usize = 300;
const LONGEST_CSS: usize = 4000;

/// A text sent, trimmed and cut; `None` when empty or not a text.
fn written(sent: &Value, longest: usize) -> Option<String> {
    let text = cut(sent.as_str()?.trim(), longest);
    (!text.is_empty()).then(|| text.to_string())
}

/// A Discord identifier: 17 to 20 digits.
fn is_snowflake(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn is_hex_colour(colour: &str) -> bool {
    colour
        .strip_prefix('#')
        .is_some_and(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_web_address(address: &str) -> bool {
    let lowered = address.to_ascii_lowercase();
    lowered.starts_with("http://") || lowered.starts_with("https://")
}

pub async fn write(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let mut changes = ActiveModel {
        guild_id: Set(data_id.clone()),
        ..Default::default()
    };

    if let Some(enabled) = body.get("enabled").and_then(Value::as_bool) {
        changes.enabled = Set(enabled);
    }
    // A channel that isn't an identifier changes nothing; none clears it.
    let channel = |name: &str| match body.get(name)? {
        Value::Null => Some(None),
        Value::String(id) if id.is_empty() => Some(None),
        Value::String(id) if is_snowflake(id) => Some(Some(id.clone())),
        _ => None,
    };
    if let Some(channel) = channel("approvalChannelId") {
        changes.approval_channel_id = Set(channel);
    }
    if let Some(channel) = channel("logChannelId") {
        changes.log_channel_id = Set(channel);
    }
    if let Some(days) = number(body.get("graceDays")) {
        changes.grace_days = Set(days.floor().clamp(0.0, MOST_GRACE_DAYS) as i32);
    }
    if let Some(enabled) = body.get("webShopEnabled").and_then(Value::as_bool) {
        changes.web_shop_enabled = Set(enabled);
    }
    if let Some(sent) = body.get("webShopTitle") {
        changes.web_shop_title = Set(written(sent, LONGEST_TITLE));
    }
    if let Some(sent) = body.get("webShopDescription") {
        changes.web_shop_description = Set(written(sent, LONGEST_DESCRIPTION));
    }
    if let Some(sent) = body.get("webShopAccentColor") {
        let colour = sent
            .as_str()
            .map(str::trim)
            .filter(|colour| is_hex_colour(colour));
        changes.web_shop_accent_color = Set(colour.map(String::from));
    }
    if let Some(sent) = body.get("webShopBannerUrl") {
        let address = sent
            .as_str()
            .map(|address| cut(address.trim(), LONGEST_BANNER_URL))
            .filter(|address| is_web_address(address));
        changes.web_shop_banner_url = Set(address.map(String::from));
    }
    if let Some(sent) = body.get("webShopCustomCss") {
        // Kept as written: spaces matter in a style sheet.
        let css = sent
            .as_str()
            .map(|css| cut(css, LONGEST_CSS))
            .filter(|css| !css.is_empty());
        changes.web_shop_custom_css = Set(css.map(String::from));
    }

    // The line is written the first time the settings are saved. Two requests
    // may write it at once: the second one changes nothing.
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    let saved = changes.update(db).await?;
    Ok(Json(json!({ "settings": shown(&saved) })).into_response())
}

pub(super) fn shown(settings: &settings::Model) -> Value {
    json!({
        "guildId": settings.guild_id,
        "enabled": settings.enabled,
        "approvalChannelId": settings.approval_channel_id,
        "logChannelId": settings.log_channel_id,
        "graceDays": settings.grace_days,
        "webShopEnabled": settings.web_shop_enabled,
        "webShopTitle": settings.web_shop_title,
        "webShopDescription": settings.web_shop_description,
        "webShopAccentColor": settings.web_shop_accent_color,
        "webShopBannerUrl": settings.web_shop_banner_url,
        "webShopCustomCss": settings.web_shop_custom_css,
        "createdAt": iso_date(&settings.created_at),
        "updatedAt": iso_date(&settings.updated_at),
    })
}
