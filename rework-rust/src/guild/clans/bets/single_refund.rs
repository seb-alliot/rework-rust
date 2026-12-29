//! One bet called off outside the end of a season: what it was about won't be played.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{
    refunded_message,
    refunds::{CalledOff, LOCKED, call_off, show, tell},
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::read_column;
use base_discord::{requests::messages, server_content::channels::to_write_in};
use base_scheduling::background::run_in_background;
use entities_games::clan_bet as bet;
use entities_servers::guild;
use guild_core::language::spoken_on;

/// Says it where the server announces its outcomes, or where the bet was open.
async fn announce_outcome(
    db: &ADb,
    guild_id: &str,
    called_off: &CalledOff,
    lang: &Lang,
) -> Result<(), DbErr> {
    let bet = &called_off.bet;
    let bet_id = &bet.id;
    let owner = (guild::Column::Id, guild_id);
    let chosen: Option<Option<String>> =
        read_column::<guild::Entity, _>(db, guild::Column::BetAnnouncementChannelId, owner).await?;
    let chosen = chosen.flatten().filter(|id| !id.is_empty());
    for channel_id in chosen.iter().chain([&bet.channel_id]) {
        let there = to_write_in(guild_id, channel_id).await;
        if !matches!(there, Ok(Some(_))) {
            continue;
        }
        let message = refunded_message::announcement(called_off, lang);
        if let Err(error) = messages::post(channel_id, &message).await {
            tracing::warn!(%error, bet_id, "issue du pari non annoncée");
        }
        break;
    }
    Ok(())
}

/// Calls off the bet `bet_id` alone, gives the stakes back and says it on Discord. One
/// already over stays as it is; `false` while someone else is settling it.
pub async fn refund_bet(db: &ADb, guild_id: &str, bet_id: &str) -> Result<bool, DbErr> {
    let Some((called_off, returned)) = call_off(db, bet_id).await? else {
        let status =
            read_column::<bet::Entity, String>(db, bet::Column::Status, (bet::Column::Id, bet_id));
        return Ok(status.await?.is_none_or(|status| status != LOCKED));
    };
    tell(db, guild_id, &called_off, &returned);
    tell_pages(guild_id, live_updates::CLAN_BETS);
    let (db, guild_id) = (db.clone(), guild_id.to_string());
    run_in_background("pari remboursé", async move {
        let lang = spoken_on(&db, &guild_id).await;
        show(&db, &called_off, "bot.y4_clanBet_refunded", &lang).await?;
        announce_outcome(&db, &guild_id, &called_off, &lang).await
    });
    Ok(true)
}
