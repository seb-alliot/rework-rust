//! The tab « Configuration »: who moderates, where the alerts go, what a
//! sanction asks of its author, and the progressive scales, as the settings
//! part of `Sanctions.svelte`. The scales are drawn and edited by the page's
//! script, from the list the bot keeps.
use runique::prelude::serde_json::{self, Map, Value};
use runique::prelude::*;

use crate::saved::Saved;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_moderation::ban_appeals;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, with_missing_ids},
    writing::translated_texts::text,
};

/// `/appeals/config`: whether a ban sends the way to contest it, a setting of
/// the appeals the page shows too.
#[derive(Deserialize)]
struct Appeals {
    config: Option<AppealsConfig>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppealsConfig {
    #[serde(default)]
    notify_on_ban_dm: bool,
}

#[derive(Serialize)]
pub struct Settings {
    roles: Vec<Choice>,
    channels: Vec<Choice>,
    moderator_role: String,
    alert_channel: String,
    propagates: bool,
    reports: bool,
    skips_bots: bool,
    /// `None` while the appeals don't answer.
    dm_on_ban: Option<bool>,
    /// The scales, as the bot keeps them.
    tables: String,
    /// The texts the script writes with.
    words: String,
}

/// The texts of the scales' editor, read by its script.
const WORDS: [&str; 46] = [
    "sc_my_scales",
    "sc_add",
    "sc_ok",
    "common_cancel",
    "sc_scale_name_ph",
    "sc_tier_count",
    "sc_no_scales",
    "sc_add_scale_hint",
    "sc_table_name",
    "sc_click_rename",
    "sc_export_scale",
    "sc_export_image_title",
    "sc_export_xlsx_title",
    "sc_export_csv_title",
    "sc_export_json_title",
    "sc_col_tier",
    "sc_col_action",
    "sc_col_duration_weight",
    "sc_col_custom_reason",
    "sc_tier_repeat_hint",
    "sc_tier_repeat",
    "sc_action_warn",
    "sc_action_timeout",
    "sc_action_kick",
    "sc_action_temp_ban",
    "sc_action_ban",
    "sc_action_softban",
    "sc_unit_minutes",
    "sc_unit_hours",
    "sc_unit_days",
    "sc_tier_weight",
    "sc_not_applicable",
    "sc_reason_ph",
    "sc_delete_tier",
    "sc_insert_tier",
    "sc_summary_title",
    "sc_summary_range",
    "sc_summary_single",
    "sc_summary_after",
    "sc_scale_exists",
    "sc_delete_table_q",
    "sc_delete_table_warn",
    "sc_auto_warn_reason",
    "sc_repeat_reason",
    "sc_canvas_title",
    "sc_canvas_footer",
];

/// More texts, of the labels the editor shows.
const MORE_WORDS: [&str; 13] = [
    "sc_default_reason",
    "sc_xlsx_table",
    "sc_xlsx_tier",
    "sc_xlsx_action",
    "sc_xlsx_duration",
    "sc_xlsx_custom_reason",
    "fmt_type_reminder",
    "fmt_type_warn",
    "da_automod_warn_weight_0",
    "aegis_weight_1",
    "aegis_weight_2",
    "aegis_weight_3",
    "home_short_days",
];

impl Settings {
    pub async fn ask(visit: &Visit, saved: &Saved) -> Self {
        let (roles, channels, appeals) = tokio::join!(
            server_choices::roles(visit),
            server_choices::writable_channels(visit),
            read_answer::<Appeals>(ban_appeals::read_settings(
                visit.engine(),
                visit.member.clone()
            )),
        );
        let role = Some(saved.moderator_role_id.as_str()).filter(|id| !id.is_empty());
        let channel = Some(saved.sanction_alert_channel_id.as_str()).filter(|id| !id.is_empty());
        let words: Map<String, Value> = WORDS
            .iter()
            .chain(MORE_WORDS.iter())
            .map(|key| (String::from(*key), Value::String(text(key))))
            .collect();
        Self {
            roles: with_missing_ids(roles.unwrap_or_default(), role.into_iter(), "@"),
            channels: with_missing_ids(channels.unwrap_or_default(), channel.into_iter(), "#"),
            moderator_role: saved.moderator_role_id.clone(),
            alert_channel: saved.sanction_alert_channel_id.clone(),
            propagates: saved.propagate_sanctions,
            reports: saved.sanction_report_enabled.unwrap_or(true),
            skips_bots: saved.sanction_report_skip_bots,
            dm_on_ban: appeals
                .map(|appeals| appeals.config.is_some_and(|config| config.notify_on_ban_dm)),
            tables: serde_json::to_string(&saved.sanction_tables)
                .unwrap_or_else(|_| "[]".to_string()),
            words: serde_json::to_string(&words).unwrap_or_default(),
        }
    }
}
