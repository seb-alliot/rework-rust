//! The invitations to a server that go with a bridge, and
//! `POST /channel-links/{group_id}/invite`, which makes one.
use runique::{prelude::*, translation::Lang};

use super::{
    super::channel_link_invites::enter_to_change,
    bridge::Bridge,
    linked,
    topics::{self, Invitations},
};
use base_discord::{
    DiscordError,
    server_content::{
        invitations::{self, Invitation, NewInvitation},
        server::{self, bot_id},
    },
};
use base_web::response::Failure;
use guild_core::access::Own;
use guild_moderation::bot_invitations::{note, source_of};

/// What the arrivals of these invitations are counted under.
const SOURCE: &str = "Link";
const FOR_TOPICS: &str = "Kotbo Link: Invitation pour la description des salons liés";
/// To link a channel by a code: a day, for five members.
const TO_LINK: NewInvitation = NewInvitation {
    max_age: 24 * 60 * 60,
    max_uses: 5,
    temporary: false,
    unique: false,
};

/// Whether an invitation can lead to the channel, which the server still has.
async fn is_reachable(guild_id: &str, channel_id: &str) -> Result<bool, DiscordError> {
    let server = server::server(guild_id).await?;
    let channel = (*server)
        .as_ref()
        .and_then(|server| server.channel(channel_id));
    Ok(channel
        .is_some_and(|channel| !channel.is_thread() && channel.kind != server::kind::CATEGORY))
}

/// The one that never ends for a channel, made by the bot once. The server `shown_on`
/// shows it: that is where the arrivals come from.
pub(super) async fn lasting(
    db: &ADb,
    member: &linked::Model,
    shown_on: &str,
    lang: Lang,
) -> Result<Option<String>, DiscordError> {
    if !is_reachable(&member.guild_id, &member.channel_id).await? {
        return Ok(None);
    }
    let bot_id = bot_id().await?;
    let made = invitations::of_channel(&member.channel_id).await;
    let kept = made.unwrap_or_default().into_iter().find(|invitation| {
        invitation.max_age == Some(0)
            && invitation.max_uses == Some(0)
            && (invitation.inviter.as_ref()).is_some_and(|inviter| inviter.id == bot_id)
    });
    if let Some(kept) = kept {
        return Ok(Some(kept.url()));
    }
    let reason = lang.get("bot.y6_clink_topic_invite_reason");
    let invitation =
        invitations::create(&member.channel_id, NewInvitation::default(), &reason).await?;
    note(
        db,
        &member.guild_id,
        &invitation,
        shown_on_source(shown_on).await,
    )
    .await;
    Ok(Some(invitation.url()))
}

async fn shown_on_source(guild_id: &str) -> String {
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    source_of(SOURCE, server.map_or(guild_id, |server| &server.name))
}

/// The address of an invitation that goes with a bridge being made; the bridge does
/// without it when Discord refuses.
async fn paired(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    asked: NewInvitation,
    reason: &str,
) -> Option<String> {
    let made = async {
        if !is_reachable(guild_id, channel_id).await? {
            return Ok(None);
        }
        let made = invitations::create(channel_id, asked, reason).await?;
        Ok::<Option<Invitation>, DiscordError>(Some(made))
    };
    match made.await {
        Ok(made) => {
            let made = made?;
            // The other server isn't known yet.
            note(db, guild_id, &made, source_of(SOURCE, "Appairage")).await;
            Some(made.url())
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, "invitation d'un pont impossible");
            None
        }
    }
}

pub(super) async fn with_new_bridge(db: &ADb, guild_id: &str, channel_id: &str) -> Option<String> {
    let lasting = NewInvitation::default();
    paired(db, guild_id, channel_id, lasting, FOR_TOPICS).await
}

pub async fn with_code(db: &ADb, guild_id: &str, channel_id: &str) -> Option<String> {
    let reason = "Kotbo Link: Invitation pour lier le salon";
    paired(db, guild_id, channel_id, TO_LINK, reason).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Made {
    invite_url: String,
    /// The descriptions of the channels are being written again with it.
    topic_updated: bool,
}

/// `POST /channel-links/{group_id}/invite`
pub async fn invite(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, group_id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter_to_change(db, &member).await?;
    let bridge = Bridge::of_server(db, &group_id, guild_id).await?;
    let mut members = bridge.members.iter();
    let own = members.find(|member| member.guild_id == guild_id);
    let refused = || Failure::wrong("api.bridge_invite_impossible");
    let own = own.ok_or_else(refused)?;
    if !is_reachable(guild_id, &own.channel_id).await? {
        return Err(refused());
    }
    let made = invitations::create(&own.channel_id, NewInvitation::default(), FOR_TOPICS).await?;
    note(db, guild_id, &made, shown_on_source(guild_id).await).await;
    let topic_updated = bridge.group.update_topic;
    if topic_updated {
        topics::refresh(&engine, &bridge.group.id, Invitations::Shown);
    }
    let made = Made {
        invite_url: made.url(),
        topic_updated,
    };
    Ok((StatusCode::CREATED, Json(made)).into_response())
}
