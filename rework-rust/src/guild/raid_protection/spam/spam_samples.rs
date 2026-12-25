//! `GET /raid-protection/spam/samples`: the messages the anti-spam weighed,
//! the latest first, for the staff to say which were spam.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::{Doing, MOST_LISTED, enter};
use base::common::{
    web::{request::non_empty, response::Failure},
    writing::format::iso_date,
};
use entities_protection::spam_detection_sample::{Column, Entity, Model};
use guild_core::{access::Own, network::data_server};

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

#[derive(Serialize)]
pub struct SamplesAnswer<'a> {
    pub samples: Vec<ShownSample<'a>>,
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

    let samples: Vec<_> = samples.iter().map(sample_as_json).collect();
    Ok(Json(SamplesAnswer { samples }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSample<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub channel_id: &'a str,
    pub message_id: Option<&'a str>,
    pub score: i32,
    pub action: &'a str,
    pub shadow: bool,
    pub features: &'a Value,
    pub content_preview: Option<&'a str>,
    pub label: Option<&'a str>,
    pub decided_by_user_id: Option<&'a str>,
    pub decided_at: Option<String>,
    pub created_at: String,
}

fn sample_as_json(sample: &Model) -> ShownSample<'_> {
    ShownSample {
        id: &sample.id,
        guild_id: &sample.guild_id,
        user_id: &sample.user_id,
        channel_id: &sample.channel_id,
        message_id: sample.message_id.as_deref(),
        score: sample.score,
        action: &sample.action,
        shadow: sample.shadow,
        features: &sample.features,
        content_preview: sample.content_preview.as_deref(),
        label: sample.label.as_deref(),
        decided_by_user_id: sample.decided_by_user_id.as_deref(),
        decided_at: sample.decided_at.as_ref().map(iso_date),
        created_at: iso_date(&sample.created_at),
    }
}
