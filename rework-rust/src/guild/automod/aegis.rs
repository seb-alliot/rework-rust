//! `PATCH /api/dashboard/guilds/{guild_id}/aegis`: the settings of AegisAI,
//! which scores how toxic a message is. Unlike most settings, a value that
//! isn't accepted refuses the whole change.
//!
//! Reading them stays with the bot, which tells with them whether AegisAI
//! answers; so do trying a sentence and deciding a detection.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{create_or_change, now},
        format::{is_discord_id, iso_date, merged},
        request::JsonBody,
        response::Failure,
    },
    entities::aegis_config::{ActiveModel, Column, Entity, Model},
    guild::{
        access::{InGuild, Own},
        features::sections::{self, Sections},
        journal,
        network::data_server,
    },
};

/// The section whose rights open the page. No module gates it.
const AUTOMOD: &str = "automod";

const AUTO_ACTIONS: [&str; 3] = ["DELETE", "DELETE_AND_WARN", "DELETE_AND_TIMEOUT"];
const HARASSMENT_ACTIONS: [&str; 2] = ["ALERT", "TIMEOUT"];
const MOST_EXEMPTED: usize = 100;

/// The thresholds of a server that never saved any.
const USUAL_REVIEW_THRESHOLD: i32 = 80;
const USUAL_AUTO_THRESHOLD: i32 = 95;

