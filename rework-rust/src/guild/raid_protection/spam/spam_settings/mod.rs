//! `GET /raid-protection/spam`: the settings of the anti-spam, and what its
//! scores of the last days say about the thresholds to choose.
//!
//! The page of the filter writes them with `change`.
mod answers;
mod sent_settings;

use answers::settings_as_json;
pub use answers::{Calibration, FiredSignal, ListedHistogram, ShownSpamPage, ShownSpamSettings};
use runique::prelude::serde_json::{Map, Value};
use runique::sea_orm::Condition;
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_query::extension::postgres::PgExpr;
pub use sent_settings::configure;

use crate::{Doing, enter};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::{db::now, whole_row::changed_row};
use base_web::response::Failure;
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
pub(super) const JUDGED_SAMPLES_TO_TUNE: usize = 25;
const LONGEST_PUBLIC_MESSAGE: usize = 500;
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
        search!(settings::Entity => GuildId eq member.guild_id.as_str()).first(db),
        calibration(db, &data_id, asked.days()),
    );
    let settings = settings?;
    let stats = stats
        .inspect_err(|error| tracing::warn!(%error, "statistiques de l'anti-spam illisibles"))
        .ok();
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
    mut sent: Map<String, Value>,
) -> Result<settings::Model, Failure> {
    if let Some(message) = sent.get_mut("publicMessage") {
        *message = public_message(message)?;
    }
    let row = of_server(&engine.db, &member.guild_id).await?;
    let changed = changed_row(&row, &sent)?;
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
    let saved = changed.update(&engine.db).await?;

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
    Ok(saved)
}

/// The message posted when someone is punished; null for that of the bot.
fn public_message(sent: &Value) -> Result<Value, Failure> {
    let message = sent.as_str().unwrap_or_default().trim();
    if message.encode_utf16().count() > LONGEST_PUBLIC_MESSAGE {
        let why = tf(
            "api.spam_public_message_too_long",
            &[LONGEST_PUBLIC_MESSAGE],
        );
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    Ok(Some(message).filter(|message| !message.is_empty()).into())
}

/// The settings of the server, the usual ones the first time they are changed.
async fn of_server(db: &ADb, guild_id: &str) -> Result<settings::Model, DbErr> {
    if let Some(saved) = search!(settings::Entity => GuildId eq guild_id)
        .first(db)
        .await?
    {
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
    search!(settings::Entity => GuildId eq guild_id)
        .first(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("spam_detection_configs {guild_id}")))
}

/// What the scores since `days` would have done, range by range, and which
/// signals fired the most.
async fn calibration(db: &ADb, data_id: &str, days: f64) -> Result<Calibration, DbErr> {
    let since = now() - runique::chrono::TimeDelta::milliseconds((days * 86_400_000.0) as i64);
    let samples =
        search!(sample::Entity => GuildId eq data_id, CreatedAt gte since, desc CreatedAt)
            .into_select()
            .select_only()
            .columns([
                sample::Column::Score,
                sample::Column::Shadow,
                sample::Column::Label,
            ])
            .expr_as(
                Expr::col(sample::Column::Features).get_json_field("signals"),
                "signals",
            )
            .limit(MOST_SAMPLES)
            .into_tuple::<(i32, bool, Option<String>, Option<Value>)>()
            .all(db);
    let (samples, weights) = tokio::join!(samples, weights(db, data_id));
    let samples = samples?;

    let mut ranges = [0_u32; SCORE_RANGES];
    // Each signal, with its place among those met and how often it fired.
    let mut fired: HashMap<&str, (usize, u32)> = HashMap::new();
    let (mut shadow, mut undecided, mut judged_spam, mut judged_fine) = (0, 0, 0_usize, 0_usize);
    for (score, was_shadow, label, signals) in &samples {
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
        let signals = signals.as_ref().and_then(Value::as_object);
        for signal in signals.into_iter().flat_map(|signals| signals.keys()) {
            let place = fired.len();
            fired.entry(signal).or_insert((place, 0)).1 += 1;
        }
    }
    let mut fired: Vec<(&str, (usize, u32))> = fired.into_iter().collect();
    // As often as each other, the first met comes first.
    fired.sort_unstable_by_key(|(_, (place, count))| (std::cmp::Reverse(*count), *place));

    let histogram = ranges
        .iter()
        .enumerate()
        .map(|(range, count)| ListedHistogram {
            from: range * 10,
            to: range * 10 + 9,
            count: *count,
        })
        .collect();
    let signals = fired
        .into_iter()
        .map(|(signal, (_, count))| FiredSignal {
            kind: signal.to_string(),
            count,
            weight: weights.get(signal).copied().unwrap_or(1.0),
        })
        .collect();
    Ok(Calibration {
        total: samples.len(),
        shadow,
        pending_decision: undecided,
        labeled_true: judged_spam,
        labeled_false: judged_fine,
        histogram,
        signals,
        labels_needed: JUDGED_SAMPLES_TO_TUNE.saturating_sub(judged_spam + judged_fine),
    })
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
    let (own, shared): (Vec<_>, Vec<_>) = rows.into_iter().partition(|(owner, ..)| owner.is_some());
    let weights = shared.into_iter().chain(own);
    weights
        .map(|(_, signal, weight)| (signal, weight))
        .collect()
}
