//! `GET /analytics/filters`: the channels, the roles and the server tags the
//! statistics can be narrowed to.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    Asked,
    channels::channel_tree::{categories, channels_inside, kind_name},
    discord_server, enter_to_read, kept_if, kept_or_read,
};
use base::{
    cache::role_menus::role_sizes,
    common::web::response::Failure,
    discord::server_content::server::{Channel, Role},
};
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};

const KEPT_SECONDS: u64 = 60;
const MOST_TAGS: u64 = 25;

#[derive(Serialize)]
pub struct ShownFilterChoices<'a> {
    pub categories: &'a [Value],
    pub roles: &'a [Value],
    pub tags: &'a [Value],
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut Asked::new()).await?;
    let guild_id = member.guild_id.as_str();
    let cache_key = format!("guild:{guild_id}:analytics:filters");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let (server, answered) = discord_server(guild_id).await;
        let Some(server) = (*server).as_ref() else {
            let nothing = json!({ "categories": [], "roles": [], "tags": [] });
            return kept_if(&nothing, answered);
        };
        let data_id = data_server(db, guild_id).await;
        let tags = profile::Entity::find()
            .select_only()
            .column(profile::Column::PrimaryGuildTag)
            .column_as(profile::Column::UserId.count(), "members")
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::GuildLeftAt.is_null())
            .filter(profile::Column::PrimaryGuildTag.is_not_null())
            .filter(profile::Column::PrimaryGuildTag.ne(""))
            .group_by(profile::Column::PrimaryGuildTag)
            .order_by_desc(profile::Column::UserId.count())
            .limit(MOST_TAGS)
            .into_tuple::<(String, i64)>()
            .all(db);
        let (sizes, tags) = tokio::join!(role_sizes(guild_id), tags);
        let tags: Vec<_> = tags?
            .into_iter()
            .map(|(tag, members)| json!({ "tag": tag, "members": members }))
            .collect();

        let group = |category: Option<&Channel>| {
            let id = category.map(|category| category.id.as_str());
            let channels: Vec<_> = channels_inside(server, id)
                .into_iter()
                .map(|channel| {
                    json!({
                        "id": channel.id,
                        "name": channel.name,
                        "kind": kind_name(channel),
                    })
                })
                .collect();
            (!channels.is_empty()).then(|| {
                json!({
                    "id": id,
                    "name": category.map(|category| category.name.as_str()),
                    "channels": channels,
                })
            })
        };
        let groups: Vec<_> = std::iter::once(None)
            .chain(categories(server).into_iter().map(Some))
            .filter_map(group)
            .collect();

        let mut roles: Vec<&Role> = server
            .roles
            .iter()
            .filter(|role| !role.managed && !server.is_everyone(role))
            .collect();
        roles.sort_by_key(|role| std::cmp::Reverse(role.position));
        let is_whole = sizes.is_ok();
        let sizes = sizes.ok();
        let roles: Vec<_> = roles
            .into_iter()
            .map(|role| {
                let members = sizes.as_ref().and_then(|sizes| sizes.get(&role.id));
                json!({
                    "id": role.id,
                    "name": role.name,
                    "color": format!("#{:06x}", role.color),
                    "members": members.copied().unwrap_or(0),
                })
            })
            .collect();
        let read = ShownFilterChoices {
            categories: &groups,
            roles: &roles,
            tags: &tags,
        };
        kept_if(&read, is_whole)
    })
    .await
}