/// How a setting is read from what was sent, and where it is written. Each
/// one but a switch carries the text key of its name, for the refusal.
enum Setting {
    Switch(fn(&mut ActiveModel, bool)),
    Whole(i32, i32, &'static str, fn(&mut ActiveModel, i32)),
    OneOf(
        &'static [&'static str],
        &'static str,
        fn(&mut ActiveModel, String),
    ),
    /// `null` or an empty text for none.
    Channel(&'static str, fn(&mut ActiveModel, Option<String>)),
    DiscordIds(&'static str, fn(&mut ActiveModel, Vec<String>)),
}

/// Every setting by the name the dashboard sends, in the order the journal
/// lists them. The consent to share messages isn't one: it is read apart.
static SETTINGS: [(&str, Setting); 33] = [
    ("enabled", Setting::Switch(|row, on| row.enabled = Set(on))),
    (
        "notifyMember",
        Setting::Switch(|row, on| row.notify_member = Set(on)),
    ),
    (
        "analyzeMessages",
        Setting::Switch(|row, on| row.analyze_messages = Set(on)),
    ),
    (
        "analyzeThreads",
        Setting::Switch(|row, on| row.analyze_threads = Set(on)),
    ),
    (
        "analyzeVoiceChats",
        Setting::Switch(|row, on| row.analyze_voice_chats = Set(on)),
    ),
    (
        "analyzeExempt",
        Setting::Switch(|row, on| row.analyze_exempt = Set(on)),
    ),
    (
        "analyzeEdits",
        Setting::Switch(|row, on| row.analyze_edits = Set(on)),
    ),
    (
        "analyzeNicknames",
        Setting::Switch(|row, on| row.analyze_nicknames = Set(on)),
    ),
    (
        "analyzeTickets",
        Setting::Switch(|row, on| row.analyze_tickets = Set(on)),
    ),
    (
        "ticketPriorityBoost",
        Setting::Switch(|row, on| row.ticket_priority_boost = Set(on)),
    ),
    (
        "conflictEnabled",
        Setting::Switch(|row, on| row.conflict_enabled = Set(on)),
    ),
    (
        "harassmentEnabled",
        Setting::Switch(|row, on| row.harassment_enabled = Set(on)),
    ),
    (
        "distressEnabled",
        Setting::Switch(|row, on| row.distress_enabled = Set(on)),
    ),
    (
        "reviewThreshold",
        Setting::Whole(50, 99, "api.aegis_review_threshold", |row, points| {
            row.review_threshold = Set(points)
        }),
    ),
    (
        "autoThreshold",
        Setting::Whole(50, 100, "api.aegis_auto_threshold", |row, points| {
            row.auto_threshold = Set(points)
        }),
    ),
    (
        "warnWeight",
        Setting::Whole(0, 3, "api.aegis_warn_weight", |row, weight| {
            row.warn_weight = Set(weight)
        }),
    ),
    (
        "timeoutMinutes",
        Setting::Whole(1, 40_320, "api.aegis_timeout_minutes", |row, minutes| {
            row.timeout_minutes = Set(minutes)
        }),
    ),
    (
        "conflictWindowSec",
        Setting::Whole(30, 900, "api.aegis_conflict_window", |row, seconds| {
            row.conflict_window_sec = Set(seconds)
        }),
    ),
    (
        "conflictMessageThreshold",
        Setting::Whole(2, 30, "api.aegis_conflict_threshold", |row, messages| {
            row.conflict_message_threshold = Set(messages)
        }),
    ),
    (
        "conflictSlowmodeSec",
        Setting::Whole(1, 21_600, "api.aegis_conflict_slowmode", |row, seconds| {
            row.conflict_slowmode_sec = Set(seconds)
        }),
    ),
    (
        "conflictDurationMin",
        Setting::Whole(1, 240, "api.aegis_conflict_duration", |row, minutes| {
            row.conflict_duration_min = Set(minutes)
        }),
    ),
    (
        "harassmentWindowMin",
        Setting::Whole(5, 1440, "api.aegis_harassment_window", |row, minutes| {
            row.harassment_window_min = Set(minutes)
        }),
    ),
    (
        "harassmentThreshold",
        Setting::Whole(2, 20, "api.aegis_harassment_threshold", |row, messages| {
            row.harassment_threshold = Set(messages)
        }),
    ),
    // Detections are deleted after a year: the window stays well under it.
    (
        "harassmentLongDays",
        Setting::Whole(1, 180, "api.aegis_harassment_long_days", |row, days| {
            row.harassment_long_days = Set(days)
        }),
    ),
    (
        "harassmentLongThreshold",
        Setting::Whole(
            3,
            100,
            "api.aegis_harassment_long_threshold",
            |row, messages| row.harassment_long_threshold = Set(messages),
        ),
    ),
    (
        "distressThreshold",
        Setting::Whole(50, 100, "api.aegis_distress_threshold", |row, points| {
            row.distress_threshold = Set(points)
        }),
    ),
    (
        "distressCooldownHours",
        Setting::Whole(1, 168, "api.aegis_distress_cooldown", |row, hours| {
            row.distress_cooldown_hours = Set(hours)
        }),
    ),
    (
        "autoAction",
        Setting::OneOf(&AUTO_ACTIONS, "api.aegis_auto_action", |row, action| {
            row.auto_action = Set(action)
        }),
    ),
    (
        "harassmentAction",
        Setting::OneOf(
            &HARASSMENT_ACTIONS,
            "api.aegis_harassment_action",
            |row, action| row.harassment_action = Set(action),
        ),
    ),
    (
        "reviewChannelId",
        Setting::Channel("api.aegis_review_channel", |row, channel| {
            row.review_channel_id = Set(channel)
        }),
    ),
    (
        "distressChannelId",
        Setting::Channel("api.aegis_distress_channel", |row, channel| {
            row.distress_channel_id = Set(channel)
        }),
    ),
    (
        "exemptChannelIds",
        Setting::DiscordIds("api.aegis_exempt_channels", |row, ids| {
            row.exempt_channel_ids = Set(Some(ids))
        }),
    ),
    (
        "exemptRoleIds",
        Setting::DiscordIds("api.aegis_exempt_roles", |row, ids| {
            row.exempt_role_ids = Set(Some(ids))
        }),
    ),
];

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

impl Setting {
    /// Writes `value` in `row`, or says why the setting `name` refuses it.
    fn write(&self, name: &str, value: &Value, row: &mut ActiveModel) -> Result<(), Failure> {
        match self {
            Self::Switch(write) => {
                let Some(on) = value.as_bool() else {
                    return Err(refused(&tf("api.aegis_switch_invalid", &[name])));
                };
                write(row, on);
            }
            Self::Whole(least, most, label, write) => {
                let number = value
                    .as_f64()
                    .filter(|number| number.fract() == 0.0)
                    .filter(|number| (f64::from(*least)..=f64::from(*most)).contains(number));
                let Some(number) = number else {
                    let (label, least, most) = (t(label), least.to_string(), most.to_string());
                    let why = tf(
                        "api.aegis_number_invalid",
                        &[&*label, least.as_str(), most.as_str()],
                    );
                    return Err(refused(&why));
                };
                write(row, number as i32);
            }
            Self::OneOf(choices, label, write) => {
                let choice = value.as_str().filter(|sent| choices.contains(sent));
                let Some(choice) = choice else {
                    return Err(refused(&tf("api.aegis_choice_invalid", &[&*t(label)])));
                };
                write(row, choice.to_string());
            }
            Self::Channel(label, write) => {
                let channel = match value {
                    Value::Null => None,
                    Value::String(id) if id.is_empty() => None,
                    Value::String(id) if is_discord_id(id) => Some(id.clone()),
                    _ => return Err(refused(&tf("api.aegis_channel_invalid", &[&*t(label)]))),
                };
                write(row, channel);
            }
            Self::DiscordIds(label, write) => {
                let Some(ids) = discord_ids(value) else {
                    return Err(refused(&tf("api.aegis_list_invalid", &[&*t(label)])));
                };
                write(row, ids);
            }
        }
        Ok(())
    }
}

/// A list of Discord identifiers, each kept once; `None` when anything else is
/// in it, or when it is too long.
fn discord_ids(value: &Value) -> Option<Vec<String>> {
    let sent = value
        .as_array()
        .filter(|sent| sent.len() <= MOST_EXEMPTED)?;
    let mut ids: Vec<String> = Vec::with_capacity(sent.len());
    for id in sent {
        let id = id.as_str().filter(|id| is_discord_id(id))?;
        if !ids.iter().any(|kept| kept == id) {
            ids.push(id.to_string());
        }
    }
    Some(ids)
}

/// Refuses a member the section doesn't let configure. An administrator does
/// everything.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of_any_module(db, member).await?.rights(AUTOMOD);
    if member.access.can_manage_settings() || rights.can_configure {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// What the journal says of the settings written, by the names sent.
fn told(written: &[&str], enabled: Option<bool>, consent: Option<bool>) -> Vec<String> {
    let mut changes = Vec::new();
    if let Some(enabled) = enabled {
        let change = if enabled {
            "module activé"
        } else {
            "module désactivé"
        };
        changes.push(change.to_string());
    }
    if let Some(consent) = consent {
        let answer = if consent { "oui" } else { "non" };
        changes.push(format!("partage pour l'entraînement : {answer}"));
    }
    let others: Vec<&str> = written
        .iter()
        .copied()
        .filter(|name| *name != "enabled")
        .collect();
    if !others.is_empty() {
        changes.push(format!("réglages : {}", others.join(", ")));
    }
    changes
}

pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let nothing = Map::new();
    let sent = body.as_object().unwrap_or(&nothing);
    let data_id = data_server(db, &member.guild_id).await;
    let saved = Entity::find_by_id(data_id.as_str()).one(db).await?;

    let is_new = saved.is_none();
    let mut row: ActiveModel = match saved {
        Some(saved) => saved.into(),
        None => ActiveModel {
            guild_id: Set(data_id),
            ..Default::default()
        },
    };
    let mut written = Vec::new();
    for (name, setting) in &SETTINGS {
        if let Some(value) = sent.get(*name) {
            setting.write(name, value, &mut row)?;
            written.push(*name);
        }
    }
    let review = row.review_threshold.try_as_ref().copied();
    let auto = row.auto_threshold.try_as_ref().copied();
    if auto.unwrap_or(USUAL_AUTO_THRESHOLD) <= review.unwrap_or(USUAL_REVIEW_THRESHOLD) {
        return Err(refused(&t("api.aegis_thresholds_invalid")));
    }

    // Who answered about sharing the messages, and when, is kept with the answer.
    let consent = match sent.get("trainingConsent") {
        Some(Value::Bool(consent)) => Some(*consent),
        Some(_) => return Err(refused(&t("api.aegis_consent_invalid"))),
        None => None,
    };
    if let Some(consent) = consent {
        row.training_consent = Set(Some(consent));
        row.training_consent_by_id = Set(Some(member.session.user_id.clone()));
        row.training_consent_at = Set(Some(now()));
    }
    // The question is asked before the module first runs.
    let enabled = sent.get("enabled").and_then(Value::as_bool);
    let is_answered = row
        .training_consent
        .try_as_ref()
        .is_some_and(Option::is_some);
    if enabled == Some(true) && !is_answered {
        let why = json!({ "error": t("api.aegis_consent_missing"), "needsConsent": true });
        return Err(Failure::Refused(StatusCode::CONFLICT, why));
    }

    let config = if is_new {
        create_or_change(db, row, &[Column::GuildId]).await?
    } else {
        row.update(db).await?
    };

    // The bot reads the settings from its cache at every message.
    forget_server_at_once(&engine, &member.guild_id).await;
    let changes = told(&written, enabled, consent);
    if !changes.is_empty() {
        let entry = journal::Entry {
            module: "AutoMod",
            action: "Kotbo × AegisAI",
            details: &changes.join(" ; "),
            kind: "Settings",
            channel_id: None,
        };
        journal::note(db, &member, entry).await;
    }
    Ok(Json(json!({ "config": shown(config), "saved": true })).into_response())
}

fn shown(config: Model) -> Value {
    merged([
        json!({
            "guildId": config.guild_id,
            "enabled": config.enabled,
            "trainingConsent": config.training_consent,
            "trainingConsentById": config.training_consent_by_id,
            "trainingConsentAt": config.training_consent_at.as_ref().map(iso_date),
            "trainingSync": config.training_sync,
            "reviewThreshold": config.review_threshold,
            "autoThreshold": config.auto_threshold,
            "autoAction": config.auto_action,
            "warnWeight": config.warn_weight,
            "timeoutMinutes": config.timeout_minutes,
            "notifyMember": config.notify_member,
        }),
        json!({
            "reviewChannelId": config.review_channel_id,
            "exemptChannelIds": config.exempt_channel_ids.unwrap_or_default(),
            "exemptRoleIds": config.exempt_role_ids.unwrap_or_default(),
            "analyzeMessages": config.analyze_messages,
            "analyzeThreads": config.analyze_threads,
            "analyzeVoiceChats": config.analyze_voice_chats,
            "analyzeExempt": config.analyze_exempt,
            "analyzeEdits": config.analyze_edits,
            "analyzeNicknames": config.analyze_nicknames,
            "analyzeTickets": config.analyze_tickets,
            "ticketPriorityBoost": config.ticket_priority_boost,
        }),
        json!({
            "conflictEnabled": config.conflict_enabled,
            "conflictWindowSec": config.conflict_window_sec,
            "conflictMessageThreshold": config.conflict_message_threshold,
            "conflictSlowmodeSec": config.conflict_slowmode_sec,
            "conflictDurationMin": config.conflict_duration_min,
            "harassmentEnabled": config.harassment_enabled,
            "harassmentWindowMin": config.harassment_window_min,
            "harassmentThreshold": config.harassment_threshold,
            "harassmentAction": config.harassment_action,
            "harassmentLongDays": config.harassment_long_days,
            "harassmentLongThreshold": config.harassment_long_threshold,
        }),
        json!({
            "distressEnabled": config.distress_enabled,
            "distressThreshold": config.distress_threshold,
            "distressChannelId": config.distress_channel_id,
            "distressCooldownHours": config.distress_cooldown_hours,
            "createdAt": iso_date(&config.created_at),
            "updatedAt": iso_date(&config.updated_at),
        }),
    ])
}
