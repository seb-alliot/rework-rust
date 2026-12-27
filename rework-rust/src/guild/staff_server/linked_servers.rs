//! `GET /staff-server`: the servers linked with this one, as a community's or
//! as its staff's, with the roles that stand for each other.
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{
    STAFF_SERVER,
    shown_link::{ShownHierarchy, ShownLink, ShownMapping},
};
use base_discord::server_content::server::{self, Server};
use base_discord_people::identities::icon_of;
use base_web::response::Failure;
use entities_team::{
    staff_hierarchy as hierarchy, staff_role as grade, staff_server_link as link,
    staff_server_link::Column, staff_server_role_mapping as mapping,
};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};
use guild_staff::organisation::roles::ShownGrade;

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
    let mut mappings_by_link: HashMap<&str, Vec<_>> = HashMap::new();
    for (mapping, grade) in &mappings {
        let of_link = mappings_by_link.entry(&mapping.link_id).or_default();
        of_link.push((mapping, grade.as_ref()));
    }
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
            let hierarchy = link.hierarchy_id.as_ref();
            LinkInFull {
                link: link.into(),
                hierarchy: hierarchy
                    .and_then(|id| hierarchies.get(id))
                    .map(ShownHierarchy::from),
                is_main,
                other_guild_id: other_id,
                other_guild_name: name_of(other, other_id),
                other_guild_icon: other.and_then(|other| icon_of(other, ICON_SIZE)),
                main_guild_name: name_of(main, &link.main_guild_id),
                staff_guild_name: name_of(staff, &link.staff_guild_id),
                role_mappings: mappings_by_link
                    .get(link.id.as_str())
                    .into_iter()
                    .flatten()
                    .map(|(mapping, grade)| MappingInFull::of(mapping, *grade, main, staff))
                    .collect(),
            }
        })
        .collect();
    Ok(Json(links).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LinkInFull<'a> {
    #[serde(flatten)]
    link: ShownLink<'a>,
    hierarchy: Option<ShownHierarchy<'a>>,
    is_main: bool,
    other_guild_id: &'a str,
    other_guild_name: &'a str,
    other_guild_icon: Option<String>,
    main_guild_name: &'a str,
    staff_guild_name: &'a str,
    role_mappings: Vec<MappingInFull<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MappingInFull<'a> {
    #[serde(flatten)]
    mapping: ShownMapping<'a>,
    staff_role: Option<ShownGrade<'a>>,
    main_role_name: Option<&'a str>,
    main_role_color: Option<String>,
    staff_role_name: Option<&'a str>,
    staff_role_color: Option<String>,
}

impl<'a> MappingInFull<'a> {
    fn of(
        mapping: &'a mapping::Model,
        grade: Option<&'a grade::Model>,
        main: Option<&'a Server>,
        staff: Option<&'a Server>,
    ) -> Self {
        let (main_role_name, main_role_color) =
            role_of(main, mapping.main_discord_role_id.as_deref());
        let (staff_role_name, staff_role_color) =
            role_of(staff, mapping.staff_discord_role_id.as_deref());
        Self {
            mapping: mapping.into(),
            staff_role: grade.map(ShownGrade::from),
            main_role_name,
            main_role_color,
            staff_role_name,
            staff_role_color,
        }
    }
}

/// The role mappings of the links, each with its grade.
async fn mappings_of(
    db: &ADb,
    links: &[link::Model],
) -> Result<Vec<(mapping::Model, Option<grade::Model>)>, DbErr> {
    mapping::Entity::find()
        .filter(mapping::Column::LinkId.is_in(links.iter().map(|link| link.id.as_str())))
        .order_by_asc(mapping::Column::Id)
        .find_also_related(grade::Entity)
        .all(db)
        .await
}

/// The hierarchies the links are about, by identifier.
async fn hierarchies_of(
    db: &ADb,
    links: &[link::Model],
) -> Result<HashMap<String, hierarchy::Model>, DbErr> {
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
        .into_iter()
        .map(|hierarchy| (hierarchy.id.clone(), hierarchy))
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
fn role_of<'a>(
    server: Option<&'a Server>,
    role_id: Option<&'a str>,
) -> (Option<&'a str>, Option<String>) {
    let role = server.and_then(|server| {
        server
            .roles
            .iter()
            .find(|role| Some(role.id.as_str()) == role_id)
    });
    match role {
        Some(role) => (
            Some(role.name.as_str()),
            Some(format!("#{:06x}", role.color)),
        ),
        None => (role_id, None),
    }
}
