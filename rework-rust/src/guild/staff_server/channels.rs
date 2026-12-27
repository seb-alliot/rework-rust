//! `GET /staff-server/channels`: the channels of the server the staff works
//! on, for the pages that choose one of them.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};

use super::STAFF_SERVER;
use base_discord::server_content::server::{self, Channel, Server, kind};
use base_web::response::Failure;
use base_writing::format::name_sort_key;
use entities_team::staff_server_link as link;
use guild_core::{access::InGuild, features};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelsAnswer<'a> {
    pub staff_guild_id: &'a str,
    pub staff_guild_name: &'a str,
    pub channels: Vec<NamedChannel<'a>>,
    pub voice_channels: Vec<NamedChannel<'a>>,
    pub categories: Vec<NamedChannel<'a>>,
}

#[derive(Serialize)]
pub struct NamedChannel<'a> {
    id: &'a str,
    name: &'a str,
}

/// Open whatever sections the member has: the pages of the staff, of the
/// meetings and of the tickets ask it each time. With the module off, or
/// without a link, the answer is empty rather than refused.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let Some(staff_id) = linked_server(db, &member.guild_id).await? else {
        return Ok(Json(json!({
            "staffGuildId": null,
            "staffGuildName": null,
            "channels": [],
            "voiceChannels": [],
            "categories": [],
        }))
        .into_response());
    };

    let staff_server = server::server(&staff_id).await?;
    let staff_server = (*staff_server).as_ref();
    let of_kinds =
        |kinds: &[u8]| staff_server.map_or_else(Vec::new, |server| channels_of(server, kinds));
    Ok(Json(ChannelsAnswer {
        staff_guild_id: &staff_id,
        staff_guild_name: staff_server.map_or(&staff_id, |server| &server.name),
        channels: of_kinds(&[kind::TEXT, kind::ANNOUNCEMENT]),
        voice_channels: of_kinds(&[kind::VOICE, kind::STAGE]),
        categories: of_kinds(&[kind::CATEGORY]),
    })
    .into_response())
}

/// The server the staff of `guild_id` works on, while the module runs.
async fn linked_server(db: &ADb, guild_id: &str) -> Result<Option<String>, DbErr> {
    let staff_id = link::Entity::find()
        .select_only()
        .column(link::Column::StaffGuildId)
        .filter(link::Column::MainGuildId.eq(guild_id))
        .filter(link::Column::Enabled.eq(true))
        .order_by_asc(link::Column::CreatedAt)
        .into_tuple::<String>()
        .one(db)
        .await?;
    // Most servers have no link: whether the module runs isn't asked for them.
    let Some(staff_id) = staff_id else {
        return Ok(None);
    };
    let Some((_, _, running)) = features::of_server_named(db, guild_id).await? else {
        return Ok(None);
    };
    Ok((running.get(STAFF_SERVER) == Some(&true)).then_some(staff_id))
}

/// The channels of these `kinds`, by name.
fn channels_of<'a>(server: &'a Server, kinds: &[u8]) -> Vec<NamedChannel<'a>> {
    let mut channels: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|channel| kinds.contains(&channel.kind))
        .collect();
    channels.sort_by_cached_key(|channel| name_sort_key(&channel.name));
    channels
        .into_iter()
        .map(|channel| NamedChannel {
            id: &channel.id,
            name: &channel.name,
        })
        .collect()
}
