//! Why the bot refused a write on the site, as `siteErrors.ts`: its codes and
//! what to say for each.
use runique::prelude::serde_json::{Map, Value};

use base::bot::relay::Refusal;
use pages_core::dashboard::shared::{
    answers::refusal_texts,
    writing::translated_texts::{text, text_with},
};

const REASONS: [(&str, &str); 54] = [
    ("slug_too_short", "ste_err_slug_short"),
    ("slug_too_long", "ste_err_slug_long"),
    ("slug_invalid", "ste_err_slug_invalid"),
    ("slug_reserved", "ste_err_slug_reserved"),
    ("slug_taken", "ste_err_slug_taken"),
    ("site_exists", "ste_err_site_exists"),
    ("site_missing", "ste_err_site_missing"),
    ("site_suspended", "ste_err_site_suspended"),
    ("title_required", "ste_err_title_required"),
    ("invalid_image", "ste_err_invalid_image"),
    ("invalid_theme", "ste_err_invalid"),
    ("invalid_field", "ste_err_invalid"),
    ("invalid_navigation", "ste_err_invalid_navigation"),
    ("invalid_home", "ste_err_invalid"),
    ("invalid_parent", "ste_err_invalid_parent"),
    ("parent_cycle", "ste_err_parent_cycle"),
    ("invalid_date", "ste_err_invalid_date"),
    ("css_too_long", "ste_err_css_too_long"),
    ("too_many_pages", "ste_err_too_many_pages"),
    ("page_missing", "ste_err_page_missing"),
    ("revision_missing", "ste_err_page_missing"),
    ("too_large", "ste_err_too_large"),
    ("unsupported", "ste_err_unsupported"),
    ("unreadable", "ste_err_unreadable"),
    ("quota", "ste_err_quota"),
    ("forbidden", "ste_err_forbidden"),
    ("not_staff", "ste_err_not_staff"),
    ("agent_locked", "ste_err_agent_locked"),
    ("invalid_vote_url", "ste_err_invalid_vote_url"),
    ("vote_key_required", "ste_err_vote_key_required"),
    ("invalid_provider", "ste_err_invalid_provider"),
    ("too_many_vote_sites", "ste_err_too_many_vote_sites"),
    ("vote_site_missing", "ste_err_vote_site_missing"),
    ("offer_missing", "ste_err_offer_missing"),
    ("order_missing", "ste_err_order_decided"),
    ("order_decided", "ste_err_order_decided"),
    ("role_unmanageable", "ste_err_role_unmanageable"),
    ("item_missing", "ste_err_item_missing"),
    ("code_taken", "ste_err_code_taken"),
    ("invalid_code", "ste_err_invalid_code"),
    ("invalid_discount", "ste_err_invalid_discount"),
    ("delivery_failed", "ste_err_delivery_failed"),
    ("too_many_offers", "ste_err_too_many_offers"),
    ("too_many_codes", "ste_err_too_many_codes"),
    ("name_required", "ste_err_name_required"),
    ("invalid_price", "ste_shop_err_price"),
    ("role_required", "ste_shop_err_role"),
    ("item_required", "ste_shop_err_item"),
    ("invalid_duration", "ste_shop_err_duration"),
    ("invalid_quantity", "ste_shop_err_quantity"),
    ("category_missing", "ste_err_category_missing"),
    ("channel_invalid", "ste_err_forum_channel"),
    ("webhook_failed", "ste_err_forum_webhook"),
    ("too_many_categories", "ste_err_too_many_categories"),
];

/// The object `data-reasons` reads: a code of the bot and what to say for it.
pub fn reasons() -> String {
    let mut said: Map<String, Value> = REASONS
        .iter()
        .map(|(code, name)| ((*code).to_string(), Value::String(text(name))))
        .collect();
    // `{detail}`: the domain the bot names beside its code.
    let scam = text_with("ste_err_scam_link", &[("domain", "{detail}")]);
    said.insert("scam_link".to_string(), Value::String(scam));
    Value::Object(said).to_string()
}

/// Why the bot, or a route of the site, refused: its code, else what it said.
pub fn refusal_text(refusal: Refusal) -> String {
    let given = [refusal.code.as_deref(), refusal.message.as_deref()];
    let known = REASONS
        .iter()
        .find(|(code, _)| given.contains(&Some(*code)))
        .map(|(_, name)| text(name));
    known.unwrap_or_else(|| refusal_texts::refusal_text(refusal))
}
