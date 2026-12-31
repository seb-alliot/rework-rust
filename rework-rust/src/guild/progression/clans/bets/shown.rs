//! What Discord is told of a bet once the database is. What it refuses holds nothing back:
//! a message that is gone doesn't keep a bet from being settled.
use runique::{prelude::*, translation::Lang};

use super::{card::Shown, whole_bet::WholeBet, words::Words};
use base_database::db::read_column;
use base_discord::{
    requests::messages::{self, Message},
    server_content::{
        channels::to_write_in,
        threads::{ThreadState, set_state},
    },
};
use entities_servers::guild;
use guild_core::language::spoken_on;

/// Writes the bet over its message.
pub(super) async fn refresh(db: &ADb, whole: &WholeBet) {
    let lang = spoken_on(db, &whole.guild_id).await;
    refresh_in(db, whole, lang).await;
}

async fn refresh_in(db: &ADb, whole: &WholeBet, lang: Lang) {
    let bet = &whole.bet;
    let bet_id = &bet.id;
    let Some(message_id) = &bet.message_id else {
        return;
    };
    let message = match Shown::of(db, whole, lang).await {
        Ok(shown) => shown.message(None),
        Err(error) => {
            tracing::warn!(%error, bet_id, "pari non relu pour son annonce");
            return;
        }
    };
    if let Err(error) = messages::edit(&bet.channel_id, message_id, &message).await {
        tracing::warn!(%error, bet_id, "annonce du pari non rafraîchie");
    }
}

/// Writes `verdict` in the thread of the bet, then closes it.
async fn close_thread(whole: &WholeBet, verdict: String) {
    let bet_id = &whole.bet.id;
    let Some(thread_id) = &whole.bet.thread_id else {
        return;
    };
    if let Err(error) = messages::post(thread_id, &Message::text(verdict)).await {
        tracing::warn!(%error, bet_id, "verdict non écrit dans le fil du pari");
    }
    let closed = ThreadState {
        is_locked: Some(true),
        is_archived: Some(true),
    };
    if let Err(error) = set_state(thread_id, closed, "").await {
        tracing::warn!(%error, bet_id, "fil du pari non fermé");
    }
}

/// Shows a bet called off, whose thread ends on the text `verdict`.
pub(super) async fn show_closed(db: &ADb, whole: &WholeBet, verdict: &str) {
    let lang = spoken_on(db, &whole.guild_id).await;
    refresh_in(db, whole, lang).await;
    close_thread(whole, Words(lang).say(verdict, &[])).await;
}

/// The same for one that is settled, or called off by who decides: it is announced too.
/// Without `verdict`, its thread is told who won.
pub(super) async fn show_settled(db: &ADb, whole: &WholeBet, verdict: Option<&str>) {
    let lang = spoken_on(db, &whole.guild_id).await;
    refresh_in(db, whole, lang).await;
    let bet_id = &whole.bet.id;
    let shown = match Shown::of(db, whole, lang).await {
        Ok(shown) => shown,
        Err(error) => {
            tracing::warn!(%error, bet_id, "issue du pari non relue");
            return;
        }
    };
    if let Err(error) = announce(db, whole, &shown.outcome()).await {
        tracing::warn!(%error, bet_id, "issue du pari non annoncée");
    }
    let verdict = verdict.map_or_else(|| shown.verdict(), |name| Words(lang).say(name, &[]));
    close_thread(whole, verdict).await;
}

/// Says it where the server announces its outcomes, or where the bet was open.
async fn announce(db: &ADb, whole: &WholeBet, outcome: &Message) -> Result<(), DbErr> {
    let (guild_id, bet) = (&whole.guild_id, &whole.bet);
    let owner = (guild::Column::Id, guild_id.as_str());
    let chosen: Option<Option<String>> =
        read_column::<guild::Entity, _>(db, guild::Column::BetAnnouncementChannelId, owner).await?;
    let chosen = chosen.flatten().filter(|id| !id.is_empty());
    for channel_id in chosen.iter().chain([&bet.channel_id]) {
        let there = to_write_in(guild_id, channel_id).await;
        if !matches!(there, Ok(Some(_))) {
            continue;
        }
        if let Err(error) = messages::post(channel_id, outcome).await {
            let bet_id = &bet.id;
            tracing::warn!(%error, bet_id, "issue du pari non annoncée");
        }
        break;
    }
    Ok(())
}
