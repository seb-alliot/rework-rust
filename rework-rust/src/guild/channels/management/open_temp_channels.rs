//! `GET /channels-management/temp-voice/channels`: the voice channels members opened
//! that are still there. The bot renames, reserves and closes them: it holds what each
//! of them is going through in its memory.
use runique::prelude::*;

use crate::threads::auto_threads::{Doing, enter};
use base_cache::member_directory;
use base_discord::server_content::server::{self, kind};
use base_discord_people::identities::avatar_of;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_servers::temp_voice_channel::{Column, Entity};
use guild_core::access::Own;

const AVATAR_SIZE: u16 = 128;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenChannel {
    id: String,
    name: String,
    creator_id: String,
    creator_name: String,
    creator_avatar: Option<String>,
    members_count: usize,
    role_id: Option<String>,
    created_at: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let saved = search!(Entity => GuildId eq guild_id).all(db).await?;
    let server = server::read_again(guild_id).await?;
    // Out of reach, its channels aren't gone for all that.
    let Some(server) = (*server).as_ref() else {
        return Ok(Json(Vec::<OpenChannel>::new()).into_response());
    };

    let (open, gone): (Vec<_>, Vec<_>) = saved.into_iter().partition(|saved| {
        let channel = server.channel(&saved.id);
        channel.is_some_and(|channel| channel.kind == kind::VOICE)
    });
    if !gone.is_empty() {
        let gone = gone.into_iter().map(|gone| gone.id);
        Entity::delete_many()
            .filter(Column::Id.is_in(gone))
            .exec(db)
            .await?;
    }

    let creators: Vec<&str> = open.iter().map(|open| open.creator_id.as_str()).collect();
    let (known, sizes) = tokio::join!(
        member_directory::members(&engine, guild_id, &creators),
        member_directory::sizes_of_voice_channels(&engine, guild_id),
    );
    let mut shown = Vec::with_capacity(open.len());
    for open in open {
        let creator = match known.get(&open.creator_id) {
            Some(known) if known.on_server => {
                Some((known.shown_name().to_string(), known.avatar_url.clone()))
            }
            Some(_) => None,
            None => {
                let asked = server::member(guild_id, &open.creator_id).await.ok();
                let asked = asked.as_deref().and_then(Option::as_ref);
                asked.map(|creator| {
                    let picture = avatar_of(guild_id, creator, AVATAR_SIZE);
                    (creator.shown_name().to_string(), picture)
                })
            }
        };
        let (creator_name, creator_avatar) =
            creator.unwrap_or_else(|| ("Inconnu".to_string(), None));
        let channel = server.channel(&open.id);
        shown.push(OpenChannel {
            name: channel.map_or_else(String::new, |channel| channel.name.clone()),
            members_count: sizes.get(&open.id).copied().unwrap_or(0),
            created_at: iso_date(&open.created_at),
            id: open.id,
            creator_id: open.creator_id,
            creator_name,
            creator_avatar,
            role_id: open.role_id,
        });
    }
    Ok(Json(shown).into_response())
}
