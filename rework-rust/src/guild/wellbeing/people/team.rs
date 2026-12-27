//! Who is in the cell, and how much each one follows.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{
    axum::{body::Body, http},
    prelude::*,
    utils::aliases::ADb,
};

use crate::{CLOSED, Cell, listed};
use base_bot::relay::forward_to_bot;
use base_cache::wellbeing_team;
use base_discord::server_content::server;
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_support::{wellbeing_case as case, wellbeing_config as config};
use guild_core::access::InGuild;

/// Past this many members, reading them all here is slow: the bot answers.
const MOST_MEMBERS: i64 = 5_000;
/// Past this many cases, someone has too much to do.
const TOO_MANY_CASES: i64 = 8;
/// The size asked for a picture nobody sees here.
const PICTURE: u16 = 64;

/// Who is in a cell, with their name when it came along.
pub type Members = Vec<(String, Option<String>)>;

/// The members of the cell: those the owner named, then those whose role is in
/// it, with their name when it came along. `None` when the bot must answer: a
/// role would mean reading too many members, or Discord doesn't give them.
pub async fn members(cell: &Cell) -> Option<Members> {
    match &cell.config {
        Some(config) => members_of(config).await,
        None => Some(Vec::new()),
    }
}

/// The same for the cell of any server, set as `config` says.
pub async fn members_of(config: &config::Model) -> Option<Members> {
    let named = listed(&config.team_user_ids);
    let roles = listed(&config.team_role_ids);
    let mut members = Members::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    for id in named {
        if !places.contains_key(id.as_str()) {
            places.insert(id, members.len());
            members.push((id.clone(), None));
        }
    }
    if roles.is_empty() {
        return Some(members);
    }
    let server = server::server(&config.guild_id).await.ok()?;
    let count = (*server).as_ref()?.member_count?;
    if count > MOST_MEMBERS {
        return None;
    }
    let holders = wellbeing_team::role_holders(&config.guild_id, roles)
        .await
        .ok()?;
    for (id, name) in holders.iter() {
        match places.get(id.as_str()) {
            Some(place) => members[*place].1 = Some(name.clone()),
            None => {
                places.insert(id, members.len());
                members.push((id.clone(), Some(name.clone())));
            }
        }
    }
    Some(members)
}

#[derive(Serialize)]
pub struct MembersAnswer<'a> {
    pub members: Vec<ListedTeamMember<'a>>,
}

#[derive(Serialize)]
pub struct ListedTeamMember<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

/// `GET /wellbeing/team`: the names the page offers.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let Some(members) = members(&cell).await else {
        return Ok(forward_to_bot(request).await);
    };
    let unnamed: Vec<&str> = members
        .iter()
        .filter(|(_, name)| name.is_none())
        .map(|(id, _)| id.as_str())
        .collect();
    let names = identities::of_members(db, cell.guild_id(), &unnamed, PICTURE).await?;
    let members: Vec<_> = members
        .iter()
        .map(|(id, name)| {
            let known = || names.get(id).map(|who| who.name.as_str());
            ListedTeamMember {
                id,
                name: name.as_deref().or_else(known).unwrap_or(id),
            }
        })
        .collect();
    Ok(Json(MembersAnswer { members }).into_response())
}

/// The open cases someone follows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Load<'a> {
    user_id: &'a str,
    active: i64,
    critical: i64,
    overloaded: bool,
}

/// What each one follows, the busiest first: the members of the cell, those
/// without a case included, and those who left it with some. `cases` gives who
/// follows each open case, and whether it is critical.
pub fn load<'a>(
    members: &'a [(String, Option<String>)],
    cases: impl IntoIterator<Item = (&'a str, bool)>,
) -> Vec<Load<'a>> {
    let free = |id: &'a str| Load {
        user_id: id,
        active: 0,
        critical: 0,
        overloaded: false,
    };
    let mut loads: Vec<Load> = members.iter().map(|(id, _)| free(id)).collect();
    let places = members.iter().enumerate();
    let mut places: HashMap<&str, usize> = places
        .map(|(place, (id, _))| (id.as_str(), place))
        .collect();
    for (id, is_critical) in cases {
        let place = *places.entry(id).or_insert_with(|| {
            loads.push(free(id));
            loads.len() - 1
        });
        let load = &mut loads[place];
        load.active += 1;
        load.critical += i64::from(is_critical);
        load.overloaded = load.active >= TOO_MANY_CASES;
    }
    loads.sort_by_key(|load| (-load.active, -load.critical));
    loads
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    subject_user_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserIdAnswer<'a> {
    pub user_id: Option<&'a str>,
}

/// `GET /wellbeing/assignee-suggestion`: who could follow a new case, the one
/// with the least to do, never the person it is about.
pub async fn suggest(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(about): Query<About>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter(db, member).await?;
    if !cell.is_in_team {
        return Ok(Json(json!({ "userId": null })).into_response());
    }
    let (members, followed) = tokio::join!(members(&cell), followed(db, cell.guild_id()));
    let Some(members) = members else {
        return Ok(forward_to_bot(request).await);
    };
    let followed = followed?;
    let cases = followed
        .iter()
        .map(|(id, severity)| (id.as_str(), severity == "CRITICAL"));
    let mut loads = load(&members, cases);
    loads.sort_by_key(|load| (load.active, load.critical));
    let subject = about.subject_user_id.filter(|id| is_discord_id(id));
    let chosen = loads
        .iter()
        .find(|load| !load.overloaded && Some(load.user_id) != subject.as_deref());
    Ok(Json(UserIdAnswer {
        user_id: chosen.map(|load| load.user_id),
    })
    .into_response())
}

/// Who follows each open case of the server, and how severe it is.
async fn followed(db: &ADb, guild_id: &str) -> Result<Vec<(String, String)>, DbErr> {
    case::Entity::find()
        .select_only()
        .columns([case::Column::AssigneeId, case::Column::Severity])
        .filter(case::Column::GuildId.eq(guild_id))
        .filter(case::Column::DeletedAt.is_null())
        .filter(case::Column::Status.ne(CLOSED))
        .filter(case::Column::AssigneeId.is_not_null())
        .filter(case::Column::AssigneeId.ne(""))
        .into_tuple()
        .all(db)
        .await
}
