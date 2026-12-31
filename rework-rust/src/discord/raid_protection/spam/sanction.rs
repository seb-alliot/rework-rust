//! What a message caught costs its author. It is removed whatever the sanction.
// Bot: spam/index.ts, `applySpamAction`.
use runique::{chrono::TimeDelta, prelude::tracing};

use super::{Caught, public_message};
use base_web::response::Failure;
use guild_moderation::{
    applied_sanctions::{Deed, Order, Person, Reach, apply, by_filter::warn_weight},
    bot_texts::said,
};
use guild_raid_protection::spam::judgement::Action;

/// A sanction Discord refuses is only logged, and the channel is told nothing.
pub(super) async fn give(caught: &Caught<'_>) {
    let posted = caught.posted;
    posted.remove().await;
    let (guild_id, user_id) = (posted.guild_id, posted.author.id());
    let action = caught.action.name();
    if let Err(error) = sanction(caught).await {
        tracing::error!(
            ?error,
            guild_id,
            user_id,
            action,
            "sanction de l'anti-spam refusée"
        );
        return;
    }
    let score = caught.verdict.score;
    tracing::info!(guild_id, user_id, action, score, "anti-spam appliqué");
    public_message::post_about(caught).await;
}

async fn sanction(caught: &Caught<'_>) -> Result<(), Failure> {
    let posted = caught.posted;
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    let deed = match caught.action {
        Action::Ban => Deed::Ban {
            lasts: None,
            erased_seconds: 0,
        },
        Action::TimeOut => Deed::TimeOut {
            lasts: TimeDelta::minutes(caught.settings.timeout_minutes.into()),
        },
        Action::Log | Action::Delete => Deed::Warn {
            weight: warn_weight(db, guild_id).await?,
        },
    };
    let score = caught.verdict.score.to_string();
    let prefix = said(caught.lang, "x8_spam_reason_prefix", &[("score", &score)]);
    let order = Order {
        guild_id,
        target: &Person::from(posted.author),
        moderator: &Person::bot().await?,
        reason: &format!("{prefix} - {}", caught.main_reasons()),
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Everywhere,
    };
    apply(db, order, deed).await?;
    Ok(())
}
