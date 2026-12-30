//! The mood of who opened a ticket: the last emotion that isn't neutral, and the worst
//! toxicity. A strong anger or a distress may put the ticket before the others.
// Bot: aegisModules.ts, `ticketOfChannel`, `updateTicketMood`.
use runique::{prelude::*, sea_orm::Condition};

use super::{
    api::{Emotion, Notes},
    queue::Job,
    settings::Settings,
};
use crate::message_filters::short_memory::ShortMemory;
use base_database::db::now;
use entities_support::ticket::{ActiveModel, Column, Entity, TicketStatus};
use guild_core::network::data_server_of;

const FRESH_FOR: Duration = Duration::from_secs(60);
const STRONG_ANGER: f64 = 0.9;

#[derive(Clone)]
struct Opened {
    id: String,
    user_id: String,
}

/// The open ticket of each channel, `None` for the others.
static KNOWN: LazyLock<ShortMemory<Option<Opened>>> = LazyLock::new(|| ShortMemory::new(FRESH_FOR));

async fn of_channel(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
) -> Result<Arc<Option<Opened>>, DbErr> {
    if let Some(known) = KNOWN.recall(channel_id) {
        return Ok(known);
    }
    let data_id = data_server_of(db, guild_id, Entity).await;
    let there = Condition::any()
        .add(Column::ChannelId.eq(channel_id))
        .add(Column::ThreadId.eq(channel_id));
    let open = vec![TicketStatus::Open, TicketStatus::Claimed];
    let ticket = search!(Entity => GuildId eq data_id, Status in (open))
        .filter(there)
        .first(db)
        .await?;
    let opened = ticket.map(|ticket| Opened {
        id: ticket.id,
        user_id: ticket.user_id,
    });
    Ok(KNOWN.keep(channel_id, opened))
}

pub async fn is_one(db: &ADb, guild_id: &str, channel_id: &str) -> Result<bool, DbErr> {
    Ok(of_channel(db, guild_id, channel_id).await?.is_some())
}

pub async fn follow_mood(
    db: &ADb,
    job: &Job,
    settings: &Settings,
    notes: Notes,
    is_in_distress: bool,
) -> Result<(), DbErr> {
    let marked = notes.emotion.filter(|felt| felt.label != Emotion::Neutral);
    if marked.is_none() && notes.toxicity.is_none() {
        return Ok(());
    }
    let opened = of_channel(db, &job.guild_id, &job.channel_id).await?;
    let Some(opened) = (*opened)
        .as_ref()
        .filter(|opened| opened.user_id == job.author_id)
    else {
        return Ok(());
    };
    let id = opened.id.as_str();
    let Some(ticket) = search!(Entity => Id eq id).first(db).await? else {
        return Ok(());
    };
    let mut changed = <ActiveModel as Default>::default();
    if let Some(felt) = marked {
        changed.mood_label = Set(Some(felt.label.name().to_string()));
        changed.mood_score = Set(Some(felt.score));
        changed.mood_updated_at = Set(Some(now()));
    }
    let worst = ticket.peak_toxicity.unwrap_or(0.0);
    if let Some(toxicity) = notes.toxicity.filter(|toxicity| *toxicity > worst) {
        changed.peak_toxicity = Set(Some(toxicity));
    }
    let is_furious =
        marked.is_some_and(|felt| felt.label == Emotion::Anger && felt.score >= STRONG_ANGER);
    if settings.ticket_priority_boost
        && (is_in_distress || is_furious)
        && matches!(ticket.priority.as_str(), "LOW" | "NORMAL")
    {
        changed.priority = Set("HIGH".to_string());
    }
    if changed.is_changed() {
        changed.id = Set(ticket.id);
        changed.updated_at = Set(now());
        changed.update(db).await?;
    }
    Ok(())
}
