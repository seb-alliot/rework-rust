//! The channel made for a call, that only those invited see, and which goes with it.
// Bot: staffLeadershipService.ts, `createCall`, `updateCall` and `deleteCall`.
use runique::{prelude::*, utils::aliases::ADb};

use super::{CREATE_NEW, NewCall};
use base_database::db::read_column;
use base_discord::{
    DiscordError,
    requests::changes::Target,
    rights::permissions::{
        CONNECT, MOVE_MEMBERS, MUTE_MEMBERS, SEND_MESSAGES, SPEAK, VIEW_CHANNEL,
    },
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        channels::is_of_server,
        server::{kind, server},
    },
};
use base_web::response::Failure;
use entities_servers::guild;
use entities_team::{staff_call as call, staff_member};
use guild_core::language;

/// Discord takes no longer name.
const LONGEST_NAME: usize = 100;

/// Makes the channel beside the one of the meetings; gives its identifier.
pub(super) async fn open(
    db: &ADb,
    guild_id: &str,
    new: &NewCall<'_>,
    wanted: &str,
    invited: &[staff_member::Model],
) -> Result<String, Failure> {
    let is_open = wanted == "THREAD";
    let (host, guest, closed) = if is_open {
        let writes = VIEW_CHANNEL | SEND_MESSAGES;
        (writes, writes, 0)
    } else {
        let speaks = VIEW_CHANNEL | CONNECT | SPEAK;
        (
            speaks | MUTE_MEMBERS | MOVE_MEMBERS,
            speaks,
            CONNECT | VIEW_CHANNEL,
        )
    };
    let mut rules = vec![
        NewRule::new(Target::Role(guild_id), 0, closed),
        NewRule::new(Target::Member(new.author_id), host, 0),
    ];
    let guests = invited.iter().filter(|line| line.user_id != new.author_id);
    rules.extend(guests.map(|line| NewRule::new(Target::Member(&line.user_id), guest, 0)));

    let name = format!("call-{}", new.title.to_lowercase());
    let name: Vec<&str> = name.split_whitespace().collect();
    let settings = ChannelSettings {
        name: Some(name.join("-").chars().take(LONGEST_NAME).collect()),
        kind: Some(if wanted == "STAGE" {
            kind::STAGE
        } else {
            kind::VOICE
        }),
        parent_id: category_of_meetings(db, guild_id).await?,
        rules: Some(rules),
        ..Default::default()
    };
    let reason = language::spoken_on(db, guild_id)
        .await
        .get("bot.y6_staff_call_create_reason")
        .replace("{user}", new.author_id);
    Ok(channel_changes::create(guild_id, &settings, &reason)
        .await?
        .id)
}

async fn category_of_meetings(db: &ADb, guild_id: &str) -> Result<Option<String>, Failure> {
    let held_in = read_column::<guild::Entity, Option<String>>(
        db,
        guild::Column::MeetingVoiceChannelId,
        (guild::Column::Id, guild_id),
    )
    .await?;
    let Some(held_in) = held_in.flatten() else {
        return Ok(None);
    };
    let server = server(guild_id).await?;
    let channel = (*server)
        .as_ref()
        .and_then(|server| server.channel(&held_in));
    let category = channel.and_then(|channel| channel.parent_id());
    Ok(category.map(str::to_string))
}

/// Removes the channel made for the call, once it is over or gone; a failure is only
/// logged. `why`: the key of the reason Discord keeps.
pub(super) async fn close(db: &ADb, guild_id: &str, call: &call::Model, why: &str) {
    let made = call.is_temp_channel && call.channel_mode == CREATE_NEW;
    let Some(channel_id) = call.discord_channel_id.as_deref().filter(|_| made) else {
        return;
    };
    let lang = language::spoken_on(db, guild_id).await;
    let closed = async {
        if is_of_server(channel_id, guild_id).await? {
            channel_changes::remove(channel_id, &lang.get(why)).await?;
        }
        Ok::<_, DiscordError>(())
    };
    match closed.await {
        Ok(()) | Err(DiscordError::Refused(404)) => {}
        Err(error) => tracing::warn!(%error, channel_id, "salon d'un appel non retiré"),
    }
}
