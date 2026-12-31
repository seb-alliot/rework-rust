//! The buttons of a lottery, each answered to who clicked alone.
use runique::prelude::tracing;

use super::PREFIX;
use base_discord::requests::messages::{self, Message};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use guild_lotteries::{
    requests::decide_on_discord,
    tickets::{self, Clicker},
};

/// What the name of a button asks for.
enum Asked<'a> {
    /// Their own tickets.
    Mine,
    /// All the offers.
    Pick,
    /// The offer at this place.
    Buy(usize),
    Decide {
        request_id: &'a str,
        is_accepted: bool,
    },
}

/// The lottery, and what is asked of it; `None` for a name the bot never gave.
fn read(custom_id: &str) -> Option<(&str, Asked<'_>)> {
    let mut parts = custom_id.strip_prefix(PREFIX)?.split(':');
    let action = parts.next()?;
    let lottery_id = parts.next().filter(|id| !id.is_empty())?;
    let target = parts.next().filter(|target| !target.is_empty());
    let asked = match action {
        "mine" => Asked::Mine,
        "pick" => Asked::Pick,
        "buy" => Asked::Buy(target?.parse().ok()?),
        "accept" | "reject" => Asked::Decide {
            request_id: target?,
            is_accepted: action == "accept",
        },
        _ => return None,
    };
    Some((lottery_id, asked))
}

pub async fn answer(call: &ComponentCall) -> Result<(), Failed> {
    // Paying may take longer than Discord waits.
    call.answer_later_privately().await?;
    let message = message_for(call).await?;
    // What was asked is done: an answer that fails doesn't undo it.
    if let Err(failure) = call.edit_answer(&message).await {
        let custom_id = &call.custom_id;
        tracing::warn!(%failure, custom_id, "réponse d'une loterie non affichée");
    }
    Ok(())
}

async fn message_for(call: &ComponentCall) -> Result<Message, Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(Message::text(said(call.lang, "lottery_buy_module_off")));
    };
    let Some((lottery_id, asked)) = read(&call.custom_id) else {
        return Ok(Message::text(said(call.lang, "lottery_buy_gone")));
    };
    let db = &call.engine.db;
    let clicker = Clicker {
        guild_id,
        user_id: &call.user_id,
        role_ids: &call.role_ids,
        lang: call.lang,
    };
    let told = match asked {
        Asked::Pick => return Ok(tickets::offers_to_pick(db, &clicker, lottery_id).await?),
        Asked::Mine => tickets::held_by(db, &clicker, lottery_id).await?,
        Asked::Buy(offer_at) => tickets::buy(db, &clicker, lottery_id, offer_at).await?,
        Asked::Decide { .. } if !call.is_privileged => said(call.lang, "lottery_request_forbidden"),
        Asked::Decide {
            request_id,
            is_accepted,
        } => {
            let decided = decide_on_discord(db, &clicker, lottery_id, request_id, is_accepted);
            let decided = decided.await?;
            if decided.was_handled {
                take_buttons_away(call).await;
            }
            decided.told
        }
    };
    Ok(Message::text(told))
}

/// The request was answered elsewhere: its notice offers nothing any more.
async fn take_buttons_away(call: &ComponentCall) {
    let Some(notice) = &call.message else {
        return;
    };
    let (channel_id, message_id) = (notice.channel_id.to_string(), notice.id.to_string());
    let bare = Message::default().with_components(Vec::new());
    if let Err(error) = messages::edit(&channel_id, &message_id, &bare).await {
        tracing::debug!(%error, message_id, "boutons d'une demande traitée non retirés");
    }
}
