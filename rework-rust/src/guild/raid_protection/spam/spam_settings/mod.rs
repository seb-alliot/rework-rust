//! `GET /raid-protection/spam`: the settings of the anti-spam, and what its
//! scores of the last days say about the thresholds to choose.
//!
//! The page of the filter writes them with `change`.
mod answers;

pub use answers::{ListedHistogram, ShownSpamPage, ShownSpamSettings};
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;

use crate::{Doing, enter};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::{db::now, whole_row::changed_row},
        web::response::Failure,
        writing::format::iso_date,
    },
};
use entities_protection::{
    spam_detection_config as settings, spam_detection_sample as sample,
    spam_signal_weight as signal_weight,
};
use guild_core::{
    access::{InGuild, Own},
    journal,
    network::data_server,
};

/// The days the statistics look back, when none is asked.
const USUAL_DAYS: f64 = 14.0;
const MOST_DAYS: f64 = 90.0;
/// The latest samples the statistics are made from.
const MOST_SAMPLES: u64 = 20_000;
/// The samples the staff has to judge before the weights can be tuned.
const JUDGED_SAMPLES_TO_TUNE: usize = 25;
/// A score goes from 0 to 100: ten ranges of ten points.
const SCORE_RANGES: usize = 10;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    days: String,
}

impl Asked {
    /// Between a day and three months, two weeks without a number.
    fn days(&self) -> f64 {
        let days: f64 = self.days.trim().parse().unwrap_or(0.0);
        let days = if days.is_finite() && days != 0.0 {
            days
        } else {
            USUAL_DAYS
        };
        days.clamp(1.0, MOST_DAYS)
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    // The settings are the server's own; what the anti-spam weighed is kept
    // on the server whose data it uses.
    let (settings, stats) = tokio::join!(
        settings::Entity::find_by_id(member.guild_id.as_str()).one(db),
        calibration(db, &data_id, asked.days()),
    );
    let settings = settings?;
    let stats = stats.unwrap_or_else(|error| {
        tracing::warn!(%error, "statistiques de l'anti-spam illisibles");
        Value::Null
    });
    let answer = ShownSpamPage {
        config: settings.as_ref().map(settings_as_json),
        stats,
    };
    Ok(Json(answer).into_response())
}

/// Refuses a member who may not change the settings.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// Changes the settings `sent`, by the names of the bot: only those of the page.
/// After `check_write`.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    sent: &Map<String, Value>,
) -> Result<(), Failure> {
    let row = of_server(&engine.db, &member.guild_id).await?;
    let changed = changed_row(&row, sent)?;
    // A harder sanction must not come before a softer one.
    let thresholds = [
        &changed.log_threshold,
        &changed.delete_threshold,
        &changed.timeout_threshold,
        &changed.ban_threshold,
    ];
    if !thresholds
        .map(|threshold| threshold.clone().unwrap())
        .is_sorted()
    {
        let why = t("api.spam_thresholds_out_of_order");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    changed.update(&engine.db).await?;

    forget_server_at_once(engine, &member.guild_id).await;
    let names: Vec<&str> = sent.keys().map(String::as_str).collect();
    journal::note(
        &engine.db,
        member,
        journal::Entry {
            module: "AntiSpam",
            action: "Mise à jour de la configuration anti-spam",
            details: &names.join(", "),
            kind: "Manuel",
            channel_id: None,
        },
    )
    .await;
    Ok(())
}

/// The settings of the server, the usual ones the first time they are changed.
async fn of_server(db: &ADb, guild_id: &str) -> Result<settings::Model, DbErr> {
    if let Some(saved) = settings::Entity::find_by_id(guild_id).one(db).await? {
        return Ok(saved);
    }
    let first = settings::ActiveModel {
        guild_id: Set(guild_id.to_owned()),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    settings::Entity::insert_many([first])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    settings::Entity::find_by_id(guild_id)
        .one(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("spam_detection_configs {guild_id}")))
}

/// What the scores since `days` would have done, range by range, and which
/// signals fired the most.
async fn calibration(db: &ADb, data_id: &str, days: f64) -> Result<Value, DbErr> {
    let since = now() - chrono::TimeDelta::milliseconds((days * 86_400_000.0) as i64);
    let samples: Vec<(i32, bool, Option<String>, Value)> = sample::Entity::find()
        .select_only()
        .columns([
            sample::Column::Score,
            sample::Column::Shadow,
            sample::Column::Label,
            sample::Column::Features,
        ])
        .filter(sample::Column::GuildId.eq(data_id))
        .filter(sample::Column::CreatedAt.gte(since))
        .order_by_desc(sample::Column::CreatedAt)
        .limit(MOST_SAMPLES)
        .into_tuple()
        .all(db)
        .await?;

    let mut ranges = [0_u32; SCORE_RANGES];
    let mut fired: Vec<(&str, u32)> = Vec::new();
    let (mut shadow, mut undecided, mut judged_spam, mut judged_fine) = (0, 0, 0_usize, 0_usize);
    for (score, was_shadow, label, features) in &samples {
        let range = usize::try_from(*score / 10).unwrap_or(0);
        ranges[range.min(SCORE_RANGES - 1)] += 1;
        if *was_shadow {
            shadow += 1;
        }
        match label.as_deref() {
            Some("TRUE_POSITIVE") => judged_spam += 1,
            Some("FALSE_POSITIVE") => judged_fine += 1,
            None => undecided += 1,
            Some(_) => {}
        }
        let signals = features.get("signals").and_then(Value::as_object);
        for signal in signals.into_iter().flat_map(|signals| signals.keys()) {
            match fired
                .iter_mut()
                .find(|(known, _)| *known == signal.as_str())
            {
                Some((_, count)) => *count += 1,
                None => fired.push((signal.as_str(), 1)),
            }
        }
    }
    fired.sort_by_key(|(_, count)| std::cmp::Reverse(*count));

    let weights = weights(db, data_id).await;
    let histogram: Vec<_> = ranges
        .iter()
        .enumerate()
        .map(|(range, count)| ListedHistogram {
            from: range * 10,
            to: range * 10 + 9,
            count: *count,
        })
        .collect();
    let signals: Vec<_> = fired
        .iter()
        .map(|(signal, count)| {
            let weight = weights.get(*signal).copied().unwrap_or(1.0);
            json!({ "type": signal, "count": count, "weight": weight })
        })
        .collect();
    Ok(json!({
        "total": samples.len(),
        "shadow": shadow,
        "pendingDecision": undecided,
        "labeledTrue": judged_spam,
        "labeledFalse": judged_fine,
        "histogram": histogram,
        "signals": signals,
        "labelsNeeded": JUDGED_SAMPLES_TO_TUNE.saturating_sub(judged_spam + judged_fine),
    }))
}

/// What each signal weighs: the weights of every server, then those the
/// server tuned for itself. None when they can't be read, as in the bot.
async fn weights(db: &ADb, data_id: &str) -> HashMap<String, f64> {
    let rows: Vec<(Option<String>, String, f64)> = signal_weight::Entity::find()
        .select_only()
        .columns([
            signal_weight::Column::GuildId,
            signal_weight::Column::SignalType,
            signal_weight::Column::Weight,
        ])
        .filter(
            Condition::any()
                .add(signal_weight::Column::GuildId.is_null())
                .add(signal_weight::Column::GuildId.eq(data_id)),
        )
        .into_tuple()
        .all(db)
        .await
        .unwrap_or_default();
    let mut weights = HashMap::new();
    for (_, signal, weight) in rows.iter().filter(|(owner, ..)| owner.is_none()) {
        weights.insert(signal.clone(), *weight);
    }
    for (_, signal, weight) in rows.iter().filter(|(owner, ..)| owner.is_some()) {
        weights.insert(signal.clone(), *weight);
    }
    weights
}

fn settings_as_json(settings: &settings::Model) -> ShownSpamSettings<'_> {
    ShownSpamSettings {
        guild_id: &settings.guild_id,
        enabled: settings.enabled,
        shadow_mode: settings.shadow_mode,
        log_threshold: settings.log_threshold,
        delete_threshold: settings.delete_threshold,
        timeout_threshold: settings.timeout_threshold,
        ban_threshold: settings.ban_threshold,
        timeout_minutes: settings.timeout_minutes,
        alert_channel_id: settings.alert_channel_id.as_deref(),
        bypass_role_ids: settings.bypass_role_ids.as_deref().unwrap_or_default(),
        bypass_channel_ids: settings.bypass_channel_ids.as_deref().unwrap_or_default(),
        typing_signal_enabled: settings.typing_signal_enabled,
        paste_signal_enabled: settings.paste_signal_enabled,
        cross_channel_enabled: settings.cross_channel_enabled,
        duplicate_enabled: settings.duplicate_enabled,
        cadence_enabled: settings.cadence_enabled,
        content_enabled: settings.content_enabled,
        trust_enabled: settings.trust_enabled,
        window_seconds: settings.window_seconds,
        cross_channel_threshold: settings.cross_channel_threshold,
        duplicate_similarity: settings.duplicate_similarity,
        created_at: iso_date(&settings.created_at),
        updated_at: iso_date(&settings.updated_at),
    }
}
