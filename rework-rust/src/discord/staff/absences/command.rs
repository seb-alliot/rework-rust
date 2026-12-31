//! `/absent`: a member of the staff declares an absence, or ends one
//! (`apps/bot/src/commands/admin/absent.ts`).
use runique::prelude::*;

use base_discord::{requests::messages::Message, server_content::emojis::Emojis};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{done, refusal},
    sending::calls::{Call, CommandCall},
    server::servers::team_server,
};
use guild_staff_file::{Team, line_of};

use crate::{declaring, ending};

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    // That of the community, even typed on its staff's own server.
    let guild_id = team_server(&call.engine, guild_id).await?;
    let team = Team::of(&call.engine, &guild_id).await;
    let Some(author) = line_of(&team, &call.user_id).await? else {
        return refuse(call, "access_denied").await;
    };
    match call.path().as_slice() {
        ["declarer"] => declaring::declare_from(call, team, author).await,
        ["terminer"] => ending::end(call, &team).await,
        _ => Ok(()),
    }
}

/// `why`: the name its two texts share.
pub async fn refuse(call: &Call, why: &str) -> Result<(), Failed> {
    call.answer_privately(&refused(call, why).await).await
}

pub async fn refused(call: &Call, why: &str) -> Message {
    let text = |part: &str| said(call.lang, &format!("c1_absent_{why}_{part}"));
    refusal(&Emojis::of_discord().await, &text("title"), &text("desc"))
}

/// `title` and `text` by the end of their names.
pub async fn told_done(call: &Call, title: &str, text: &str, values: &[(&str, &str)]) -> Message {
    let title = said(call.lang, &format!("c1_absent_{title}"));
    let text = said_with(call.lang, &format!("c1_absent_{text}"), values);
    done(&Emojis::of_discord().await, &title, &text)
}
