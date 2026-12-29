//! Who is in a pole: `/staff/members/{user_id}/hierarchy-grade`, and the holders of a
//! Discord role brought in at once.
// Bot: staffManagementService.ts, `addMemberToHierarchy`, `removeMemberFromHierarchy`
// and `importRoleMembers`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{PoleInPath, bad_request, pole_roles};
use crate::{
    enter,
    organisation::poles::{PlaceInPole, ShownPole},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::server_content::server;
use base_discord_people::identities::avatar_of;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_team::{
    staff_hierarchy as pole, staff_member, staff_member_hierarchy_grade as pole_grade,
    staff_role as grade,
};
use guild_core::access::InGuild;
use guild_staff_file::{Arrival, Known, Team, bring_in, follow_grade_aside, write_pole_grade};

const AVATAR_SIZE: u16 = 256;

#[derive(Deserialize)]
pub struct MemberInPath {
    pub user_id: String,
}

#[derive(Deserialize)]
pub struct PlaceInPath {
    pub user_id: String,
    pub pole_id: String,
}

/// What the bot answers here to what it doesn't find: an error of its own.
fn stopped(why: &str) -> Failure {
    Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &t(why))
}

/// The line of the member and their main grade.
async fn line_of(team: &Team, user_id: &str) -> Result<(String, String), Failure> {
    search!(staff_member::Entity => GuildId eq team.data_id.as_str(), UserId eq user_id)
        .into_select()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::Grade])
        .into_tuple::<(String, String)>()
        .one(team.db())
        .await?
        .ok_or_else(|| stopped("api.staff_member_not_found"))
}

async fn pole_of_server(team: &Team, pole_id: &str) -> Result<pole::Model, Failure> {
    search!(pole::Entity => Id eq pole_id, GuildId eq team.data_id.as_str())
        .first(team.db())
        .await?
        .ok_or_else(|| stopped("api.staff_pole_not_found"))
}

#[derive(Serialize)]
struct PlaceOnPole<'a> {
    #[serde(flatten)]
    place: PlaceInPole<'a>,
    hierarchy: ShownPole<'a>,
}

/// `POST /staff/members/{user_id}/hierarchy-grade`: `{ hierarchyId?, grade? }`. What is
/// left out comes from the pole they are in already, then from their Discord roles.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let team = Team::of(&engine, &member.guild_id).await;
    let (line, main_grade) = line_of(&team, &user_id).await?;

    let asked = |name: &str| Some(text(sent.get(name))).filter(|sent| !sent.is_empty());
    let asked = Place {
        pole_id: asked("hierarchyId").map(str::to_string),
        grade: asked("grade").map(str::to_string),
    };
    let place = completed(&team, &line, &user_id, asked).await?;
    let Place {
        pole_id: Some(pole_id),
        grade: Some(grade),
    } = place
    else {
        return Err(bad_request("api.staff_pole_not_detected"));
    };
    let pole = pole_of_server(&team, &pole_id).await?;
    let place = write_pole_grade(&team, (&line, &user_id), &pole_id, &grade).await?;
    follow_grade_aside(&team, &user_id, &main_grade, Some(&pole_id));

    forget_server_at_once(&engine, &member.guild_id).await;
    let grade = PlaceOnPole {
        place: PlaceInPole::from(&place),
        hierarchy: ShownPole::from(&pole),
    };
    Ok(Json(json!({ "ok": true, "grade": grade })).into_response())
}

/// A pole and the grade held in it, as far as they are known.
struct Place {
    pole_id: Option<String>,
    grade: Option<String>,
}

async fn completed(
    team: &Team,
    line: &str,
    user_id: &str,
    mut place: Place,
) -> Result<Place, Failure> {
    let db = team.db();
    if place.pole_id.is_none() {
        // The first pole they entered, one that is on if there is any.
        let held: Vec<(String, String, bool)> = pole_grade::Entity::find()
            .select_only()
            .columns([pole_grade::Column::HierarchyId, pole_grade::Column::Grade])
            .column(pole::Column::Enabled)
            .inner_join(pole::Entity)
            .filter(pole_grade::Column::StaffMemberId.eq(line))
            .order_by_asc(pole_grade::Column::JoinedAt)
            .into_tuple()
            .all(db)
            .await?;
        let held = held.iter().find(|(_, _, is_on)| *is_on).or(held.first());
        if let Some((pole_id, grade, _)) = held {
            place.pole_id = Some(pole_id.clone());
            place.grade.get_or_insert_with(|| grade.clone());
        }
    }
    if let Some(pole_id) = &place.pole_id
        && place.grade.is_none()
    {
        // Refused before the lowest grade of a pole of another server is read.
        pole_of_server(team, pole_id).await?;
        place.grade = search!(grade::Entity =>
            GuildId eq team.data_id.as_str(), HierarchyId eq pole_id.as_str(), Enabled eq true,
            asc Level, asc SortOrder, asc CreatedAt)
        .into_select()
        .select_only()
        .column(grade::Column::Name)
        .into_tuple::<String>()
        .one(db)
        .await?;
    }
    if place.pole_id.is_none() || place.grade.is_none() {
        let found = from_discord(team, user_id).await?;
        if let Some((pole_id, grade)) = found {
            place.pole_id = place.pole_id.or(pole_id);
            place.grade.get_or_insert(grade);
        }
    }
    Ok(place)
}

