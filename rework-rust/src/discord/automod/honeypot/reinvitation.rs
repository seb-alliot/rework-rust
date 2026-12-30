//! The way back of who is removed by the trap: a hacked account is often a real member.
use runique::{aliases::ADb, prelude::tracing, translation::Lang};

use super::{caught::Caught, settings::Settings};
use crate::refused;
use base_discord::{
    DiscordError,
    rights::{permissions::CREATE_INVITES, reach::BotReach},
    server_content::{
        invitations::{self, Invitation, NewInvitation},
        server::{self, Server, kind},
    },
};
use discord_shared::failures::Failed;
use guild_moderation::{
    applied_sanctions::Deed,
    bot_invitations::{note, source_of},
    bot_texts::said,
};
use member_notifications::{
    kinds::{JOIN_BLOCKED, Severity},
    sending::{Notice, send_and_see},
};

const ONE_DAY: u32 = 24 * 3600;

/// Sends the member an invitation for one person, when they are to be removed and the
/// server wants them back. Gives it, for it to be withdrawn should they stay.
pub async fn send(
    db: &ADb,
    caught: &Caught,
    deed: Deed,
    settings: &Settings,
    lang: Lang,
) -> Result<Option<Invitation>, Failed> {
    let verb = match deed {
        Deed::Kick => "x1_honeypot_verb_kick",
        Deed::Softban { .. } => "x1_honeypot_verb_softban",
        _ => return Ok(None),
    };
    if !settings.honeypot_reinvite {
        return Ok(None);
    }
    let guild_id = caught.guild_id.as_str();
    // Nobody is told that they were removed when the bot can't do it.
    if !is_within_reach(guild_id, &caught.user_id, deed)
        .await
        .map_err(refused)?
    {
        return Ok(None);
    }
    let found = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*found).as_ref() else {
        return Ok(None);
    };
    let invitation = match make(server, settings.public_channel_id.as_deref()).await {
        Ok(Some(invitation)) => invitation,
        Ok(None) => return Ok(None),
        Err(error) => {
            tracing::error!(%error, guild_id, "invitation du salon piège impossible");
            return Ok(None);
        }
    };
    note(
        db,
        guild_id,
        &invitation,
        source_of("Honeypot", "Réinvitation"),
    )
    .await;

    let url = invitation.url();
    let verb = said(lang, verb, &[]);
    let values = [
        ("verb", verb.as_str()),
        ("guild", server.name.as_str()),
        ("url", url.as_str()),
    ];
    let notice = Notice {
        guild_id,
        user_id: &caught.user_id,
        kind: &JOIN_BLOCKED,
        title: &said(lang, "ntf_join_blocked_title", &[]),
        message: &said(lang, "x1_honeypot_dm_blocked", &values),
        severity: Severity::Warning,
        link: Some(&url),
        actor_id: None,
        data: None,
    };
    if let Err(error) = send_and_see(db, notice).await {
        tracing::warn!(%error, guild_id, "invitation du salon piège non envoyée");
    }
    Ok(Some(invitation))
}

async fn is_within_reach(guild_id: &str, user_id: &str, deed: Deed) -> Result<bool, DiscordError> {
    let Some(target) = server::ask_member(guild_id, user_id).await? else {
        return Ok(false);
    };
    let reach = BotReach::on(guild_id).await?;
    Ok(match deed {
        Deed::Kick => reach.may_kick(&target),
        _ => reach.may_ban(&target),
    })
}

/// To the public channel of the server, else to those Discord welcomes in, else to the
/// first the bot may invite to.
async fn make(
    server: &Server,
    public_channel_id: Option<&str>,
) -> Result<Option<Invitation>, DiscordError> {
    let welcoming = [
        public_channel_id,
        server.protection.system_channel_id.as_deref(),
        server.protection.rules_channel_id.as_deref(),
    ];
    let chosen = welcoming
        .into_iter()
        .flatten()
        .find_map(|id| server.channel(id));
    let chosen = match chosen {
        Some(channel) => Some(channel),
        None => {
            let bot = server::member(server.id(), &server::bot_id().await?).await?;
            let Some(bot) = (*bot).as_ref() else {
                return Ok(None);
            };
            server.channels.iter().find(|channel| {
                channel.kind == kind::TEXT && server.allows(&channel.id, bot, CREATE_INVITES)
            })
        }
    };
    let Some(channel) = chosen else {
        return Ok(None);
    };
    let invitation = NewInvitation {
        max_age: ONE_DAY,
        max_uses: 1,
        ..NewInvitation::default()
    };
    let reason = "Kotbo Honeypot: Automatic reinvite";
    let made = invitations::create(&channel.id, invitation, reason).await?;
    Ok(Some(made))
}
