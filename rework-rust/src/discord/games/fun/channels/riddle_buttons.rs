//! « Indice » and « Passer », under a riddle: they act on the one under way, even below a
//! former one.
// Bot: riddleInteractions.ts.
use runique::{chrono::TimeDelta, prelude::*};

use super::{
    games_on,
    riddle::{answers_of, turn_of},
    words,
};
use base_database::db::now;
use base_discord::requests::messages::{self, Message};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use guild_fun::emoji_riddles::riddle_under_way::{buttons, change_riddle};

/// How long the channel has to look for the answer.
const BEFORE_SKIPPING: TimeDelta = TimeDelta::minutes(5);

pub async fn hint(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    if uses_given_in(call, guild_id).await?.is_none() {
        return tell_none(call).await;
    }
    let state = guild_fun::games(&call.engine.db, guild_id).await?;
    let answers = answers_of(state.emoji_riddle_answer.as_deref());
    let (Some(clue), Some(answer)) = (&state.emoji_riddle_emojis, answers.first()) else {
        return tell_none(call).await;
    };
    let hint = words::hint(answer);
    let values = [("clue", clue.as_str()), ("hint", &hint)];
    let text = said_with(call.lang, "fun_riddle_hint", &values);
    call.edit_answer(&Message::text(text)).await
}

pub async fn skip(call: &ComponentCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(channel_id)) = (call.guild_id.as_deref(), call.channel_ids.first())
    else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let Some(uses_given) = uses_given_in(call, guild_id).await? else {
        return tell_none(call).await;
    };
    let (db, lang) = (&call.engine.db, call.lang);
    // A right answer already sent goes first.
    let _turn = turn_of(guild_id).await;
    let before = guild_fun::games(db, guild_id).await?;
    if let Some(started_at) = before.emoji_riddle_started_at
        && let ready_at = started_at + BEFORE_SKIPPING
        && ready_at > now()
    {
        // Never told before it can be done.
        let when = format!("<t:{}:R>", ready_at.and_utc().timestamp() + 1);
        let text = said_with(lang, "fun_riddle_skip_wait", &[("when", &when)]);
        return call.edit_answer(&Message::text(text)).await;
    }

    let next = change_riddle(db, &before, uses_given, lang).await?;
    let answers = answers_of(before.emoji_riddle_answer.as_deref());
    let user = format!("<@{}>", call.user_id);
    let values = [
        ("user", user.as_str()),
        (
            "clue",
            before.emoji_riddle_emojis.as_deref().unwrap_or_default(),
        ),
        ("answer", answers.first().map_or("", String::as_str)),
        (
            "next",
            next.emoji_riddle_emojis.as_deref().unwrap_or_default(),
        ),
    ];
    let text = said_with(lang, "fun_riddle_skipped", &values);
    let message = Message::text(text).with_components(vec![buttons(lang)]);
    messages::post_or_why(channel_id, &message).await?;
    let done = Message::text(said(lang, "fun_riddle_skip_done"));
    call.edit_answer(&done).await
}

/// Whether the server keeps the riddles the bot brings; `None` when the button isn't in the
/// channel of the riddles.
async fn uses_given_in(call: &ComponentCall, guild_id: &str) -> Result<Option<bool>, Failed> {
    let games = games_on(&call.engine, guild_id).await?;
    let here = call.channel_ids.first();
    let games = (*games).as_ref();
    let games = games.filter(|games| games.fun_emoji_riddle_channel_id.as_ref() == here);
    Ok(games.map(|games| games.fun_emoji_riddle_use_defaults))
}

async fn tell_none(call: &ComponentCall) -> Result<(), Failed> {
    let text = Message::text(said(call.lang, "fun_riddle_off"));
    call.edit_answer(&text).await
}
