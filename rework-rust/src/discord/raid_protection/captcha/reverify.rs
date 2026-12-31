//! `/reverify`: a member goes through the captcha again. Their roles are taken, and given
//! back once they pass.
// Bot: commands/moderation/reverify.ts; reverifyService.ts.
use runique::prelude::tracing;

use super::{
    Captcha,
    start::{SentBack, start},
};
use crate::{refused, settings};
use base_discord::{
    requests::messages::Message,
    rights::{
        permissions::MANAGE_ROLES,
        reach::{BotReach, outranks},
    },
    server_content::server,
};
use discord_shared::{calls::CommandCall, embeds, failures::Failed};
use entities_protection::member_jail;
use guild_core::network::data_server_of;
use guild_moderation::{applied_sanctions::jail, bot_texts::said};

pub async fn reverify(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let Some(target) = call.member("member") else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let lang = call.lang;
    let user_id = target.user.id.to_string();
    let refusal = match send_back(call, guild_id, &user_id).await {
        Ok(None) => None,
        Ok(Some(key)) => Some(said(lang, key, &[])),
        Err(failure) => {
            tracing::error!(%failure, guild_id, user_id, "membre non renvoyé au captcha");
            Some(reason_of(call, &failure))
        }
    };
    let title = said(lang, "rv_title", &[]);
    let embed = match refusal {
        Some(why) => embeds::failure(lang, &title, why).await,
        None => {
            let member = format!("<@{user_id}>");
            let done = said(lang, "rv_done", &[("member", &member)]);
            embeds::success(lang, &title, done).await
        }
    };
    call.edit_answer(&Message::embed(embed)).await
}

/// Why it broke: the usual words when nothing precise can be said.
fn reason_of(call: &CommandCall, failure: &Failed) -> String {
    let unexpected = Failed::Undelivered("").told();
    match failure.told() {
        told if told == unexpected => said(call.lang, "rv_error", &[]),
        told => told.to_string(),
    }
}

/// Gives why it can't be done, by the name of its text.
async fn send_back(
    call: &CommandCall,
    guild_id: &str,
    user_id: &str,
) -> Result<Option<&'static str>, Failed> {
    let engine = &call.engine;
    let member = server::ask_member(guild_id, user_id).await;
    let Some(member) = member.map_err(refused)? else {
        return Ok(Some("rv_error"));
    };
    if member.user.bot {
        return Ok(Some("rv_bot"));
    }
    if user_id == call.user_id {
        return Ok(Some("rv_self"));
    }
    let server = server::server(guild_id).await.map_err(refused)?;
    let (Some(server), Some(moderator)) = ((*server).as_ref(), call.described_member()) else {
        return Ok(Some("rv_error"));
    };
    if !outranks(server, &moderator, &member) {
        return Ok(Some("rv_hierarchy"));
    }
    let settings = settings::read(&engine.db, guild_id).await?;
    let settings = settings.filter(|settings| settings.captcha_enabled);
    let Some(settings) = settings else {
        return Ok(Some("rv_not_configured"));
    };
    let captcha = Captcha::of(engine, &settings).await;
    let (Some(unverified_role_id), Some(_)) = (captcha.unverified_role_id(), captcha.channel_id())
    else {
        return Ok(Some("rv_not_configured"));
    };
    let reach = BotReach::on(guild_id).await.map_err(refused)?;
    let is_reached =
        reach.has(MANAGE_ROLES) && reach.may_change(unverified_role_id) && reach.is_over(&member);
    if !is_reached {
        return Ok(Some("rv_unmanageable"));
    }
    let data_id = data_server_of(&engine.db, guild_id, member_jail::Entity).await;
    if jail::of_member(&engine.db, &data_id, user_id)
        .await?
        .is_some()
    {
        return Ok(Some("rv_jailed"));
    }

    // Those Discord gives itself can't be taken.
    let taken = server.roles.iter().filter(|role| {
        !role.managed
            && !server.is_everyone(role)
            && role.id != unverified_role_id
            && member.has_role(&role.id)
    });
    let sent_back = SentBack {
        role_ids: taken.map(|role| role.id.clone()).collect(),
        reason: &format!("Renvoyé au captcha par {}", call.user_tag()),
    };
    start(&captcha, &member, false, Some(sent_back)).await?;
    Ok(None)
}
