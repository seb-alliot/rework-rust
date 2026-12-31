//! `/link`: opens the bridges of the server, shows them and changes them, as the page of
//! the dashboard does (`apps/bot/src/commands/admin/link.ts`).
mod managing;
mod opening;
mod shown;

use runique::{prelude::*, translation::with_lang};

use base_discord::requests::messages::{Embed, Message};
use base_web::response::Failure;
use discord_shared::{
    checks::failures::Failed, language::said, screens::embeds::failure, sending::calls::CommandCall,
};
use guild_channels::bridges::channel_links::bridge::Bridge;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let path = call.path();
    let done = async {
        match path.as_slice() {
            ["invite"] => opening::invite(call, guild_id).await,
            ["accept"] => opening::accept_code(call, guild_id).await,
            ["channels"] => opening::link_own(call, guild_id).await,
            ["direct"] => opening::link_directly(call, guild_id).await,
            ["add"] => opening::add(call, guild_id).await,
            ["leave"] => managing::take_out(call, guild_id).await,
            ["list"] => managing::list(call, guild_id).await,
            ["status"] => managing::status(call, guild_id).await,
            ["remove"] => managing::remove(call, guild_id).await,
            _ => managing::configure(call, guild_id).await,
        }
    };
    let embed = match with_lang(call.lang, done).await {
        Ok(embed) => embed,
        Err(refusal @ Failure::Refused(..)) => {
            let why = refusal.said().unwrap_or_default();
            failure(call.lang, &said(call.lang, "lnk_error"), why).await
        }
        Err(failure) => return Err(failure.into()),
    };
    call.edit_answer(&Message::embed(embed)).await
}

type Shown = Result<Embed, Failure>;

/// The bridge an option names, when the server takes part in it.
async fn named(call: &CommandCall, guild_id: &str, option: &str) -> Result<Bridge, Failure> {
    let id = call.text(option).unwrap_or_default();
    let found = Bridge::of_server(&call.engine.db, id, guild_id).await;
    found.map_err(|failure| match failure {
        Failure::Refused(..) => Failure::wrong("bot.lnk_bridge_not_found_here"),
        other => other,
    })
}

/// The channel an option names; the command requires it.
fn channel_in(call: &CommandCall, option: &str) -> String {
    let chosen = call.channel(option);
    chosen
        .map(|channel| channel.id.to_string())
        .unwrap_or_default()
}
