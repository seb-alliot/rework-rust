//! What AegisAI found, on its way to be acted on: written as a detection, and told to the
//! automations.
// Bot: aegisEvents.ts.
use runique::{prelude::*, translation::Lang};

use super::{queue::Job, settings::Settings};
use crate::message_filters::posted;
use base_bot::told::business_events::{BusinessEvent, announce};
use entities_protection::aegis_detection::{ActiveModel, Model};

/// A message, and the settings it is judged by.
pub struct Found<'a> {
    pub db: &'a ADb,
    pub job: &'a Job,
    pub settings: &'a Settings,
    /// That of the server.
    pub lang: Lang,
}

/// From 0 to 1 to points out of a hundred.
pub fn points(score: f64) -> i64 {
    (score * 100.0).round() as i64
}

impl Found<'_> {
    /// Where and by whom, for a detection to complete.
    pub fn row(&self) -> ActiveModel {
        let job = self.job;
        ActiveModel {
            guild_id: Set(job.guild_id.clone()),
            channel_id: Set(job.channel_id.clone()),
            message_id: Set(job.message_id.clone()),
            author_id: Set(job.author_id.clone()),
            source: Set("MESSAGE".to_string()),
            ..Default::default()
        }
    }

    /// Writes the detection and announces it.
    pub async fn write(&self, row: ActiveModel) -> Result<Model, DbErr> {
        let row = ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            ..row
        };
        let written = row.insert(self.db).await?;
        let score = if written.kind == "DISTRESS" {
            written.emotion_score
        } else {
            written.toxicity
        };
        let event = BusinessEvent::AegisAlert {
            detection_id: written.id.clone(),
            user_id: written.author_id.clone(),
            channel_id: written.channel_id.clone(),
            category: written.kind.clone(),
            score: score.map(points),
            status: written.status.clone(),
        };
        announce(&written.guild_id, &event);
        Ok(written)
    }

    /// Tells the automations of AutoMod. `action` is `DELETE`, `WARN`, `TIMEOUT` or `LOG`.
    pub fn trigger(&self, author_id: &str, rule: &str, action: &'static str) {
        let place = (
            self.job.guild_id.as_str(),
            self.job.channel_id.as_str(),
            author_id,
        );
        posted::announce(place, rule, &self.job.excerpt, action);
    }
}
