//! `/paris`: opens a duel, a pool or a bet between sides.
// Bot: commands/community/paris.ts.
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, sending::calls::CommandCall};
use guild_clans::bets::{
    betting::Betting,
    opening::{Asked, Opponent, Shape, open},
    words::Words,
};
use guild_core::staff_server::is_staff_server;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let refuse = |why: &str| Message::text(Words(call.lang).say(why, &[]));
    let (Some(guild_id), Some(author)) = (&call.guild_id, call.described_member()) else {
        return call.answer_privately(&refuse("err_guild_only")).await;
    };
    call.answer_later_privately().await?;
    let db = &call.engine.db;
    if is_staff_server(db, guild_id).await? {
        return call.edit_answer(&refuse("err_staff_server")).await;
    }
    let betting = match Betting::to_bet(db, guild_id, call.lang).await {
        Ok(betting) => betting,
        Err(stopped) => return call.edit_answer(&super::told(Err(stopped))?).await,
    };
    let shape = match call.path().as_slice() {
        ["pool"] => Shape::Pool(call.integer("places").unwrap_or(0)),
        ["equipes"] => Shape::Teams(call.text("camps").unwrap_or_default()),
        _ => Shape::Duel(call.member("adversaire").map(|chosen| Opponent {
            user_id: chosen.user.id.to_string(),
            is_bot: chosen.user.bot,
        })),
    };
    let asked = Asked {
        shape,
        subject: call.text("sujet").unwrap_or_default(),
        stake: call.integer("mise").unwrap_or(0),
        channel_id: call.channel_ids.first().map_or("", String::as_str),
    };
    let opened = open(db, &betting, asked, &author, call.lang).await;
    call.edit_answer(&super::told(opened)?).await
}
