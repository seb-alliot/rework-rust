//! `GET /raid-protection/spam/samples`: the messages the anti-spam weighed,
//! the latest first, for the staff to say which were spam.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Doing, MOST_LISTED, enter};
use crate::{
    common::{format::iso_date, request::non_empty, response::Failure},
    entities::spam_detection_sample::{Column, Entity, Model},
    guild::{access::Own, network::data_server},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    /// `1` for those the staff hasn't decided yet.
    #[serde(default, deserialize_with = "non_empty")]
    pending: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    min_score: Option<String>,
}

impl Asked {
    /// The lowest score asked for, when it is above 0. Scores are whole: one
    /// reaches 2.5 from 3.
    fn lowest_score(&self) -> Option<i32> {
        let score: f64 = self.min_score.as_deref()?.trim().parse().ok()?;
        (score.is_finite() && score > 0.0).then(|| score.ceil().min(f64::from(i32::MAX)) as i32)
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

    let mut samples = Entity::find().filter(Column::GuildId.eq(data_id));
    if asked.pending.as_deref() == Some("1") {
        samples = samples.filter(Column::Label.is_null());
    }
    if let Some(score) = asked.lowest_score() {
        samples = samples.filter(Column::Score.gte(score));
    }
    let samples = samples
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_LISTED)
        .all(db)
        .await?;

    let samples: Vec<Value> = samples.iter().map(shown).collect();
    Ok(Json(json!({ "samples": samples })).into_response())
}

fn shown(sample: &Model) -> Value {
    json!({
        "id": sample.id,
        "guildId": sample.guild_id,
        "userId": sample.user_id,
        "channelId": sample.channel_id,
        "messageId": sample.message_id,
        "score": sample.score,
        "action": sample.action,
        "shadow": sample.shadow,
        "features": sample.features,
        "contentPreview": sample.content_preview,
        "label": sample.label,
        "decidedByUserId": sample.decided_by_user_id,
        "decidedAt": sample.decided_at.as_ref().map(iso_date),
        "createdAt": iso_date(&sample.created_at),
    })
}
