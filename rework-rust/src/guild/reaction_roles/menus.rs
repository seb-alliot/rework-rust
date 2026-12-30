//! `GET /reaction-roles`: the menus, who holds their roles, and whether their
//! messages are still on Discord. They are the server's own, even inside a
//! network.
use std::collections::BTreeMap;

use runique::prelude::serde_json::Value;
use runique::{prelude::*, tokio::task::JoinSet};

use super::REACTION_ROLES;
use base_database::whole_row::whole_row;
use base_discord::{
    rights::bot_rights,
    server_content::server::{self, Server, kind},
};
use base_memory::menu_messages;
use base_redis::role_sizes;
use base_web::response::Failure;
use entities_community_life::reaction_role_menu::{Entity, Model};
use guild_core::{access::InGuild, features::sections::Sections};

/// How many members hold each role of the menus; a role gone from the server
/// is left out.
async fn holders<'a>(
    engine: &AEngine,
    server: &'a Server,
    menus: &[Model],
) -> BTreeMap<&'a str, i64> {
    let role_ids: HashSet<&str> = menus
        .iter()
        .filter_map(|menu| menu.options.as_array())
        .flatten()
        .filter_map(|option| option["roleId"].as_str())
        .collect();
    if role_ids.is_empty() {
        return BTreeMap::new();
    }
    let sizes = match role_sizes::of_server(engine, server.id()).await {
        Ok(sizes) => sizes,
        Err(error) => {
            tracing::warn!(%error, guild_id = server.id(), "membres par rôle illisibles");
            return BTreeMap::new();
        }
    };
    server
        .roles
        .iter()
        .filter(|role| role_ids.contains(role.id.as_str()))
        .map(|role| {
            let members = sizes.get(&role.id).copied().unwrap_or(0);
            (role.id.as_str(), members)
        })
        .collect()
}

/// Whether the message of each menu is still on Discord: `ok`, `missing`, or
/// `unknown` when Discord doesn't say. The menus are asked about together.
async fn statuses(server: &Server, menus: &[Model]) -> BTreeMap<String, &'static str> {
    let mut statuses = BTreeMap::new();
    let mut answers = JoinSet::new();
    for menu in menus {
        let holds_messages = server.channel(&menu.channel_id).is_none_or(|channel| {
            !matches!(channel.kind, kind::CATEGORY | kind::FORUM | kind::MEDIA)
        });
        let message_id = menu.message_id.clone().filter(|id| !id.is_empty());
        let Some(message_id) = message_id.filter(|_| holds_messages) else {
            statuses.insert(menu.id.clone(), "missing");
            continue;
        };
        let (menu_id, channel_id) = (menu.id.clone(), menu.channel_id.clone());
        answers.spawn(async move {
            let status = match menu_messages::is_message_there(&channel_id, &message_id).await {
                Some(true) => "ok",
                Some(false) => "missing",
                None => "unknown",
            };
            (menu_id, status)
        });
    }
    while let Some(answer) = answers.join_next().await {
        if let Ok((menu_id, status)) = answer {
            statuses.insert(menu_id, status);
        }
    }
    statuses
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MenusAnswer<'a> {
    menus: Vec<Value>,
    bot_role_access: Option<Value>,
    member_counts: BTreeMap<&'a str, i64>,
    message_statuses: BTreeMap<String, &'static str>,
}

/// `GET /reaction-roles`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, REACTION_ROLES).await?;
    let guild_id = member.guild_id.as_str();
    let menus = search!(Entity => GuildId eq guild_id, desc CreatedAt).all(db);
    let (menus, asked, bot) = tokio::join!(
        menus,
        server::server(guild_id),
        bot_rights::on_server(guild_id),
    );
    let menus = menus?;
    let asked = asked.ok();
    let (holders, statuses) = match asked.as_deref().and_then(Option::as_ref) {
        Some(server) => tokio::join!(holders(&engine, server, &menus), statuses(server, &menus)),
        None => (BTreeMap::new(), BTreeMap::new()),
    };
    let menus: Vec<Value> = menus.iter().map(whole_row).collect();
    Ok(Json(MenusAnswer {
        menus,
        bot_role_access: bot.map(|bot| bot.over_roles()),
        member_counts: holders,
        message_statuses: statuses,
    })
    .into_response())
}
