//! `GET /staff-server`: the servers linked with this one, as a community's or
//! as its staff's, with the roles that stand for each other.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{
    STAFF_SERVER,
    links::{link_columns, shown_hierarchy, shown_mapping},
};
use base::{
    common::web::response::Failure,
    discord::{
        people::identities::icon_of,
        server_content::server::{self, Server},
    },
};
use entities_team::{
    staff_hierarchy as hierarchy, staff_role as grade, staff_server_link as link,
    staff_server_link::Column, staff_server_role_mapping as mapping,
};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};
use guild_staff::organisation::roles;

const ICON_SIZE: u16 = 128;

/// The servers of the links, by identifier; `None` for one the bot left or
/// Discord doesn't tell of.
type Servers = HashMap<String, Arc<Option<Server>>>;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, STAFF_SERVER)
        .await?
        .rights(STAFF_SERVER);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(STAFF_SERVER));
    }

    let guild_id = member.guild_id.as_str();
    let either_end = Condition::any()
        .add(Column::MainGuildId.eq(guild_id))
        .add(Column::StaffGuildId.eq(guild_id));
    let links = link::Entity::find()
        .filter(either_end)
        .order_by_desc(Column::CreatedAt)
        .all(db)
        .await?;
    if links.is_empty() {
        return Ok(Json(json!([])).into_response());
    }

    let (mappings, hierarchies, servers) = tokio::join!(
        mappings_of(db, &links),
        hierarchies_of(db, &links),
        servers_of(&links),
    );
    let (mappings, hierarchies) = (mappings?, hierarchies?);
    let links: Vec<_> = links
        .iter()
        .map(|link| {
            let main = known(&servers, &link.main_guild_id);
            let staff = known(&servers, &link.staff_guild_id);
            let is_main = link.main_guild_id == guild_id;
            let (other_id, other) = if is_main {
                (&link.staff_guild_id, staff)
            } else {
                (&link.main_guild_id, main)
            };

            let mut shown = link_columns(link);
            shown["hierarchy"] = link
                .hierarchy_id
                .as_ref()
                .and_then(|id| hierarchies.get(id))
                .cloned()
                .into();
            shown["isMain"] = is_main.into();
            shown["otherGuildId"] = other_id.as_str().into();
            shown["otherGuildName"] = name_of(other, other_id).into();
            shown["otherGuildIcon"] = other.and_then(|other| icon_of(other, ICON_SIZE)).into();
            shown["mainGuildName"] = name_of(main, &link.main_guild_id).into();
            shown["staffGuildName"] = name_of(staff, &link.staff_guild_id).into();
            shown["roleMappings"] = mappings
                .iter()
                .filter(|(mapping, _)| mapping.link_id == link.id)
                .map(|(mapping, grade)| {
                    let mut shown = shown_mapping(mapping);
                    shown["staffRole"] = grade.as_ref().map(roles::role_as_json).into();
                    let main_role = mapping.main_discord_role_id.as_deref();
                    let (name, color) = role_of(main, main_role);
                    shown["mainRoleName"] = name.into();
                    shown["mainRoleColor"] = color.into();
                    let staff_role = mapping.staff_discord_role_id.as_deref();
                    let (name, color) = role_of(staff, staff_role);
                    shown["staffRoleName"] = name.into();
                    shown["staffRoleColor"] = color.into();
                    shown
                })
                .collect();
            shown
        })
        .collect();
    Ok(Json(links).into_response())
}

/// The role mappings of the links, each with its grade.
async fn mappings_of(
    db: &ADb,
    links: &[link::Model],
) -> Result<Vec<(mapping::Model, Option<grade::Model>)>, DbErr> {
    let mappings = mapping::Entity::find()
        .filter(mapping::Column::LinkId.is_in(links.iter().map(|link| link.id.as_str())))
        .order_by_asc(mapping::Column::Id)
        .all(db)
        .await?;
    let grade_ids: HashSet<&str> = mappings
        .iter()
        .filter_map(|mapping| mapping.staff_role_id.as_deref())
        .collect();
    let grades = if grade_ids.is_empty() {
        Vec::new()
    } else {
        grade::Entity::find()
            .filter(grade::Column::Id.is_in(grade_ids))
            .all(db)
            .await?
    };
    Ok(mappings
        .into_iter()
        .map(|mapping| {
            let grade = grades
                .iter()
                .find(|grade| Some(&grade.id) == mapping.staff_role_id.as_ref())
                .cloned();
            (mapping, grade)
        })
        .collect())
}

/// The hierarchies the links are about, by identifier.
async fn hierarchies_of(db: &ADb, links: &[link::Model]) -> Result<HashMap<String, Value>, DbErr> {
    let ids: HashSet<&str> = links
        .iter()
        .filter_map(|link| link.hierarchy_id.as_deref())
        .collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let hierarchies = hierarchy::Entity::find()
        .filter(hierarchy::Column::Id.is_in(ids))
        .all(db)
        .await?;
    Ok(hierarchies
        .iter()
        .map(|hierarchy| (hierarchy.id.clone(), shown_hierarchy(hierarchy)))
        .collect())
}

/// Both ends of each link. A server that can't be read shows under its
/// identifier: the links stay manageable without Discord.
async fn servers_of(links: &[link::Model]) -> Servers {
    let ids: HashSet<&str> = links
        .iter()
        .flat_map(|link| [link.main_guild_id.as_str(), link.staff_guild_id.as_str()])
        .collect();
    let mut answers = tokio::task::JoinSet::new();
    for id in ids {
        let id = id.to_string();
        answers.spawn(async move {
            match server::server(&id).await {
                Ok(server) => Some((id, server)),
                Err(error) => {
                    tracing::warn!(%error, guild_id = %id, "serveur lié illisible");
                    None
                }
            }
        });
    }
    let mut servers = Servers::new();
    while let Some(answer) = answers.join_next().await {
        servers.extend(answer.ok().flatten());
    }
    servers
}

fn known<'a>(servers: &'a Servers, id: &str) -> Option<&'a Server> {
    let server = servers.get(id)?;
    (**server).as_ref()
}

fn name_of<'a>(server: Option<&'a Server>, id: &'a str) -> &'a str {
    server.map_or(id, |server| server.name.as_str())
}

/// The name and the color of a role on its server; its identifier for a name
/// when the server no longer has it.
fn role_of(server: Option<&Server>, role_id: Option<&str>) -> (Option<String>, Option<String>) {
    let role = server.and_then(|server| {
        server
            .roles
            .iter()
            .find(|role| Some(role.id.as_str()) == role_id)
    });
    match role {
        Some(role) => (
            Some(role.name.clone()),
            Some(format!("#{:06x}", role.color)),
        ),
        None => (role_id.map(str::to_string), None),
    }
}
