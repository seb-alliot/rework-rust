//! The invitations the bot makes itself, noted with what they are for: the arrivals they
//! bring are counted under it.
// Bot: inviteService.ts, `recordBotInvite`.
use runique::prelude::*;
use sea_query::OnConflict;

use base_database::db::now;
use base_discord::{
    rights::permissions::CREATE_INVITES,
    server_content::{
        invitations::{self, Invitation, NewInvitation},
        server::{self, Server, kind},
    },
};
use base_web::response::Failure;
use base_writing::sent_values::{cut_text, date_in, length};
use entities_measures::guild_invite::{ActiveModel, Column, Entity};

const LONGEST_SOURCE: usize = 60;

/// A week, for one person.
const FOR_ONE: NewInvitation = NewInvitation {
    max_age: 7 * 24 * 60 * 60,
    max_uses: 1,
    temporary: false,
    unique: true,
};

/// `Appel-Ban` out of `Appel` and `Ban`: what those of one feature are grouped by.
pub fn source_of(feature: &str, detail: &str) -> String {
    let detail = detail.split_whitespace().collect::<Vec<_>>().join(" ");
    let source = if detail.is_empty() {
        feature.to_string()
    } else {
        format!("{feature}-{detail}")
    };
    if length(&source) > LONGEST_SOURCE {
        format!("{}…", cut_text(&source, LONGEST_SOURCE - 1))
    } else {
        source
    }
}

/// Notes what `invitation` is for. The invitation works without it: failing to is only
/// logged.
pub async fn note(db: &ADb, guild_id: &str, invitation: &Invitation, source: String) {
    let whole = |number: Option<u32>| number.and_then(|number| i32::try_from(number).ok());
    let inviter = invitation.inviter.as_ref();
    let noted = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.to_string()),
        code: Set(invitation.code.clone()),
        inviter_id: Set(inviter.map(|inviter| inviter.id.clone())),
        inviter_tag: Set(inviter.map(|inviter| inviter.tag())),
        source_label: Set(Some(source)),
        uses: Set(whole(invitation.uses).unwrap_or(0)),
        max_uses: Set(whole(invitation.max_uses)),
        expires_at: Set(invitation.expires_at.as_deref().and_then(date_in)),
        is_temporary: Set(invitation.temporary),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    // The bot, told of it by Discord, may have written it first.
    let noted = Entity::insert(noted)
        .on_conflict(
            OnConflict::column(Column::Code)
                .update_columns([Column::SourceLabel, Column::UpdatedAt])
                .to_owned(),
        )
        .exec_without_returning(db)
        .await;
    if let Err(error) = noted {
        tracing::warn!(%error, guild_id, "provenance d'une invitation non notée");
    }
}

/// The address of an invitation for one person, in the channel `chosen` or in the first one
/// that allows it; `None` when no channel does. `source`: what it is for.
pub async fn open_for_one(
    db: &ADb,
    guild_id: &str,
    chosen: Option<&str>,
    reason: &str,
    source: String,
) -> Option<String> {
    match open_in_first(guild_id, chosen, reason).await {
        Ok(Some(invitation)) => {
            note(db, guild_id, &invitation, source).await;
            Some(invitation.url())
        }
        Ok(None) => None,
        Err(error) => {
            tracing::warn!(?error, guild_id, source, "invitation non créée");
            None
        }
    }
}

async fn open_in_first(
    guild_id: &str,
    chosen: Option<&str>,
    reason: &str,
) -> Result<Option<Invitation>, Failure> {
    let server = server::server(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(None);
    };
    for channel_id in candidates(server, chosen).await? {
        match invitations::create(channel_id, FOR_ONE, reason).await {
            Ok(invitation) => return Ok(Some(invitation)),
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
