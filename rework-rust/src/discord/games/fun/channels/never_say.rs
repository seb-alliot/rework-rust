//! Who says yes or no is caught.
use super::{
    played::{BRIEFLY, Played},
    words::says_yes_or_no,
};
use crate::scores::{Game, count_point};
use discord_shared::{checks::failures::Failed, language::said_with};

pub async fn play(played: &Played<'_>) -> Result<(), Failed> {
    let lang = played.lang().await;
    if !says_yes_or_no(&played.message.content, lang) {
        return Ok(());
    }
    played.remove().await;
    let (db, guild_id) = (played.db(), played.guild_id);
    let count = count_point(db, guild_id, &played.user_id, Game::NeverSay).await?;
    let count = count.to_string();
    let values = [("user", played.user.as_str()), ("count", &count)];
    let text = said_with(lang, "y1_fun_never_say", &values);
    played.say_for(BRIEFLY, text).await;
    Ok(())
}
