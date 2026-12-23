//! `PATCH /tag-automod`: the settings of the server. Each one sent is read by
//! itself: a value it doesn't accept is left out, the others are saved.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{
    Doing, MILDEST_ACTION, SANCTION_MINUTES, action, discord_id, enter, note, one_of, tell_changed,
    whole, whole_or_none,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::create_or_change,
        format::{iso_date, merged},
        request::JsonBody,
        response::Failure,
        sent_values::{length, text},
    },
    entities::tag_automod_config::{ActiveModel, Column, Model},
    guild::access::Own,
};

/// The roles, and the members, a server can exempt.
const MOST_EXEMPTED: usize = 100;
/// The tags a server can take out of Kotbo's lists.
const MOST_EXCLUDED: usize = 100;
/// A server tag is four characters at most on Discord.
pub(super) const LONGEST_TAG: usize = 4;

/// The lists of tags Kotbo keeps, by what they stand for.
const CATEGORIES: [&str; 4] = ["HATE", "ANTISEMITISM", "EXTREMISM", "POLITICS"];
const WAVE_MODES: [&str; 2] = ["ADAPTIVE", "FIXED"];
const WAVE_PRESETS: [&str; 3] = ["SOFT", "NORMAL", "STRICT"];
const NEW_ACCOUNT_SCOPES: [&str; 2] = ["ANY", "UNKNOWN"];

/// How a setting is read from what was sent, and where it is written.
enum Setting {
    Switch(fn(&mut ActiveModel, bool)),
    Whole(RangeInclusive<i32>, fn(&mut ActiveModel, i32)),
    /// How long a sanction lasts; `null` leaves it to the bot.
    Minutes(fn(&mut ActiveModel, Option<i32>)),
    Action(fn(&mut ActiveModel, String)),
    OneOf(&'static [&'static str], fn(&mut ActiveModel, String)),
    DiscordIds(fn(&mut ActiveModel, Vec<String>)),
    AlertChannel,
    Categories,
    ExcludedTags,
}

/// Every setting by the name the dashboard sends, in the order the journal
/// lists them.
static SETTINGS: [(&str, Setting); 38] = [
    ("enabled", Setting::Switch(|row, on| row.enabled = Set(on))),
    (
        "testMode",
        Setting::Switch(|row, on| row.test_mode = Set(on)),
    ),
    ("onJoin", Setting::Switch(|row, on| row.on_join = Set(on))),
    (
        "onTagChange",
        Setting::Switch(|row, on| row.on_tag_change = Set(on)),
    ),
    (
        "exemptRoleIds",
        Setting::DiscordIds(|row, ids| row.exempt_role_ids = Set(Some(ids))),
    ),
    (
        "exemptUserIds",
        Setting::DiscordIds(|row, ids| row.exempt_user_ids = Set(Some(ids))),
    ),
    ("alertChannelId", Setting::AlertChannel),
    (
        "allowlistOnly",
        Setting::Switch(|row, on| row.allowlist_only = Set(on)),
    ),
    (
        "allowlistAction",
        Setting::Action(|row, action| row.allowlist_action = Set(action)),
    ),
    (
        "allowlistDurationMin",
        Setting::Minutes(|row, minutes| row.allowlist_duration_min = Set(minutes)),
    ),
    (
        "sharedListEnabled",
        Setting::Switch(|row, on| row.shared_list_enabled = Set(on)),
    ),
    (
        "sharedListAction",
        Setting::Action(|row, action| row.shared_list_action = Set(action)),
    ),
    (
        "sharedListDurationMin",
        Setting::Minutes(|row, minutes| row.shared_list_duration_min = Set(minutes)),
    ),
    ("presetCategories", Setting::Categories),
    (
        "presetAction",
        Setting::Action(|row, action| row.preset_action = Set(action)),
    ),
    (
        "presetDurationMin",
        Setting::Minutes(|row, minutes| row.preset_duration_min = Set(minutes)),
    ),
    ("presetExcluded", Setting::ExcludedTags),
    (
        "waveEnabled",
        Setting::Switch(|row, on| row.wave_enabled = Set(on)),
    ),
    (
        "waveMode",
        Setting::OneOf(&WAVE_MODES, |row, mode| row.wave_mode = Set(mode)),
    ),
    (
        "wavePreset",
        Setting::OneOf(&WAVE_PRESETS, |row, preset| row.wave_preset = Set(preset)),
    ),
    (
        "waveThreshold",
        Setting::Whole(2..=100, |row, members| row.wave_threshold = Set(members)),
    ),
    (
        "waveWindowSec",
        Setting::Whole(10..=3600, |row, seconds| row.wave_window_sec = Set(seconds)),
    ),
    (
        "waveAction",
        Setting::Action(|row, action| row.wave_action = Set(action)),
    ),
    (
        "waveDurationMin",
        Setting::Minutes(|row, minutes| row.wave_duration_min = Set(minutes)),
    ),
    (
        "waveBlockHours",
        Setting::Whole(0..=24 * 30, |row, hours| row.wave_block_hours = Set(hours)),
    ),
    (
        "waveReportFleet",
        Setting::Switch(|row, on| row.wave_report_fleet = Set(on)),
    ),
    (
        "newAccountEnabled",
        Setting::Switch(|row, on| row.new_account_enabled = Set(on)),
    ),
    (
        "newAccountDays",
        Setting::Whole(1..=365, |row, days| row.new_account_days = Set(days)),
    ),
    (
        "newAccountScope",
        Setting::OneOf(&NEW_ACCOUNT_SCOPES, |row, scope| {
            row.new_account_scope = Set(scope)
        }),
    ),
    (
        "newAccountAction",
        Setting::Action(|row, action| row.new_account_action = Set(action)),
    ),
    (
        "newAccountDurationMin",
        Setting::Minutes(|row, minutes| row.new_account_duration_min = Set(minutes)),
    ),
    (
        "massAdoptEnabled",
        Setting::Switch(|row, on| row.mass_adopt_enabled = Set(on)),
    ),
    (
        "massAdoptThreshold",
        Setting::Whole(2..=100, |row, members| {
            row.mass_adopt_threshold = Set(members)
        }),
    ),
    (
        "massAdoptWindowMin",
        Setting::Whole(1..=24 * 60, |row, minutes| {
            row.mass_adopt_window_min = Set(minutes)
        }),
    ),
    (
        "massAdoptAction",
        Setting::Action(|row, action| row.mass_adopt_action = Set(action)),
    ),
    (
        "impersonationEnabled",
        Setting::Switch(|row, on| row.impersonation_enabled = Set(on)),
    ),
    (
        "impersonationAction",
        Setting::Action(|row, action| row.impersonation_action = Set(action)),
    ),
    (
        "impersonationDurationMin",
        Setting::Minutes(|row, minutes| row.impersonation_duration_min = Set(minutes)),
    ),
];

