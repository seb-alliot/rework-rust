//! The buttons under a bet, for who bets and for who settles.
use super::{asked, referees, told};
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_clans::bets::{
    betting::Betting,
    entries::{Aimed, cancel, decline, join, leave, start},
    verdict::ask_side,
    whole_bet::WholeBet,
    words::Words,
};

/// `bet:<action>:<bet>:<side>`.
pub async fn pressed(call: &ComponentCall) -> Result<(), Failed> {
    let mut parts = call.custom_id.split(':').skip(1);
    let (Some(action), Some(bet_id)) = (parts.next(), parts.next()) else {
        return Ok(());
    };
    let (Some(guild_id), Some(member)) = (&call.guild_id, call.described_member()) else {
        return Ok(());
    };
    if action == "voidok" {
        return referees::call_off(call, guild_id, bet_id).await;
    }
    call.answer_later_privately().await?;
    let (db, lang) = (&call.engine.db, call.lang);
    let words = Words(lang);
    let betting = match Betting::to_bet(db, guild_id, lang).await {
        Ok(betting) => betting,
        Err(stopped) => return call.edit_answer(&told(Err(stopped))?).await,
    };
    let known = WholeBet::read(db, guild_id, &betting.data_id, bet_id).await?;
    let Some(whole) = known else {
        let why = Message::text(words.say("err_not_found", &[]));
        return call.edit_answer(&why).await;
    };
    let user_id = call.user_id.as_str();
    let answer = match action {
        "join" | "accept" => {
            let aimed = if action == "accept" {
                Some(Aimed::Invited)
            } else {
                Aimed::read(parts.next().unwrap_or("*"))
            };
            let Some(aimed) = aimed else {
                let why = Message::text(words.say("err_unknown_action", &[]));
                return call.edit_answer(&why).await;
            };
            told(join(db, &betting, bet_id, aimed, &member, lang).await)?
        }
        "pick" => asked(ask_side(db, &whole, lang).await)?,
        "decline" => told(decline(db, &betting, bet_id, user_id, lang).await)?,
        "leave" => told(leave(db, &betting, bet_id, user_id, lang).await)?,
        "cancel" => told(cancel(db, &betting, bet_id, user_id, lang).await)?,
        "start" => told(start(db, &betting, bet_id, user_id, lang).await)?,
        "resolve" => referees::ask_winner(call, &betting, &whole)?,
        "void" => referees::ask_void(call, &betting, &whole)?,
        _ => Message::text(words.say("err_unknown_action", &[])),
    };
    call.edit_answer(&answer).await
}
