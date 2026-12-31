//! What a lottery shows on Discord: its announcement, kept as the lottery is now, the
//! answers under it and its planned event.
mod cover;
mod messages_of_lottery;
pub(super) mod planned_event;
pub(super) mod results;
mod words;

use runique::{
    prelude::*,
    tokio::sync::{Mutex, MutexGuard},
};

use super::stored;
use base_discord::{
    requests::messages::{self, Message},
    server_content::{
        channels::{self, Found},
        emojis::Emojis,
    },
};
use base_scheduling::background::run_in_background;
use entities_games::{
    lottery::{Entity, Model},
    lottery_entry as entry, lottery_winner as winner,
};
use guild_core::{language, provisioning::UnderWay};

pub(super) use messages_of_lottery::offer_buttons;
pub(super) use words::{Words, say};

/// Before the announcement counts tickets just taken: those taken meanwhile are counted
/// with them, and Discord isn't asked for each.
const DELAY: Duration = Duration::from_secs(15);

/// Whose turn it is to write an announcement. One written again while its lottery is drawn
/// would otherwise get back the buttons that sell tickets.
static TURNS: [Mutex<()>; 16] = [const { Mutex::const_new(()) }; 16];

async fn turn_of(lottery_id: &str) -> MutexGuard<'static, ()> {
    let sum = lottery_id.bytes().fold(0_usize, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(usize::from(byte))
    });
    TURNS[sum % TURNS.len()].lock().await
}

/// The lottery as it is now.
pub(super) async fn read(db: &ADb, lottery_id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find_by_id(lottery_id).one(db).await
}

/// Its winners, the first prize first.
pub(super) async fn winners_of(db: &ADb, lottery_id: &str) -> Result<Vec<winner::Model>, DbErr> {
    search!(winner::Entity => LotteryId eq lottery_id, asc Rank)
        .all(db)
        .await
}

/// The channel of the announcement, when the bot can still write in it.
pub(super) async fn channel_of(lottery: &Model) -> Option<Found> {
    let channel_id = lottery.channel_id.as_deref()?;
    match channels::to_write_in(&lottery.guild_id, channel_id).await {
        Ok(channel) => channel,
        Err(error) => {
            tracing::warn!(%error, lottery = %lottery.id, "salon de la loterie illisible");
            None
        }
    }
}

/// The announcement of the lottery, by its status. A draft is written as it will be once
/// open.
pub(super) async fn message_of(db: &ADb, lottery: &Model) -> Result<Message, DbErr> {
    let lang = language::spoken_on(db, &lottery.guild_id).await;
    if lottery.status == "CANCELLED" {
        return Ok(messages_of_lottery::cancelled(lottery, lang));
    }
    // Those who hold a ticket, as at the draw.
    let participants = search!(entry::Entity => LotteryId eq lottery.id.as_str(), Tickets gt 0)
        .count(db)
        .await?;
    let participants = i64::try_from(participants).unwrap_or(i64::MAX);
    if lottery.status == "DRAWN" {
        let winners = winners_of(db, &lottery.id).await?;
        let prizes: Vec<_> = winners
            .iter()
            .filter_map(|winner| stored::prize(&winner.prize))
            .collect();
        let words = Words::read(db, &lottery.guild_id, lang, &[], &prizes).await?;
        return Ok(messages_of_lottery::drawn(
            lottery,
            &winners,
            participants,
            &words,
        ));
    }
    let offers = stored::offers(&lottery.offers);
    let prizes = stored::prizes(&lottery.prizes);
    let words = Words::read(db, &lottery.guild_id, lang, &offers, &prizes).await?;
    let emojis = Emojis::of_discord().await;
    let shown = messages_of_lottery::Sold {
        offers: &offers,
        prizes: &prizes,
        participants,
    };
    Ok(messages_of_lottery::open(lottery, &shown, &words, &emojis))
}

/// Writes the announcement again as the lottery is now. It fails for nobody: what it
/// shows is already saved.
pub(super) async fn refresh(db: &ADb, lottery_id: &str) {
    if let Err(error) = write_again(db, lottery_id).await {
        tracing::error!(%error, lottery_id, "annonce de la loterie non relue");
    }
}

async fn write_again(db: &ADb, lottery_id: &str) -> Result<(), DbErr> {
    // Read once it is its turn: the last to write shows the lottery as it is.
    let _turn = turn_of(lottery_id).await;
    let Some(lottery) = read(db, lottery_id).await? else {
        return Ok(());
    };
    let (Some(channel_id), Some(message_id)) = (&lottery.channel_id, &lottery.message_id) else {
        return Ok(());
    };
    let message = message_of(db, &lottery).await?;
    if let Err(error) = messages::edit(channel_id, message_id, &message).await {
        tracing::warn!(%error, lottery_id, "annonce de la loterie non mise à jour");
    }
    Ok(())
}

/// The announcement, then the planned event, without waiting for Discord.
pub(super) fn follow_aside(db: &ADb, lottery_id: &str) {
    let (db, lottery_id) = (db.clone(), lottery_id.to_string());
    run_in_background("annonce d'une loterie", async move {
        refresh(&db, &lottery_id).await;
        planned_event::follow(&db, &lottery_id).await
    });
}

/// [`refresh`] a little later, once for all that is taken until then.
pub(super) fn refresh_later(db: &ADb, lottery_id: &str) {
    let Some(waiting) = UnderWay::start(&format!("lottery-refresh:{lottery_id}")) else {
        return;
    };
    let (db, lottery_id) = (db.clone(), lottery_id.to_string());
    tokio::spawn(async move {
        tokio::time::sleep(DELAY).await;
        // What is taken from now on waits for the next one.
        drop(waiting);
        refresh(&db, &lottery_id).await;
    });
}
