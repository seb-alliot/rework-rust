//! The invitation that lets a member back on the server they were banned from.
use runique::{prelude::*, utils::aliases::ADb};

use crate::{bot_invitations, bot_texts::said};
use base_discord::{
    rights::permissions::CREATE_INVITES,
    server_content::{
        invitations::{self, NewInvitation},
        server::{self, Server, kind},
    },
};
use base_web::response::Failure;
use guild_core::language;

/// A week, for one person.
const INVITATION: NewInvitation = NewInvitation {
    max_age: 7 * 24 * 60 * 60,
    max_uses: 1,
    temporary: false,
    unique: true,
};

/// Its address, in the channel the server chose or in the first one that allows it;
/// `None` when no channel does.
pub async fn open(db: &ADb, guild_id: &str, chosen: Option<&str>) -> Option<String> {
    match open_in_first(db, guild_id, chosen).await {
        Ok(address) => address,
        Err(error) => {
            tracing::warn!(?error, guild_id, "invitation de retour non créée");
            None
        }
    }
}

async fn open_in_first(
    db: &ADb,
    guild_id: &str,
    chosen: Option<&str>,
) -> Result<Option<String>, Failure> {
    let server = server::server(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(None);
    };
    let lang = language::spoken_on(db, guild_id).await;
    let reason = said(lang, "y6_appeal_invite_reason", &[]);
    for channel_id in candidates(server, chosen).await? {
        match invitations::create(channel_id, INVITATION, &reason).await {
            Ok(invitation) => {
                let source = bot_invitations::source_of("Appel", "Ban");
                bot_invitations::note(db, guild_id, &invitation, source).await;
                return Ok(Some(invitation.url()));
            }
            Err(error) => tracing::debug!(%error, channel_id, "invitation refusée ici"),
        }
    }
    Ok(None)
}

async fn candidates<'a>(server: &'a Server, chosen: Option<&str>) -> Result<Vec<&'a str>, Failure> {
    let bot = server::member(server.id(), &server::bot_id().await?).await?;
    let protection = &server.protection;
    let named = [
        chosen,
        protection.rules_channel_id.as_deref(),
        protection.system_channel_id.as_deref(),
    ];
    let named = named
        .into_iter()
        .flatten()
        .filter_map(|id| server.channel(id));
    let open = server.channels.iter().filter(|channel| {
        let is_talked_in = matches!(
            channel.kind,
            kind::TEXT | kind::ANNOUNCEMENT | kind::VOICE | kind::STAGE
        );
        let may_invite = (*bot)
            .as_ref()
            .is_some_and(|bot| server.allows(&channel.id, bot, CREATE_INVITES));
        is_talked_in && may_invite
    });
    let mut ids: Vec<&str> = Vec::new();
    for channel in named.chain(open).filter(|channel| !channel.is_thread()) {
        if !ids.contains(&channel.id.as_str()) {
            ids.push(&channel.id);
        }
    }
    Ok(ids)
}
