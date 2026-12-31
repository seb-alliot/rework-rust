//! Erasing an old ticket for good, with everything written down of it.
use runique::{
    prelude::*,
    sea_orm::{Condition, DatabaseTransaction, TransactionTrait},
    translation::Lang,
};

use base_database::db::now;
use base_discord::server_content::{channel_changes, channels::Found};
use base_writing::sent_values::Filled;
use discord_shared::language::said_with;
use entities_support::{
    ticket::{self, Model},
    transcript,
};
use guild_tickets::cycle::{channel::ticket_channel, ending::transcript_writing::TICKET};

/// Erases the ticket and its transcripts; `false` when it was opened again, locked or erased
/// in the meantime, and nothing changed.
pub(super) async fn erase(db: &ADb, ticket: &Model) -> Result<bool, DbErr> {
    let transaction = db.begin().await?;
    let is_free = Condition::any()
        .add(ticket::Column::DeletionLocked.eq(false))
        .add(ticket::Column::DeletionLockedUntil.lte(now()));
    let erased = ticket::Entity::delete_many()
        .filter(ticket::Column::Id.eq(ticket.id.as_str()))
        .filter(ticket::Column::Status.eq(ticket.status.clone()))
        .filter(is_free)
        .exec(&transaction)
        .await?;
    if erased.rows_affected == 0 {
        return Ok(false);
    }
    if let Some(last) = ticket.transcript_id.as_deref() {
        let transcripts = transcripts_with(&transaction, last).await?;
        transcript::Entity::delete_many()
            .filter(transcript::Column::Id.is_in(transcripts))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(true)
}

/// The transcripts of the ticket whose `last` one this is: those of the whole ticket, not of
/// messages picked, written in the same channel, which was made for it. The last one alone
/// when another ticket has a claim on any of them.
// Bot: only the last one went, those of its earlier closings stayed readable.
async fn transcripts_with(
    transaction: &DatabaseTransaction,
    last: &str,
) -> Result<Vec<String>, DbErr> {
    use transcript::Column;

    let only_last = || Ok(vec![last.to_string()]);
    // Not the whole row: what was said is in it.
    let found: Option<(String, String, String)> = transcript::Entity::find()
        .select_only()
        .columns([Column::GuildId, Column::ChannelId, Column::Kind])
        .filter(Column::Id.eq(last))
        .into_tuple()
        .one(transaction)
        .await?;
    let Some((guild_id, channel_id, kind)) = found else {
        return Ok(Vec::new());
    };
    if kind != TICKET {
        return only_last();
    }
    let all: Vec<String> = transcript::Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::ChannelId.eq(channel_id.as_str()))
        .filter(Column::Kind.eq(TICKET))
        .into_tuple()
        .all(transaction)
        .await?;
    // This one is erased already: what is found belongs to another.
    let of_another = Condition::any()
        .add(ticket::Column::ChannelId.eq(channel_id.as_str()))
        .add(ticket::Column::ThreadId.eq(channel_id.as_str()))
        .add(ticket::Column::TranscriptId.is_in(all.iter().map(String::as_str)));
    let others = ticket::Entity::find()
        .filter(of_another)
        .count(transaction)
        .await?;
    if others > 0 {
        return only_last();
    }
    Ok(all)
}

/// Removes the channel or the thread the ticket still had.
// Bot: a thread stayed, with everything said in it.
pub(super) async fn remove_channel(ticket: &Model, lang: Lang, username: &str) {
    let Some(channel_id) = ticket.channel_id.filled() else {
        return;
    };
    let channel = ticket_channel::read(channel_id).await;
    if !channel.is_some_and(|channel| is_of_ticket(&channel)) {
        return;
    }
    let reason = [("user", username)];
    let reason = said_with(lang, "y3_ticket_delete_by_author_reason", &reason);
    if let Err(error) = channel_changes::remove(channel_id, &reason).await {
        tracing::warn!(%error, channel_id, "salon d'un ticket effacé non supprimé");
    }
}

fn is_of_ticket(channel: &Found) -> bool {
    channel.is_text() || channel.is_thread()
}
