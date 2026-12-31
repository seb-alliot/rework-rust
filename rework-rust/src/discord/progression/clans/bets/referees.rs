//! Those who settle the bets: the administrators, and the roles the server named.
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::{failures::Failed, moderators::is_admin},
    sending::calls::{Call, ComponentCall},
};
use guild_clans::bets::{
    betting::Betting,
    verdict::{self, Place, Winning, settle, void},
    whole_bet::WholeBet,
    words::{Stopped, Words},
};

use super::{asked, told};

/// Why the member may not settle the bets, `None` when they may. `refusal`: the text for
/// what they wanted to do.
fn kept_out(call: &Call, betting: &Betting, refusal: &str) -> Option<Message> {
    let roles = betting.referee_roles();
    if is_admin(call) || roles.iter().any(|role| call.role_ids.contains(role)) {
        return None;
    }
    let words = Words(call.lang);
    let roles = roles.iter().map(|role| format!("<@&{role}>"));
    let roles = roles.collect::<Vec<_>>().join(", ");
    let roles = if roles.is_empty() {
        roles
    } else {
        words.say("referee_roles", &[("roles", &roles)])
    };
    Some(Message::text(words.say(refusal, &[("roles", &roles)])))
}

pub fn ask_winner(call: &Call, betting: &Betting, whole: &WholeBet) -> Result<Message, Failed> {
    match kept_out(call, betting, "only_admin_resolve") {
        Some(why) => Ok(why),
        None => asked(verdict::ask_winner(whole, call.lang)),
    }
}

pub fn ask_void(call: &Call, betting: &Betting, whole: &WholeBet) -> Result<Message, Failed> {
    match kept_out(call, betting, "only_admin_void") {
        Some(why) => Ok(why),
        None => asked(verdict::ask_void(whole, call.lang)),
    }
}

/// The bets of the server, for a referee; the others are told why not.
async fn enter(
    call: &ComponentCall,
    guild_id: &str,
    refusal: &str,
) -> Result<Option<Betting>, Failed> {
    let why = match Betting::to_bet(&call.engine.db, guild_id, call.lang).await {
        Ok(betting) => match kept_out(call, &betting, refusal) {
            None => return Ok(Some(betting)),
            Some(why) => why,
        },
        Err(stopped) => told(Err(stopped))?,
    };
    call.answer_privately(&why).await?;
    Ok(None)
}

/// The button that confirms: the question it is under becomes the answer.
pub async fn call_off(call: &ComponentCall, guild_id: &str, bet_id: &str) -> Result<(), Failed> {
    let Some(betting) = enter(call, guild_id, "only_admin_void").await? else {
        return Ok(());
    };
    call.update_later().await?;
    let place = Place {
        guild_id,
        data_id: &betting.data_id,
        bet_id,
    };
    let by = Some(call.user_id.as_str());
    let db = &call.engine.db;
    let done = void(db, place, by, "thread_voided_admin", call.lang).await;
    let words = Words(call.lang);
    let text = match done {
        Ok(_) => words.say("voided_done", &[]),
        Err(Stopped::Said(_)) => words.say("err_closed_or_busy", &[]),
        Err(Stopped::Database(error)) => return Err(error.into()),
    };
    finish(call, text).await
}

/// The menu of the sides.
pub async fn name_winner(call: &ComponentCall) -> Result<(), Failed> {
    let bet_id = call.custom_id.split(':').nth(2);
    let side = call.values.first().and_then(|side| side.parse().ok());
    let (Some(guild_id), Some(bet_id), Some(side)) = (&call.guild_id, bet_id, side) else {
        return Ok(());
    };
    let Some(betting) = enter(call, guild_id, "only_admin_resolve").await? else {
        return Ok(());
    };
    call.update_later().await?;
    let place = Place {
        guild_id,
        data_id: &betting.data_id,
        bet_id,
    };
    let by = Some(call.user_id.as_str());
    let db = &call.engine.db;
    let text = match settle(db, place, Winning::At(side), by, call.lang).await {
        Ok(whole) => {
            let side = whole.winning_side().map_or("", |side| side.label.as_str());
            Words(call.lang).say("verdict_saved", &[("side", side)])
        }
        Err(Stopped::Said(why)) => format!("❌ {why}"),
        Err(Stopped::Database(error)) => return Err(error.into()),
    };
    finish(call, text).await
}

async fn finish(call: &ComponentCall, text: String) -> Result<(), Failed> {
    let answer = Message::text(text).with_components(Vec::new());
    call.edit_answer(&answer).await
}
