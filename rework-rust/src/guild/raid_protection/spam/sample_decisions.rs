//! `POST /raid-protection/spam/samples/{sample_id}/decision`: whether a message was spam,
//! which teaches the anti-spam what each of its signals is worth on the server.
// Bot: spam/learning.ts, `recordSpamDecision`, `recalibrateSpamWeights`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use sea_query::{OnConflict, extension::postgres::PgExpr};

use super::spam_settings::{JUDGED_SAMPLES_TO_TUNE, check_write};
use base_bot::told::after_write::{SPAM_WEIGHTS, tell_bot};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_protection::{spam_detection_sample as sample, spam_signal_weight as weight};
use guild_core::{
    access::{InGuild, Own},
    journal,
    network::data_server,
};

const SPAM: &str = "TRUE_POSITIVE";
const FINE: &str = "FALSE_POSITIVE";
/// The latest messages judged the weights are made from.
const MOST_JUDGED: u64 = 2000;

#[derive(Deserialize)]
pub struct SampleInPath {
    sample_id: String,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SampleInPath { sample_id }): Path<SampleInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    check_write(&engine.db, &member).await?;
    let is_spam = sent["truePositive"].as_bool().ok_or_else(|| {
        let why = t("api.spam_verdict_missing");
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    })?;
    judge(&engine, &member, &sample_id, is_spam).await?;
    Ok(Json(json!({ "success": true })).into_response())
}

/// Says what a message was. After `check_write`.
pub async fn judge(
    engine: &AEngine,
    member: &InGuild,
    sample_id: &str,
    is_spam: bool,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let judged = sample::Entity::update_many()
        .set(sample::ActiveModel {
            label: Set(Some(if is_spam { SPAM } else { FINE }.to_string())),
            decided_by_user_id: Set(Some(member.session.user_id.clone())),
            decided_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(sample::Column::Id.eq(sample_id))
        .filter(sample::Column::GuildId.eq(data_id.as_str()))
        .exec(db)
        .await?;
    if judged.rows_affected == 0 {
        let why = t("api.spam_sample_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }

    let (db, guild_id) = (db.clone(), member.guild_id.clone());
    tokio::spawn(async move {
        match weigh_signals(&db, &data_id).await {
            Ok(true) => tell_bot(&guild_id, SPAM_WEIGHTS),
            Ok(false) => {}
            Err(error) => tracing::error!(%error, data_id, "poids de l'anti-spam non recalculés"),
        }
    });

    let said = if is_spam {
        "vrai positif"
    } else {
        "faux positif"
    };
    let action = format!("Détection anti-spam labellisée {said}");
    journal::note_by_hand(&engine.db, member, "AntiSpam", &action, sample_id).await;
    Ok(())
}

/// Weighs each signal by how much more often it fires on spam than on the rest. `false`
/// while too few messages were judged.
async fn weigh_signals(db: &ADb, data_id: &str) -> Result<bool, DbErr> {
    let judged: Vec<(Option<String>, Option<Value>)> =
        search!(sample::Entity => GuildId eq data_id, Label in ([SPAM, FINE]), desc CreatedAt)
            .into_select()
            .select_only()
            .column(sample::Column::Label)
            .expr_as(
                Expr::col(sample::Column::Features).get_json_field("signals"),
                "signals",
            )
            .limit(MOST_JUDGED)
            .into_tuple()
            .all(db)
            .await?;
    let is_spam = |label: &Option<String>| label.as_deref() == Some(SPAM);
    let spam = judged.iter().filter(|(label, _)| is_spam(label)).count();
    let fine = judged.len() - spam;
    if judged.len() < JUDGED_SAMPLES_TO_TUNE || spam == 0 || fine == 0 {
        return Ok(false);
    }

    // How often each signal fired, on spam and on the rest.
    let mut fired: HashMap<&str, (u32, u32)> = HashMap::new();
    for (label, signals) in &judged {
        let signals = signals.as_ref().and_then(Value::as_object);
        for signal in signals.into_iter().flat_map(|signals| signals.keys()) {
            let (on_spam, on_fine) = fired.entry(signal).or_default();
            *if is_spam(label) { on_spam } else { on_fine } += 1;
        }
    }
    if fired.is_empty() {
        return Ok(false);
    }
    let part = |count: u32, of: usize| f64::from(count) / of as f64;
    let weights = fired.into_iter().map(|(signal, (on_spam, on_fine))| {
        let gap = part(on_spam, spam) - part(on_fine, fine);
        weight::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(Some(data_id.to_string())),
            signal_type: Set(signal.to_string()),
            weight: Set((0.9 + gap).clamp(0.2, 2.0)),
            sample_size: Set((on_spam + on_fine).cast_signed()),
            created_at: Set(now()),
            updated_at: Set(now()),
        }
    });
    let is_known = OnConflict::columns([weight::Column::GuildId, weight::Column::SignalType])
        .update_columns([
            weight::Column::Weight,
            weight::Column::SampleSize,
            weight::Column::UpdatedAt,
        ])
        .to_owned();
    weight::Entity::insert_many(weights)
        .on_conflict(is_known)
        .exec_without_returning(db)
        .await?;
    Ok(true)
}
