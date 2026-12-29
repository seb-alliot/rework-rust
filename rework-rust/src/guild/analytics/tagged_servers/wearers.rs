//! `GET /analytics/server-tags`: the server tags the members wear, by server.
use runique::{prelude::*, translation::t};

use super::{
    described::{badge_address, icon_address},
    worn_tags::{Members, Tagged, sheets_of},
};
use crate::{
    Asked, discord_server, enter_to_read, kept_if, kept_or_read, reading::periods::text_asked,
    rounded,
};
use base_discord_people::identities::tag_badge;
use base_web::response::Failure;
use base_writing::format::iso_date;
use guild_core::{
    access::InGuild,
    network::data_server,
    user::guilds::{self, Guild},
};

const KEPT_SECONDS: u64 = 120;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownWearers<'a> {
    pub total_members: i64,
    pub tagged_members: i64,
    pub own_guild_tagged: i64,
    pub external_tagged: i64,
    pub untagged_members: i64,
    pub server_count: usize,
    pub own_guild: OwnServer<'a>,
    pub servers: Vec<WornServer>,
    pub members: Vec<Wearer>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnServer<'a> {
    pub guild_id: &'a str,
    pub name: String,
    pub icon_url: Option<String>,
    pub tag: Option<String>,
    pub badge_url: Option<String>,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WornServer {
    pub guild_id: String,
    pub name: Option<String>,
    pub icon_url: Option<String>,
    pub tag: Option<String>,
    pub badge_url: Option<String>,
    pub count: i64,
    pub share: f64,
    pub is_own_guild: bool,
    pub bot_present: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wearer {
    pub user_id: String,
    pub name: String,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub tag: String,
    pub badge_url: Option<String>,
    pub server_id: String,
    pub server_name: Option<String>,
    pub is_own_guild: bool,
    pub updated_at: Option<String>,
}

/// `GET /analytics/server-tags?includeBots=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let with_bots = text_asked(&asked, "includeBots") == Some("1");
    let bots = if with_bots { "b" } else { "" };
    let cache_key = format!("guild:{guild_id}:analytics:server-tags:{bots}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let of = Members {
            data_id: data_server(db, guild_id).await,
            with_bots,
        };
        let (total, worn) = tokio::try_join!(of.count(db), of.servers_worn(db))?;
        let tagged: i64 = worn.iter().map(|worn| worn.count).sum();
        let sheets = sheets_of(&engine, &worn).await?;
        let (server, answered) = discord_server(guild_id).await;
        let of_bot = guilds::of_bot().await;
        let is_whole = answered && of_bot.is_ok();
        let of_bot = of_bot.unwrap_or_default();
        let of_bot: HashMap<&str, &Guild> = of_bot
            .iter()
            .map(|server| (server.id.as_str(), server))
            .collect();

        let servers: Vec<WornServer> = worn
            .into_iter()
            .map(|worn| {
                let sheet = sheets.get(&worn.server_id);
                let live = of_bot.get(worn.server_id.as_str());
                let is_own = worn.server_id == guild_id;
                let icon = match live {
                    Some(live) => live.icon.as_deref(),
                    None => sheet.and_then(|sheet| sheet.icon.as_deref()),
                };
                let badge = worn.badge.as_deref();
                let badge = badge.or_else(|| sheet?.badge.as_deref());
                let kept_name = sheet.map(|sheet| &sheet.name);
                WornServer {
                    name: live
                        .map(|live| &live.name)
                        .or(kept_name)
                        .filter(|name| !name.is_empty())
                        .cloned(),
                    icon_url: icon_address(&worn.server_id, icon),
                    badge_url: badge_address(&worn.server_id, badge),
                    tag: Some(worn.tag),
                    count: worn.count,
                    share: if tagged > 0 {
                        rounded(worn.count as f64 / tagged as f64 * 1000.0) / 10.0
                    } else {
                        0.0
                    },
                    is_own_guild: is_own,
                    bot_present: is_own
                        || live.is_some()
                        || sheet.is_some_and(|sheet| sheet.bot_present),
                    guild_id: worn.server_id,
                }
            })
            .collect();
        let members = of.wearers(db, guild_id).await?;
        let own = servers.iter().find(|server| server.is_own_guild);
        let own_tagged = own.map_or(0, |own| own.count);
        let live = (*server).as_ref();
        let own_name = live.map(|server| server.name.clone());
        let shown = ShownWearers {
            total_members: total,
            tagged_members: tagged,
            own_guild_tagged: own_tagged,
            external_tagged: tagged - own_tagged,
            untagged_members: (total - tagged).max(0),
            server_count: servers.len(),
            own_guild: OwnServer {
                guild_id,
                name: own_name
                    .or_else(|| own?.name.clone())
                    .unwrap_or_else(|| t("dashboard.ba_this_server").into_owned()),
                icon_url: match live {
                    Some(server) => icon_address(guild_id, server.icon.as_deref()),
                    None => own.and_then(|own| own.icon_url.clone()),
                },
                tag: own.and_then(|own| own.tag.clone()),
                badge_url: own.and_then(|own| own.badge_url.clone()),
                count: own_tagged,
            },
            members: members
                .into_iter()
                .map(|member| shown_wearer(member, guild_id, &servers))
                .collect(),
            servers,
        };
        kept_if(&shown, is_whole)
    })
    .await
}

fn shown_wearer(member: Tagged, guild_id: &str, servers: &[WornServer]) -> Wearer {
    let server_id = member.primary_guild_id.unwrap_or_default();
    let name = member.display_name.or(member.global_name);
    let name = name.or_else(|| member.username.clone());
    Wearer {
        name: name.unwrap_or_else(|| t("api.unnamed_user").replace("{}", &member.user_id)),
        username: member.username,
        avatar_url: member.avatar_url,
        tag: member.primary_guild_tag.unwrap_or_default(),
        badge_url: member
            .primary_guild_badge
            .map(|badge| tag_badge(&server_id, &badge)),
        server_name: servers
            .iter()
            .find(|server| server.guild_id == server_id)
            .and_then(|server| server.name.clone()),
        is_own_guild: server_id == guild_id,
        updated_at: member.primary_guild_updated_at.as_ref().map(iso_date),
        user_id: member.user_id,
        server_id,
    }
}
