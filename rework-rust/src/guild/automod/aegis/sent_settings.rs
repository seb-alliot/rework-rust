//! `PATCH /aegis`: changes the settings sent, and leaves the others.
// Bot: aegisConfig.ts, `sanitizeAegisPatch`.
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    sea_orm::TransactionTrait,
    translation::{t, tf},
};

use super::{check_write, finish, held};
use crate::formulaires::{
    AegisSettings,
    aegis_settings::{AUTO_ACTIONS, HARASSMENT_ACTIONS, MOST_EXEMPTED, NUMBERS},
};
use base_database::{
    db::now,
    whole_row::{changed_row, whole_row},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use form_shared::camel_case;
use guild_core::{access::Own, network::data_server};

const ENABLED: &str = "enabled";
const CONSENT: &str = "trainingConsent";

/// In the order the journal names them.
const SWITCHES: [&str; 16] = [
    ENABLED,
    "notifyMember",
    "analyzeMessages",
    "analyzeThreads",
    "analyzeVoiceChats",
    "analyzeExempt",
    "analyzeEdits",
    "analyzeNicknames",
    "analyzeTickets",
    "ticketPriorityBoost",
    "analyzeToxicity",
    "analyzeEmotions",
    "analyzeTopics",
    "conflictEnabled",
    "harassmentEnabled",
    "distressEnabled",
];

/// The settings to write, by the name of their column, in the order they are read.
#[derive(Default)]
struct Changes {
    columns: Map<String, Value>,
    names: Vec<String>,
}

impl Changes {
    fn keep(&mut self, name: &str, value: Value) {
        self.names.push(name.to_string());
        self.columns.insert(name.to_string(), value);
    }

    fn number(&self, column: &str) -> Option<i32> {
        let saved = self.columns.get(&camel_case(column))?.as_i64()?;
        i32::try_from(saved).ok()
    }

    /// What the journal says of it.
    fn told(&self) -> Vec<String> {
        let switched = self.columns.get(ENABLED).and_then(Value::as_bool);
        let shared = self.columns.get(CONSENT).and_then(Value::as_bool);
        let others: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let others: Vec<&str> = others
            .into_iter()
            .filter(|name| *name != ENABLED && *name != CONSENT)
            .collect();
        let mut told = Vec::new();
        told.extend(switched.map(|is_on| {
            let state = if is_on { "activé" } else { "désactivé" };
            format!("module {state}")
        }));
        told.extend(shared.map(|is_shared| {
            let answer = if is_shared { "oui" } else { "non" };
            format!("partage pour l'entraînement : {answer}")
        }));
        if !others.is_empty() {
            told.push(format!("réglages : {}", others.join(", ")));
        }
        told
    }
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_write(db, &member).await?;
    let mut changes = checked(&sent)?;
    let data_id = data_server(db, &member.guild_id).await;

    let transaction = db.begin().await?;
    let saved = held(&transaction, data_id).await?;
    let review = changes.number(AegisSettings::REVIEW_THRESHOLD);
    let auto = changes.number(AegisSettings::AUTO_THRESHOLD);
    AegisSettings::check_thresholds(
        review.unwrap_or(saved.review_threshold),
        auto.unwrap_or(saved.auto_threshold),
    )
    .map_err(|why| Failure::wrong_saying(&why))?;

    let consent = match sent.get(CONSENT) {
        None => None,
        Some(Value::Bool(is_shared)) => Some(*is_shared),
        Some(_) => return Err(Failure::wrong("api.aegis_consent_invalid")),
    };
    if let Some(is_shared) = consent {
        changes.keep(CONSENT, is_shared.into());
    }
    // The question is asked before the module first runs.
    let is_started = changes.columns.get(ENABLED) == Some(&Value::Bool(true));
    if is_started && consent.or(saved.training_consent).is_none() {
        let why = json!({ "error": t("api.aegis_consent_missing"), "needsConsent": true });
        return Err(Failure::Refused(StatusCode::CONFLICT, why));
    }

    let written = if changes.names.is_empty() {
        saved
    } else {
        let mut row = changed_row(&saved, &changes.columns)?;
        if consent.is_some() {
            row.training_consent_by_id = Set(Some(member.session.user_id.clone()));
            row.training_consent_at = Set(Some(now()));
        }
        row.update(&transaction).await?
    };
    transaction.commit().await?;

    if !changes.names.is_empty() {
        finish(&engine, &member, &changes.told()).await;
    }
    let mut config = whole_row(&written);
    config["guildId"] = json!(member.guild_id);
    Ok(Json(json!({ "config": config, "saved": true })).into_response())
}

/// The settings of `sent`; one wrong value refuses the whole.
fn checked(sent: &Value) -> Result<Changes, Failure> {
    let wrong = |why: &str, label: &str| Failure::wrong_saying(&tf(why, &[label]));
    let mut changes = Changes::default();
    for name in SWITCHES {
        match sent.get(name) {
            None => {}
            Some(Value::Bool(is_on)) => changes.keep(name, (*is_on).into()),
            Some(_) => return Err(wrong("api.aegis_switch_invalid", name)),
        }
    }
    for (column, least, most, label) in NUMBERS {
        let name = camel_case(column);
        let Some(value) = sent.get(&name) else {
            continue;
        };
        // JSON has no whole numbers: 80.0 is one too.
        let number = value.as_f64().filter(|number| {
            number.fract() == 0.0 && (f64::from(least)..=f64::from(most)).contains(number)
        });
        let Some(number) = number else {
            let limits = [least.to_string(), most.to_string()];
            let why = [&*t(label), limits[0].as_str(), limits[1].as_str()];
            return Err(Failure::wrong_saying(&tf("api.aegis_number_invalid", &why)));
        };
        changes.keep(&name, json!(number as i32));
    }
    let choices: [(&str, &[&str], &str); 2] = [
        ("autoAction", &AUTO_ACTIONS, "api.aegis_auto_action"),
        (
            "harassmentAction",
            &HARASSMENT_ACTIONS,
            "api.aegis_harassment_action",
        ),
    ];
    for (name, allowed, label) in choices {
        let Some(value) = sent.get(name) else {
            continue;
        };
        let known = value.as_str().filter(|value| allowed.contains(value));
        let known = known.ok_or_else(|| wrong("api.aegis_choice_invalid", &t(label)))?;
        changes.keep(name, known.into());
    }
    for (name, label) in [
        ("reviewChannelId", "api.aegis_review_channel"),
        ("distressChannelId", "api.aegis_distress_channel"),
    ] {
        let channel = match sent.get(name) {
            None => continue,
            Some(Value::Null) => Value::Null,
            Some(Value::String(id)) if id.is_empty() => Value::Null,
            Some(Value::String(id)) if is_discord_id(id) => id.as_str().into(),
            Some(_) => return Err(wrong("api.aegis_channel_invalid", &t(label))),
        };
        changes.keep(name, channel);
    }
    for (name, label) in [
        ("exemptChannelIds", "api.aegis_exempt_channels"),
        ("exemptRoleIds", "api.aegis_exempt_roles"),
    ] {
        let Some(value) = sent.get(name) else {
            continue;
        };
        let ids = exempted(value).ok_or_else(|| wrong("api.aegis_list_invalid", &t(label)))?;
        changes.keep(name, json!(ids));
    }
    Ok(changes)
}

/// Discord identifiers only, once each, and not too many.
fn exempted(value: &Value) -> Option<Vec<&str>> {
    let sent = value.as_array().filter(|ids| ids.len() <= MOST_EXEMPTED)?;
    let mut ids: Vec<&str> = Vec::with_capacity(sent.len());
    for id in sent {
        let id = id.as_str().filter(|id| is_discord_id(id))?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Some(ids)
}