impl Setting {
    /// Writes `value` in `row`; `false` when the setting doesn't accept it.
    fn write(&self, value: &Value, row: &mut ActiveModel) -> bool {
        let written = match self {
            Self::Switch(write) => value.as_bool().map(|on| write(row, on)),
            Self::Whole(limits, write) => whole(value, limits).map(|number| write(row, number)),
            Self::Minutes(write) => {
                whole_or_none(value, &SANCTION_MINUTES).map(|minutes| write(row, minutes))
            }
            Self::Action(write) => action(value).map(|action| write(row, action.to_string())),
            Self::OneOf(choices, write) => {
                one_of(value, choices).map(|choice| write(row, choice.to_string()))
            }
            Self::DiscordIds(write) => value.as_array().map(|sent| write(row, discord_ids(sent))),
            Self::AlertChannel => alert_channel(value).map(|channel| {
                row.alert_channel_id = Set(channel);
            }),
            Self::Categories => value.as_array().map(|sent| {
                row.preset_categories = Set(Some(categories(sent)));
            }),
            Self::ExcludedTags => value.as_array().map(|sent| {
                row.preset_excluded = Set(Some(tags(sent)));
            }),
        };
        written.is_some()
    }
}

/// The Discord identifiers of a list, each once.
fn discord_ids(sent: &[Value]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for id in sent.iter().filter_map(discord_id) {
        if ids.len() < MOST_EXEMPTED && !ids.iter().any(|kept| kept == id) {
            ids.push(id.to_string());
        }
    }
    ids
}

/// `null` sends the alerts back to the server's log channel.
fn alert_channel(value: &Value) -> Option<Option<String>> {
    if value.is_null() {
        Some(None)
    } else {
        discord_id(value).map(|id| Some(id.to_string()))
    }
}

fn categories(sent: &[Value]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for category in sent.iter().filter_map(|value| one_of(value, &CATEGORIES)) {
        if !kept.iter().any(|known| known == category) {
            kept.push(category.to_string());
        }
    }
    kept
}

/// The tags of a list as Discord shows them: in capitals, each once, none
/// longer than a tag can be.
fn tags(sent: &[Value]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for tag in sent.iter().filter(|value| value.is_string()) {
        let tag = text(Some(tag)).to_uppercase();
        let fits = !tag.is_empty() && length(&tag) <= LONGEST_TAG;
        if fits && !kept.contains(&tag) {
            kept.push(tag);
        }
    }
    kept.truncate(MOST_EXCLUDED);
    kept
}

pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let Some(sent) = body.as_object() else {
        let why = t("api.tag_automod_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    // The settings name channels and roles of this server: they stay its own
    // in a network.
    let guild_id = member.guild_id.as_str();
    let mut row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        ..Default::default()
    };
    let mut written = Vec::new();
    for (name, setting) in &SETTINGS {
        let is_written = sent
            .get(*name)
            .is_some_and(|value| setting.write(value, &mut row));
        if is_written {
            written.push(*name);
        }
    }

    let saved = create_or_change(db, row, &[Column::GuildId]).await?;

    let details = format!("Champs : {}", written.join(", "));
    note(db, &member, "Réglages de l'automod des tags", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_changed(guild_id);
    Ok(Json(json!({ "config": shown(saved) })).into_response())
}

/// The settings of a server that never saved any.
pub(super) fn usual() -> Value {
    merged([
        json!({
            "enabled": false,
            "testMode": false,
            "onJoin": true,
            "onTagChange": true,
            "exemptRoleIds": [],
            "exemptUserIds": [],
            "alertChannelId": null,
            "allowlistOnly": false,
            "allowlistAction": MILDEST_ACTION,
            "allowlistDurationMin": null,
            "sharedListEnabled": false,
            "sharedListAction": MILDEST_ACTION,
            "sharedListDurationMin": null,
            "presetCategories": [],
            "presetAction": MILDEST_ACTION,
            "presetDurationMin": null,
            "presetExcluded": [],
        }),
        json!({
            "waveEnabled": false,
            "waveMode": "ADAPTIVE",
            "wavePreset": "NORMAL",
            "waveThreshold": 5,
            "waveWindowSec": 120,
            "waveAction": "JAIL",
            "waveDurationMin": null,
            "waveBlockHours": 24,
            "waveReportFleet": true,
            "newAccountEnabled": false,
            "newAccountDays": 7,
            "newAccountScope": "UNKNOWN",
            "newAccountAction": MILDEST_ACTION,
            "newAccountDurationMin": null,
            "massAdoptEnabled": false,
            "massAdoptThreshold": 5,
            "massAdoptWindowMin": 60,
            "massAdoptAction": MILDEST_ACTION,
            "impersonationEnabled": false,
            "impersonationAction": MILDEST_ACTION,
            "impersonationDurationMin": null,
        }),
    ])
}

pub(super) fn shown(config: Model) -> Value {
    merged([
        json!({
            "guildId": config.guild_id,
            "enabled": config.enabled,
            "testMode": config.test_mode,
            "onJoin": config.on_join,
            "onTagChange": config.on_tag_change,
            "exemptRoleIds": config.exempt_role_ids.unwrap_or_default(),
            "exemptUserIds": config.exempt_user_ids.unwrap_or_default(),
            "alertChannelId": config.alert_channel_id,
            "updatedAt": iso_date(&config.updated_at),
        }),
        json!({
            "allowlistOnly": config.allowlist_only,
            "allowlistAction": config.allowlist_action,
            "allowlistDurationMin": config.allowlist_duration_min,
            "sharedListEnabled": config.shared_list_enabled,
            "sharedListAction": config.shared_list_action,
            "sharedListDurationMin": config.shared_list_duration_min,
            "presetCategories": config.preset_categories.unwrap_or_default(),
            "presetAction": config.preset_action,
            "presetDurationMin": config.preset_duration_min,
            "presetExcluded": config.preset_excluded.unwrap_or_default(),
        }),
        json!({
            "waveEnabled": config.wave_enabled,
            "waveMode": config.wave_mode,
            "wavePreset": config.wave_preset,
            "waveThreshold": config.wave_threshold,
            "waveWindowSec": config.wave_window_sec,
            "waveAction": config.wave_action,
            "waveDurationMin": config.wave_duration_min,
            "waveBlockHours": config.wave_block_hours,
            "waveReportFleet": config.wave_report_fleet,
        }),
        json!({
            "newAccountEnabled": config.new_account_enabled,
            "newAccountDays": config.new_account_days,
            "newAccountScope": config.new_account_scope,
            "newAccountAction": config.new_account_action,
            "newAccountDurationMin": config.new_account_duration_min,
            "massAdoptEnabled": config.mass_adopt_enabled,
            "massAdoptThreshold": config.mass_adopt_threshold,
            "massAdoptWindowMin": config.mass_adopt_window_min,
            "massAdoptAction": config.mass_adopt_action,
            "impersonationEnabled": config.impersonation_enabled,
            "impersonationAction": config.impersonation_action,
            "impersonationDurationMin": config.impersonation_duration_min,
        }),
    ])
}
