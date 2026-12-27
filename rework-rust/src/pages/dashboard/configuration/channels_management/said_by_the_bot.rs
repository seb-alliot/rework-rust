//! What the bot answers with a code when it refuses a setting of the page, or
//! saves it otherwise than asked, in the member's language.
use runique::prelude::serde_json::Value;

use base_bot::relay::Refusal;
use tools::{
    answers::refusal_texts,
    writing::translated_texts::{Texts, text, text_with},
};

const REFUSALS: &[(&str, &str)] = &[
    (
        "condition_value_required",
        "at_err_condition_value_required",
    ),
    ("conditions_too_deep", "at_err_conditions_too_deep"),
    ("conditions_too_large", "at_err_conditions_too_large"),
    ("name_required", "at_err_name_required"),
    (
        "naming_rule_value_required",
        "at_err_naming_rule_value_required",
    ),
    ("naming_rules_too_many", "at_err_naming_rules_too_many"),
    ("regex_invalid", "at_err_regex_invalid"),
    ("regex_unsafe", "at_err_regex_unsafe"),
    ("tv_channel_name_invalid", "api_err_tv_channel_name_invalid"),
    (
        "tv_channel_not_deletable",
        "api_err_tv_channel_not_deletable",
    ),
    ("tv_channel_not_editable", "api_err_tv_channel_not_editable"),
    ("tv_channel_not_found", "api_err_tv_channel_not_found"),
    (
        "tv_discord_delete_refused",
        "api_err_tv_discord_delete_refused",
    ),
    (
        "tv_discord_rename_refused",
        "api_err_tv_discord_rename_refused",
    ),
    ("tv_feature_unknown", "api_err_tv_feature_unknown"),
    ("tv_guild_not_found", "api_err_tv_guild_not_found"),
    (
        "tv_honeypot_sanction_invalid",
        "api_err_tv_honeypot_sanction_invalid",
    ),
    (
        "tv_name_template_invalid",
        "api_err_tv_name_template_invalid",
    ),
    ("tv_object_expected", "api_err_tv_object_expected"),
    ("tv_payload_invalid", "api_err_tv_payload_invalid"),
    (
        "tv_reservation_category_refused",
        "api_err_tv_reservation_category_refused",
    ),
    (
        "tv_reservation_role_invalid",
        "api_err_tv_reservation_role_invalid",
    ),
    (
        "tv_setting_invalid_choice",
        "api_err_tv_setting_invalid_choice",
    ),
    (
        "tv_setting_invalid_range",
        "api_err_tv_setting_invalid_range",
    ),
    ("tv_snowflake_invalid", "api_err_tv_snowflake_invalid"),
    (
        "tv_sticky_avatar_invalid",
        "api_err_tv_sticky_avatar_invalid",
    ),
    (
        "tv_sticky_channel_invalid",
        "api_err_tv_sticky_channel_invalid",
    ),
    (
        "tv_sticky_channel_missing",
        "api_err_tv_sticky_channel_missing",
    ),
    ("tv_sticky_empty", "api_err_tv_sticky_empty"),
    (
        "tv_sticky_expiry_invalid",
        "api_err_tv_sticky_expiry_invalid",
    ),
    ("tv_sticky_json_invalid", "api_err_tv_sticky_json_invalid"),
    ("tv_sticky_not_found", "api_err_tv_sticky_not_found"),
    (
        "tv_sticky_not_found_or_off",
        "api_err_tv_sticky_not_found_or_off",
    ),
    ("tv_sticky_repost_failed", "api_err_tv_sticky_repost_failed"),
    ("tv_sticky_webhook_name", "api_err_tv_sticky_webhook_name"),
    (
        "tv_temp_channel_unregistered",
        "api_err_tv_temp_channel_unregistered",
    ),
];

const NOTICES: &[(&str, &str)] = &[
    ("notice_tv_generator_cap", "api_notice_tv_generator_cap"),
    (
        "notice_tv_generator_duplicate",
        "api_notice_tv_generator_duplicate",
    ),
    (
        "notice_tv_generator_is_main",
        "api_notice_tv_generator_is_main",
    ),
    (
        "notice_tv_generator_no_channel",
        "api_notice_tv_generator_no_channel",
    ),
    (
        "notice_tv_generator_not_kept",
        "api_notice_tv_generator_not_kept",
    ),
    (
        "notice_tv_state_colors_inert",
        "api_notice_tv_state_colors_inert",
    ),
];

/// Those `auto_threads.js` finds by itself. Their values, as `{detail}`, stay.
pub fn refusals() -> Texts {
    REFUSALS
        .iter()
        .map(|(code, name)| (*code, text(name)))
        .collect()
}

/// Why the bot refused.
pub fn refusal_text(refusal: Refusal) -> String {
    let said = [&refusal.code, &refusal.message];
    let known = said
        .into_iter()
        .flatten()
        .find_map(|said| named(REFUSALS, said));
    match known {
        Some(name) => filled(name, refusal.params.as_ref()),
        None => refusal_texts::refusal_text(refusal),
    }
}

/// What it saved otherwise than asked, in its `answer`.
pub fn notices(answer: &Value) -> Option<String> {
    let notices = answer["notices"].as_array()?;
    let said: Vec<String> = notices
        .iter()
        .filter_map(|notice| {
            let name = named(NOTICES, notice["code"].as_str()?)?;
            Some(filled(name, notice.get("params")))
        })
        .collect();
    (!said.is_empty()).then(|| said.join(" "))
}

fn named(texts: &[(&str, &'static str)], code: &str) -> Option<&'static str> {
    let known = texts.iter().find(|(known, _)| *known == code);
    known.map(|(_, name)| *name)
}

fn filled(name: &str, values: Option<&Value>) -> String {
    let values: Vec<(&str, String)> = values
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, value)| {
            let value = match value {
                Value::String(value) => value.clone(),
                other => other.to_string(),
            };
            (name.as_str(), value)
        })
        .collect();
    let values: Vec<(&str, &str)> = values
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    text_with(name, &values)
}
