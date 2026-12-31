//! A member who doesn't seem well: the staff is told, and nothing is done.
// Bot: aegisModules.ts, `raiseDistress`.
use runique::prelude::*;

use crate::aegis::{api::Felt, cards, found::Found};
use entities_protection::aegis_detection::ActiveModel;

pub async fn raise(found: &Found<'_>, felt: Felt, toxicity: Option<f64>) -> Result<(), DbErr> {
    let row = ActiveModel {
        kind: Set("DISTRESS".to_string()),
        toxicity: Set(toxicity),
        emotion: Set(Some(felt.label.name().to_string())),
        emotion_score: Set(Some(felt.score)),
        excerpt: Set(Some(found.job.excerpt.clone())),
        action: Set("ALERT".to_string()),
        status: Set("PENDING".to_string()),
        ..found.row()
    };
    let detection = found.write(row).await?;
    let settings = found.settings;
    let own = settings.distress_channel_id.as_deref();
    let channel = own.or(settings.review_channel_id.as_deref());
    let body = cards::distress(&detection, found.lang);
    cards::post(found.db, channel, &detection, body, false, found.lang).await;
    Ok(())
}