/// The highest grade the member's Discord roles stand for, with its pole.
async fn from_discord(
    team: &Team,
    user_id: &str,
) -> Result<Option<(Option<String>, String)>, Failure> {
    let member = match server::ask_member(&team.guild_id, user_id).await {
        Ok(Some(member)) => member,
        Ok(None) => return Ok(None),
        Err(error) => {
            tracing::warn!(%error, "rôles du membre illisibles");
            return Ok(None);
        }
    };
    let grades: Vec<(Option<String>, String, Option<String>)> = search!(grade::Entity =>
        GuildId eq team.data_id.as_str(), Enabled eq true, DiscordRoleId not_null,
        desc Level, asc SortOrder, asc CreatedAt)
    .into_select()
    .select_only()
    .columns([
        grade::Column::HierarchyId,
        grade::Column::Name,
        grade::Column::DiscordRoleId,
    ])
    .into_tuple()
    .all(team.db())
    .await?;
    let held = grades.into_iter().find(|(_, _, role)| {
        role.as_deref()
            .is_some_and(|role| !role.is_empty() && member.has_role(role))
    });
    Ok(held.map(|(pole_id, name, _)| (pole_id, name)))
}

/// `DELETE /staff/members/{user_id}/hierarchy-grade/{pole_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PlaceInPath { user_id, pole_id }): Path<PlaceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let team = Team::of(&engine, &member.guild_id).await;
    let (line, main_grade) = line_of(&team, &user_id).await?;

    pole_grade::Entity::delete_many()
        .filter(pole_grade::Column::StaffMemberId.eq(line))
        .filter(pole_grade::Column::HierarchyId.eq(pole_id))
        .exec(db)
        .await?;
    follow_grade_aside(&team, &user_id, &main_grade, None);
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /staff/hierarchies/{pole_id}/import-roles`: `{ discordRoleId, grade }`. Every
/// holder of the role enters the pole with this grade, and the staff if they weren't in
/// it.
pub async fn import(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PoleInPath { pole_id }): Path<PoleInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let team = Team::of(&engine, &member.guild_id).await;
    let sent_text = |name: &str| {
        let sent = sent.get(name).and_then(Value::as_str);
        sent.filter(|sent| !sent.is_empty())
    };
    let (Some(role_id), Some(grade)) = (sent_text("discordRoleId"), sent_text("grade")) else {
        return Err(bad_request("api.staff_import_incomplete"));
    };
    let pole = pole_of_server(&team, &pole_id).await?;
    let guild_id = member.guild_id.as_str();
    let server = server::server(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Err(stopped("api.discord_server_not_found"));
    };
    let members = server::ask_members(guild_id).await.map_err(|error| {
        tracing::warn!(%error, guild_id, "membres du serveur illisibles");
        stopped("api.staff_import_members_unreadable")
    })?;

    let holders: Vec<_> = members
        .iter()
        .filter(|member| member.has_role(role_id))
        .collect();
    let arrivals: Vec<Arrival> = holders
        .iter()
        .map(|member| Arrival {
            user_id: member.id().to_string(),
            known: Known {
                tag: None,
                username: Some(member.user.username.clone()),
                display_name: Some(member.shown_name().to_string()),
                avatar_url: avatar_of(guild_id, member, AVATAR_SIZE),
            },
        })
        .collect();
    let lines = bring_in(&team, &pole_id, grade, &arrivals).await?;

    let role = pole.pole_role_id.as_deref();
    if let Some(role) = role.filter(|role| pole.enabled && pole_roles::is_harmless(server, role)) {
        let lacking: HashSet<&str> = holders
            .iter()
            .filter(|member| !member.has_role(role))
            .map(|member| member.id())
            .collect();
        let given = lines
            .into_iter()
            .filter(|line| line.suspended_at.is_none())
            .filter(|line| lacking.contains(line.user_id.as_str()))
            .map(|line| line.user_id)
            .collect();
        pole_roles::give_aside(&team, role.to_string(), given);
    }
    forget_server_at_once(&engine, guild_id).await;
    let count = arrivals.len();
    let answer = json!({ "imported": count, "skipped": 0, "total": count, "errors": [] });
    Ok(Json(answer).into_response())
}
