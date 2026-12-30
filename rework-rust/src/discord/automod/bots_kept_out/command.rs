//! `/bypass bot`: the owner lets a bot in, or reads which ones they did.
// Bot: commands/admin/bypass.ts.
use twilight_model::user::User;

use super::{EVENT, bypasses};
use crate::refused;
use base_discord::{
    requests::messages::{Embed, Message},
    server_content::server,
};
use discord_shared::{
    calls::{CommandCall, tag_of},
    embeds,
    failures::Failed,
};
use guild_discord_logs::event_channel::publish;
use guild_moderation::bot_texts::said;

pub async fn bypass(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let server = server::server(guild_id).await.map_err(refused)?;
    let is_owner = (*server)
        .as_ref()
        .is_some_and(|server| server.belongs_to(&call.user_id));
    if !is_owner {
        let body = said(call.lang, "x1_bypass_owner_body", &[]);
        return answer(call, refusal(call, "x1_bypass_owner_title", body).await).await;
    }
    match call.member("bot") {
        None => list(call, guild_id).await,
        Some(chosen) if !chosen.user.bot => {
            let user = format!("<@{}>", chosen.user.id);
            let body = said(
                call.lang,
                "x1_bypass_not_bot_body",
                &[("user", user.as_str())],
            );
            answer(call, refusal(call, "x1_bypass_not_bot_title", body).await).await
        }
        Some(chosen) => grant(call, guild_id, chosen.user).await,
    }
}

async fn list(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let lang = call.lang;
    let bypasses = bypasses::list(&call.engine, guild_id).await?;
    let lines = bypasses.iter().map(|(id, bypass)| {
        let until = (bypass.expires_at / 1000).to_string();
        said(
            lang,
            "x1_bypass_list_line",
            &[("id", id.as_str()), ("ts", until.as_str())],
        )
    });
    let mut lines = lines.collect::<Vec<_>>().join("\n");
    if lines.is_empty() {
        lines = said(lang, "x1_bypass_list_empty", &[]);
    }
    let title = said(lang, "x1_bypass_list_title", &[]);
    answer(call, embeds::info(lang, &title, lines).await).await
}

async fn grant(call: &CommandCall, guild_id: &str, bot: &User) -> Result<(), Failed> {
    let lang = call.lang;
    let bot_id = bot.id.to_string();
    let expires_at = bypasses::grant(&call.engine, guild_id, &bot_id, &call.user_id).await?;
    let until = format!("<t:{}:R>", expires_at / 1000);

    let named = format!("<@{bot_id}>");
    let values = [("bot", named.as_str()), ("until", until.as_str())];
    let title = said(lang, "x1_bypass_granted_title", &[]);
    let body = said(lang, "x1_bypass_granted_body", &values);
    let answered = answer(call, embeds::success(lang, &title, body).await).await;

    // The bot is let in, whether or not the owner could be answered.
    let tag = tag_of(bot);
    let values = [
        ("userId", call.user_id.as_str()),
        ("tag", tag.as_str()),
        ("botId", bot_id.as_str()),
        ("until", until.as_str()),
    ];
    let line = Message::text(said(lang, "x1_bypass_log", &values));
    publish(&call.engine.db, guild_id, EVENT, None, line).await;
    answered
}

async fn refusal(call: &CommandCall, title: &str, body: String) -> Embed {
    embeds::failure(call.lang, &said(call.lang, title, &[]), body).await
}

async fn answer(call: &CommandCall, embed: Embed) -> Result<(), Failed> {
    call.edit_answer(&Message::embed(embed)).await
}
