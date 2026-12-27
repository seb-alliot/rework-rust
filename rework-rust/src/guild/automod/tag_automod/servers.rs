//! `GET /tag-automod/search?q=`: the servers Kotbo knows, to aim a rule at.
//! Without a search, those whose tag members of this server display.
use runique::prelude::Serialize;
use std::cmp::Reverse;

use runique::{db::sql_dialect::like_pattern, prelude::*};
use sea_orm::{Condition, DerivePartialModel, QueryTrait};
use sea_query::{NullOrdering, Order, SelectStatement};

use super::{Doing, enter, fleet};
use base_web::response::Failure;
use base_writing::{format::is_discord_id, sent_values::cut_text};
use entities_measures::discord_external_guild::{self as external, Column, Entity};
use entities_servers::member_profile as profile;
use guild_core::{access::Own, network::data_server};

const MOST_SERVERS: usize = 20;
const LONGEST_SEARCH: usize = 100;
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com";

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    q: String,
}

/// What the page shows of a server.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "external::Entity")]
struct KnownServer {
    guild_id: String,
    name: String,
    icon: Option<String>,
    member_count: Option<i32>,
    tag: Option<String>,
    badge: Option<String>,
}

/// The members still on the server who display the tag of another one. The
/// profiles are shared by the servers of a network.
fn wearing_a_tag(data_id: &str) -> Select<profile::Entity> {
    profile::Entity::find()
        .select_only()
        .column(profile::Column::PrimaryGuildId)
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::GuildLeftAt.is_null())
        .filter(profile::Column::PrimaryGuildId.is_not_null())
}

fn servers_worn(data_id: &str) -> SelectStatement {
    wearing_a_tag(data_id).into_query()
}

/// The servers a search names, by name, tag or identifier. Every other server
/// without one.
fn listed(guild_id: &str, searched: &str) -> Select<Entity> {
    let servers = Entity::find().filter(Column::GuildId.ne(guild_id));
    if searched.is_empty() {
        return servers;
    }
    let like = like_pattern("%", searched, "%");
    servers.filter(
        Condition::any()
            .add(Column::Name.ilike(like.clone()))
            .add(Column::Tag.ilike(like))
            .add(Column::GuildId.eq(searched)),
    )
}

#[derive(Serialize)]
pub struct ServersAnswer<'a> {
    pub servers: Vec<ListedServer<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedServer<'a> {
    pub guild_id: &'a str,
    pub name: &'a str,
    pub icon_url: Option<String>,
    pub tag: Option<&'a str>,
    pub badge_url: Option<String>,
    pub member_count: Option<i32>,
    /// The members of this server who display its tag.
    pub holders: i64,
    /// How many other servers warn against it.
    pub fleet_blocks: usize,
    /// Kotbo never saw it.
    pub unlisted: bool,
}

pub async fn read_found(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let searched = cut_text(asked.q.trim(), LONGEST_SEARCH);
    let data_id = data_server(db, guild_id).await;

    let wearers = wearing_a_tag(&data_id)
        .column_as(profile::Column::Id.count(), "wearers")
        .group_by(profile::Column::PrimaryGuildId)
        .into_tuple::<(Option<String>, i64)>()
        .all(db);
    let worn = listed(guild_id, searched)
        .filter(Column::GuildId.in_subquery(servers_worn(&data_id)))
        .into_partial_model::<KnownServer>()
        .all(db);
    let (wearers, mut servers) = tokio::try_join!(wearers, worn)?;
    let wearers: HashMap<String, i64> = wearers
        .into_iter()
        .filter_map(|(server, members)| Some((server?, members)))
        .collect();
    let wearers_of = |server: &KnownServer| wearers.get(&server.guild_id).copied().unwrap_or(0);

    // The tags worn here first, then the largest servers.
    servers.sort_by_key(|server| (Reverse(wearers_of(server)), Reverse(server.member_count)));
    servers.truncate(MOST_SERVERS);
    if !searched.is_empty() && servers.len() < MOST_SERVERS {
        let others = listed(guild_id, searched)
            .filter(Column::GuildId.not_in_subquery(servers_worn(&data_id)))
            .order_by_with_nulls(Column::MemberCount, Order::Desc, NullOrdering::Last)
            .limit((MOST_SERVERS - servers.len()) as u64)
            .into_partial_model::<KnownServer>()
            .all(db)
            .await?;
        servers.extend(others);
    }

    // An identifier Kotbo never saw can still be aimed at: a partner, or a
    // hostile server whose tag nobody displays yet.
    let unlisted = Some(searched.trim()).filter(|id| {
        is_discord_id(id) && *id != guild_id && servers.iter().all(|server| server.guild_id != *id)
    });
    let mut ids: Vec<&str> = servers
        .iter()
        .map(|server| server.guild_id.as_str())
        .collect();
    ids.extend(unlisted);
    let warnings = fleet::warnings_about(db, &ids).await?;
    let warnings_about = |id: &str| warnings.get(id).copied().unwrap_or(0);

    let mut shown: Vec<_> = servers
        .iter()
        .map(|server| ListedServer {
            guild_id: &server.guild_id,
            name: &server.name,
            icon_url: icon_address(server),
            tag: server.tag.as_deref(),
            badge_url: badge_address(server),
            member_count: server.member_count,
            holders: wearers_of(server),
            fleet_blocks: warnings_about(&server.guild_id),
            unlisted: false,
        })
        .collect();
    if let Some(id) = unlisted {
        shown.push(ListedServer {
            guild_id: id,
            name: id,
            icon_url: None,
            tag: None,
            badge_url: None,
            member_count: None,
            holders: 0,
            fleet_blocks: warnings_about(id),
            unlisted: true,
        });
    }
    Ok(Json(ServersAnswer { servers: shown }).into_response())
}

/// Where Discord serves the icon. Some are kept as a whole address already.
fn icon_address(server: &KnownServer) -> Option<String> {
    let icon = server.icon.as_deref().filter(|icon| !icon.is_empty())?;
    if icon.starts_with("http://") || icon.starts_with("https://") {
        return Some(icon.to_string());
    }
    let extension = if icon.starts_with("a_") { "gif" } else { "png" };
    let id = &server.guild_id;
    Some(format!(
        "{DISCORD_IMAGES}/icons/{id}/{icon}.{extension}?size=128"
    ))
}

fn badge_address(server: &KnownServer) -> Option<String> {
    let badge = server.badge.as_deref().filter(|badge| !badge.is_empty())?;
    let id = &server.guild_id;
    Some(format!("{DISCORD_IMAGES}/clan-badges/{id}/{badge}.png"))
}
