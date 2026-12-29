//! The codes the bot names its refusals with, and their texts: `CODE_MESSAGES` of
//! `lib/api/errors.ts` and `lotteryMessages.ts`. What a text holds comes from the
//! limits below, else from the `params` of the refusal.
use std::borrow::Cow;

use runique::prelude::serde_json::Value;

use crate::writing::translated_texts::{filled, number, text};

/// A limit a text names.
enum Limit {
    Fixed(&'static str),
    /// Written with its thousands apart.
    Number(i64),
}
use Limit::{Fixed, Number};

type Known = (&'static str, &'static str, &'static [(&'static str, Limit)]);

/// The code, its text and the limits in it. `internal_error` isn't one: its message
/// says what failed.
const KNOWN: &[Known] = &[
    (
        "tv_setting_invalid_choice",
        "api_err_tv_setting_invalid_choice",
        &[],
    ),
    (
        "tv_setting_invalid_range",
        "api_err_tv_setting_invalid_range",
        &[],
    ),
    ("tv_guild_not_found", "api_err_tv_guild_not_found", &[]),
    ("tv_feature_unknown", "api_err_tv_feature_unknown", &[]),
    ("tv_channel_not_found", "api_err_tv_channel_not_found", &[]),
    (
        "tv_channel_not_editable",
        "api_err_tv_channel_not_editable",
        &[],
    ),
    (
        "tv_channel_name_invalid",
        "api_err_tv_channel_name_invalid",
        &[],
    ),
    (
        "tv_channel_not_deletable",
        "api_err_tv_channel_not_deletable",
        &[],
    ),
    (
        "tv_sticky_channel_missing",
        "api_err_tv_sticky_channel_missing",
        &[],
    ),
    (
        "tv_sticky_channel_invalid",
        "api_err_tv_sticky_channel_invalid",
        &[],
    ),
    (
        "tv_sticky_expiry_invalid",
        "api_err_tv_sticky_expiry_invalid",
        &[],
    ),
    (
        "tv_sticky_json_invalid",
        "api_err_tv_sticky_json_invalid",
        &[],
    ),
    ("tv_sticky_empty", "api_err_tv_sticky_empty", &[]),
    (
        "tv_sticky_webhook_name",
        "api_err_tv_sticky_webhook_name",
        &[],
    ),
    (
        "tv_sticky_avatar_invalid",
        "api_err_tv_sticky_avatar_invalid",
        &[],
    ),
    ("tv_sticky_not_found", "api_err_tv_sticky_not_found", &[]),
    (
        "tv_sticky_not_found_or_off",
        "api_err_tv_sticky_not_found_or_off",
        &[],
    ),
    (
        "tv_sticky_repost_failed",
        "api_err_tv_sticky_repost_failed",
        &[],
    ),
    (
        "tv_temp_channel_unregistered",
        "api_err_tv_temp_channel_unregistered",
        &[],
    ),
    (
        "tv_discord_delete_refused",
        "api_err_tv_discord_delete_refused",
        &[],
    ),
    (
        "tv_discord_rename_refused",
        "api_err_tv_discord_rename_refused",
        &[],
    ),
    (
        "tv_reservation_role_invalid",
        "api_err_tv_reservation_role_invalid",
        &[],
    ),
    (
        "tv_reservation_category_refused",
        "api_err_tv_reservation_category_refused",
        &[],
    ),
    ("tv_payload_invalid", "api_err_tv_payload_invalid", &[]),
    (
        "tv_honeypot_sanction_invalid",
        "api_err_tv_honeypot_sanction_invalid",
        &[],
    ),
    (
        "tv_name_template_invalid",
        "api_err_tv_name_template_invalid",
        &[],
    ),
    ("tv_object_expected", "api_err_tv_object_expected", &[]),
    ("tv_snowflake_invalid", "api_err_tv_snowflake_invalid", &[]),
    ("sea_bad_name", "sea_error_name", &[("max", Fixed("80"))]),
    ("sea_bad_date", "sea_error_date", &[]),
    ("sea_end_before_start", "sea_error_end_before_start", &[]),
    ("sea_end_in_past", "sea_error_end_in_past", &[]),
    (
        "sea_bad_duration",
        "sea_error_duration",
        &[("min", Fixed("1")), ("max", Fixed("366"))],
    ),
    (
        "sea_too_many_rewards",
        "sea_error_reward_too_many",
        &[("max", Fixed("10"))],
    ),
    (
        "sea_bad_reward_rank",
        "sea_error_reward_rank",
        &[("max", Fixed("100"))],
    ),
    ("sea_bad_reward_role", "sea_error_reward_role", &[]),
    (
        "sea_bad_reward_coins",
        "sea_error_reward_coins",
        &[("max", Number(1_000_000))],
    ),
    ("sea_empty_reward", "sea_error_reward_empty", &[]),
    ("sea_duplicate_rank", "sea_error_reward_duplicate", &[]),
    (
        "sea_too_many_tiers",
        "sea_error_tier_too_many",
        &[("max", Fixed("5"))],
    ),
    (
        "sea_bad_tier_xp",
        "sea_error_tier_xp",
        &[("max", Number(10_000_000))],
    ),
    ("sea_duplicate_tier", "sea_error_tier_duplicate", &[]),
    ("sea_bad_top_role", "api_err_sea_bad_top_role", &[]),
    (
        "sea_bad_announce_channel",
        "api_err_sea_bad_announce_channel",
        &[],
    ),
    ("sea_forbidden", "api_err_forbidden", &[]),
    ("sea_not_editable", "api_err_sea_not_editable", &[]),
    ("sea_not_deletable", "api_err_sea_not_deletable", &[]),
    ("sea_another_active", "api_err_sea_another_active", &[]),
    ("sea_not_startable", "api_err_sea_not_startable", &[]),
    ("sea_end_failed", "api_err_sea_end_failed", &[]),
    (
        "sea_rewards_not_found",
        "api_err_sea_rewards_not_found",
        &[],
    ),
    ("sea_rewards_busy", "api_err_sea_rewards_busy", &[]),
    ("conf_forbidden", "api_err_forbidden", &[]),
    ("conf_admin_only", "api_err_conf_admin_only", &[]),
    ("conf_invalid", "api_err_conf_invalid", &[]),
    ("conf_guild_not_found", "api_err_bday_guild_not_found", &[]),
    ("conf_rate_limited", "api_err_bday_rate_limited", &[]),
    (
        "conf_channel_unavailable",
        "api_err_bday_channel_unavailable",
        &[],
    ),
    ("conf_log_unavailable", "api_err_conf_log_unavailable", &[]),
    ("conf_log_not_private", "api_err_conf_log_not_private", &[]),
    ("conf_log_required", "cfs_log_required", &[]),
    ("bday_forbidden", "api_err_forbidden", &[]),
    ("bday_empty", "api_err_bday_empty", &[]),
    ("bday_bad_channel", "api_err_bday_bad_channel", &[]),
    ("bday_bad_role", "api_err_bday_bad_role", &[]),
    ("bday_bad_message", "api_err_bday_bad_message", &[]),
    (
        "bday_message_too_long",
        "bdy_message_too_long",
        &[("max", Fixed("1000"))],
    ),
    (
        "bday_too_many_messages",
        "bdy_extra_full",
        &[("max", Fixed("10"))],
    ),
    ("bday_bad_hour", "api_err_bday_bad_hour", &[]),
    ("bday_bad_color", "api_err_bday_bad_color", &[]),
    ("bday_bad_image", "bdy_image_invalid", &[]),
    ("bday_bad_toggle", "api_err_bday_bad_toggle", &[]),
    (
        "bday_bad_gift",
        "api_err_bday_bad_gift",
        &[("max", Number(100_000))],
    ),
    ("bday_bad_item", "api_err_bday_bad_item", &[]),
    ("bday_role_missing", "api_err_bday_role_missing", &[]),
    ("bday_gift_role_refused", "bdy_role_unmanageable_title", &[]),
    ("bday_item_missing", "api_err_bday_item_missing", &[]),
    ("bday_channel_missing", "api_err_bday_channel_missing", &[]),
    ("bday_rate_limited", "api_err_bday_rate_limited", &[]),
    ("bday_guild_not_found", "api_err_bday_guild_not_found", &[]),
    (
        "bday_channel_required",
        "api_err_bday_channel_required",
        &[],
    ),
    (
        "bday_channel_unavailable",
        "api_err_bday_channel_unavailable",
        &[],
    ),
    ("bday_not_member", "api_err_bday_not_member", &[]),
    ("bday_role_busy", "api_err_bday_role_busy", &[]),
    ("bday_role_cooldown", "api_err_bday_role_cooldown", &[]),
    (
        "bday_bot_missing_permissions",
        "api_err_bday_bot_missing_permissions",
        &[],
    ),
    (
        "database_unavailable",
        "api_err_fail_database_unavailable",
        &[],
    ),
    ("database_timeout", "api_err_fail_database_timeout", &[]),
    ("cache_unavailable", "api_err_fail_cache_unavailable", &[]),
    (
        "upstream_unavailable",
        "api_err_fail_upstream_unavailable",
        &[],
    ),
    ("upstream_timeout", "api_err_fail_upstream_timeout", &[]),
    ("duplicate", "api_err_fail_duplicate", &[]),
    (
        "constraint_violation",
        "api_err_fail_constraint_violation",
        &[],
    ),
    ("not_found", "api_err_fail_not_found", &[]),
    (
        "missing_permissions",
        "api_err_fail_missing_permissions",
        &[],
    ),
    (
        "discord_unknown_resource",
        "api_err_fail_discord_unknown_resource",
        &[],
    ),
    (
        "discord_rate_limited",
        "api_err_fail_discord_rate_limited",
        &[],
    ),
    (
        "discord_invalid_payload",
        "api_err_fail_discord_invalid_payload",
        &[],
    ),
    ("lot_bad_title", "lot_error_title", &[("max", Fixed("80"))]),
    (
        "lot_bad_description",
        "lot_error_description",
        &[("max", Number(1_000))],
    ),
    ("lot_bad_end_date", "lot_error_end_date", &[]),
    (
        "lot_end_too_soon",
        "lot_error_end_too_soon",
        &[("min", Fixed("5"))],
    ),
    (
        "lot_end_too_far",
        "lot_error_end_too_far",
        &[("days", Fixed("90"))],
    ),
    (
        "lot_bad_max_tickets",
        "lot_error_max_tickets",
        &[("max", Number(10_000))],
    ),
    (
        "lot_bad_max_total",
        "lot_error_max_total",
        &[("max", Number(1_000_000))],
    ),
    (
        "lot_bad_required_roles",
        "lot_error_required_roles",
        &[("max", Fixed("10"))],
    ),
    ("lot_offers_not_array", "lot_error_offer_invalid", &[]),
    (
        "lot_too_many_offers",
        "lot_error_offers_too_many",
        &[("max", Fixed("5"))],
    ),
    ("lot_bad_offer_kind", "lot_error_offer_invalid", &[]),
    (
        "lot_bad_offer_tickets",
        "lot_error_offer_tickets",
        &[("max", Fixed("100"))],
    ),
    (
        "lot_bad_offer_coins",
        "lot_error_offer_coins",
        &[("max", Number(1_000_000))],
    ),
    ("lot_bad_offer_item", "lot_error_offer_item", &[]),
    (
        "lot_bad_offer_quantity",
        "lot_error_quantity",
        &[("max", Number(1_000))],
    ),
    (
        "lot_bad_offer_label",
        "lot_error_offer_label",
        &[("max", Fixed("60"))],
    ),
    (
        "lot_bad_offer_button",
        "lot_error_button",
        &[("max", Fixed("80")), ("emojiMax", Fixed("64"))],
    ),
    ("lot_duplicate_offer", "lot_error_offer_duplicate", &[]),
    ("lot_too_many_free_offers", "lot_error_offers_free", &[]),
    ("lot_prizes_not_array", "lot_error_prize_invalid", &[]),
    (
        "lot_too_many_prizes",
        "lot_error_prizes_too_many",
        &[("max", Fixed("10"))],
    ),
    ("lot_bad_prize_kind", "lot_error_prize_invalid", &[]),
    (
        "lot_bad_prize_coins",
        "lot_error_prize_coins",
        &[("max", Number(10_000_000))],
    ),
    ("lot_bad_prize_item", "lot_error_prize_item", &[]),
    (
        "lot_bad_prize_quantity",
        "lot_error_quantity",
        &[("max", Number(1_000))],
    ),
    ("lot_bad_prize_role", "lot_error_prize_role", &[]),
    (
        "lot_bad_prize_label",
        "lot_error_prize_label",
        &[("max", Fixed("100"))],
    ),
    ("lot_bad_appearance", "lot_error_appearance", &[]),
    ("lot_bad_embed_color", "lot_error_embed_color", &[]),
    ("lot_bad_image_url", "lot_error_image_url", &[]),
    (
        "lot_bad_mine_button",
        "lot_error_button",
        &[("max", Fixed("80")), ("emojiMax", Fixed("64"))],
    ),
    ("lot_no_channel", "lot_blocker_no_channel", &[]),
    ("lot_no_offer", "lot_blocker_no_offer", &[]),
    ("lot_no_prize", "lot_blocker_no_prize", &[]),
    ("lot_not_draft", "api_err_lot_not_draft", &[]),
    (
        "lot_channel_unavailable",
        "api_err_lot_channel_unavailable",
        &[],
    ),
    ("lot_forbidden", "api_err_forbidden", &[]),
    ("lot_bad_channel", "api_err_lot_bad_channel", &[]),
    ("lot_unknown_item", "api_err_lot_unknown_item", &[]),
    ("lot_bad_role", "api_err_lot_bad_role", &[]),
    ("lot_not_found", "api_err_lot_not_found", &[]),
    ("lot_not_editable", "api_err_lot_not_editable", &[]),
    ("lot_offers_locked", "api_err_lot_offers_locked", &[]),
    ("lot_not_deletable", "api_err_lot_not_deletable", &[]),
    ("lot_not_open", "api_err_lot_not_open", &[]),
    ("lot_not_custom", "api_err_lot_not_custom", &[]),
    (
        "lot_request_not_pending",
        "api_err_lot_request_not_pending",
        &[],
    ),
    ("lot_request_limit", "api_err_lot_request_limit", &[]),
    ("lot_request_sold_out", "api_err_lot_request_sold_out", &[]),
    (
        "lot_winner_not_pending",
        "api_err_lot_winner_not_pending",
        &[],
    ),
    ("lot_no_candidate", "api_err_lot_no_candidate", &[]),
    ("lot_bad_member", "api_err_lot_bad_member", &[]),
    ("arc_forbidden", "api_err_forbidden", &[]),
    ("arc_bad_member", "api_err_arc_bad_member", &[]),
    ("arc_bad_amount", "api_err_arc_bad_amount", &[]),
    ("arc_sea_ended", "api_err_arc_sea_ended", &[]),
    ("arc_bad_settings", "api_err_arc_bad_settings", &[]),
    ("arc_channel_missing", "api_err_bday_channel_missing", &[]),
    ("mar_forbidden", "api_err_forbidden", &[]),
    ("mar_bad_settings", "api_err_arc_bad_settings", &[]),
    ("mar_channel_missing", "api_err_bday_channel_missing", &[]),
    ("mar_price_range", "api_err_mar_price_range", &[]),
    ("mar_listing_closed", "api_err_mar_listing_closed", &[]),
];

/// The text of `code`; `None` for one it doesn't know.
pub fn text_of(code: &str, params: Option<&Value>) -> Option<String> {
    let (_, name, limits) = KNOWN.iter().find(|(known, ..)| *known == code)?;
    let mut said = text(name);
    for (key, limit) in *limits {
        let limit = match limit {
            Fixed(limit) => Cow::Borrowed(*limit),
            Number(limit) => Cow::Owned(number(*limit)),
        };
        said = filled(said, key, &limit);
    }
    for (key, value) in params.and_then(Value::as_object).into_iter().flatten() {
        let value = value
            .as_str()
            .map_or_else(|| Cow::Owned(value.to_string()), Cow::Borrowed);
        said = filled(said, key, &value);
    }
    Some(said)
}
