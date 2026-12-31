//! A message the anti-spam weighed, kept for the staff to say whether it was spam: what
//! each signal weighs is learnt from it.
// Bot: spam/learning.ts, `logSpamSample`.
use runique::{
    aliases::ADb,
    prelude::{
        DbErr, EntityTrait, Set, Uuid,
        serde_json::{Map, Value, json},
    },
};

use super::judgement::{Action, Verdict};
use base_database::{data_server::data_server, db::now};
use base_writing::sent_values::cut_text;
use entities_protection::spam_detection_sample::{ActiveModel, Entity};

const LONGEST_PREVIEW: usize = 280;

pub struct NewSample<'a> {
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub message_id: &'a str,
    pub user_id: &'a str,
    pub content: &'a str,
    pub verdict: &'a Verdict,
    pub action: Action,
    /// Whether the server only watches: nothing was done.
    pub is_shadow: bool,
}

pub async fn keep(db: &ADb, sample: NewSample<'_>) -> Result<(), DbErr> {
    let preview = cut_text(sample.content, LONGEST_PREVIEW);
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_server(db, sample.guild_id).await),
        user_id: Set(sample.user_id.to_string()),
        channel_id: Set(sample.channel_id.to_string()),
        message_id: Set(Some(sample.message_id.to_string())),
        score: Set(sample.verdict.score),
        action: Set(sample.action.name().to_string()),
        shadow: Set(sample.is_shadow),
        features: Set(features_of(sample.verdict)),
        content_preview: Set((!preview.is_empty()).then(|| preview.to_string())),
        created_at: Set(now()),
        ..Default::default()
    };
    Entity::insert(row).exec_without_returning(db).await?;
    Ok(())
}

fn features_of(verdict: &Verdict) -> Value {
    let signals = verdict.signals.iter();
    let signals: Map<String, Value> = signals
        .map(|signal| (signal.kind.name().to_string(), signal.score.into()))
        .collect();
    let families = verdict.families.iter();
    let families: Map<String, Value> = families
        .map(|(family, score)| (family.name().to_string(), (*score).into()))
        .collect();
    json!({
        "signals": signals,
        "distinctFamilies": verdict.families.len(),
        "familyBreakdown": families,
        "corroborationMultiplier": verdict.agreement,
        "trustMultiplier": verdict.trust,
        "score": verdict.score,
    })
}
