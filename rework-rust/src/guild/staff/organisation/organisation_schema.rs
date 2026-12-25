//! `GET /staff/hierarchies/schema`: the poles in use as the organisation chart
//! draws them, with their grades and members, and who leads the whole staff.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::grades_from_discord;
use crate::enter;
use base::common::web::response::Failure;
use entities_servers::guild;
use entities_team::{
    staff_hierarchy as pole, staff_member, staff_member_hierarchy_grade as pole_grade,
    staff_role as grade,
};
use guild_core::{access::InGuild, network::data_server};

/// What the chart shows of a member: their line, their account, their names
/// and their picture.
type Person = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedStaffMember<'a> {
    pub user_id: &'a str,
    pub username: Option<&'a str>,
    pub display_name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
    pub grade: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSuperior<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedHierarchy<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub level: i32,
    pub sort_order: i32,
    pub is_responsable: bool,
    pub discord_role_id: Option<&'a str>,
    pub color: Option<&'a str>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    grades_from_discord::follow(&engine, &member.guild_id, &data_id).await;

    let poles = pole::Entity::find()
        .filter(pole::Column::GuildId.eq(data_id.as_str()))
        .filter(pole::Column::Enabled.eq(true))
        .order_by_asc(pole::Column::SortOrder)
        .order_by_asc(pole::Column::CreatedAt)
        .all(db);
    let (chief, poles) = tokio::try_join!(staff_leader(db, &member.guild_id, &data_id), poles)?;
    let pole_ids: Vec<&str> = poles.iter().map(|pole| pole.id.as_str()).collect();
    if pole_ids.is_empty() {
        return Ok(Json(json!({ "chiefStaff": chief, "hierarchies": [] })).into_response());
    }

    let grades = grade::Entity::find()
        .filter(grade::Column::HierarchyId.is_in(pole_ids.iter().copied()))
        .filter(grade::Column::Enabled.eq(true))
        .order_by_asc(grade::Column::SortOrder)
        .order_by_asc(grade::Column::Level)
        .all(db);
    let places = pole_grade::Entity::find()
        .select_only()
        .columns([
            pole_grade::Column::HierarchyId,
            pole_grade::Column::StaffMemberId,
            pole_grade::Column::Grade,
        ])
        .filter(pole_grade::Column::HierarchyId.is_in(pole_ids.iter().copied()))
        .order_by_asc(pole_grade::Column::CreatedAt)
        .into_tuple::<(String, String, String)>()
        .all(db);
    let (grades, places) = tokio::try_join!(grades, places)?;
    let people = people(db, &places).await?;

    let hierarchies: Vec<Value> = poles
        .iter()
        .map(|pole| {
            let grades: Vec<_> = grades
                .iter()
                .filter(|grade| grade.hierarchy_id.as_deref() == Some(pole.id.as_str()))
                .map(|grade| ListedHierarchy {
                    id: &grade.id,
                    name: &grade.name,
                    level: grade.level,
                    sort_order: grade.sort_order,
                    is_responsable: grade.is_responsable,
                    discord_role_id: grade.discord_role_id.as_deref(),
                    color: grade.color.as_deref(),
                })
                .collect();
            let members: Vec<(&Person, &str)> = places
                .iter()
                .filter(|(pole_id, ..)| *pole_id == pole.id)
                .filter_map(|(_, line, grade)| Some((people.get(line)?, grade.as_str())))
                .collect();
            let leader = pole
                .responsable_user_id
                .as_ref()
                .filter(|id| !id.is_empty());
            let leader = leader.map(|leader| {
                let person = members.iter().find(|(person, _)| person.1 == *leader);
                let name = person.and_then(|(person, _)| person.3.as_ref().or(person.2.as_ref()));
                ShownSuperior {
                    user_id: leader,
                    name,
                }
            });
            let shown: Vec<_> = members
                .iter()
                .map(|(person, grade)| {
                    let (_, user_id, username, display_name, avatar_url) = person;
                    ListedStaffMember {
                        user_id,
                        username: username.as_deref(),
                        display_name: display_name.as_deref(),
                        avatar_url: avatar_url.as_deref(),
                        grade,
                    }
                })
                .collect();
            json!({
                "id": pole.id,
                "name": pole.name,
                "description": pole.description,
                "color": pole.color,
                "icon": pole.icon,
                "sortOrder": pole.sort_order,
                "parentHierarchyId": pole.parent_hierarchy_id,
                "responsable": leader,
                "roles": grades,
                "memberCount": shown.len(),
                "members": shown,
            })
        })
        .collect();
    Ok(Json(json!({ "chiefStaff": chief, "hierarchies": hierarchies })).into_response())
}

/// Who leads the whole staff, as the server's settings name them.
async fn staff_leader(db: &ADb, guild_id: &str, data_id: &str) -> Result<Value, DbErr> {
    let set = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::ChiefStaffRoleId,
            guild::Column::ChiefStaffUserId,
        ])
        .filter(guild::Column::Id.eq(guild_id))
        .into_tuple::<(Option<String>, Option<String>)>()
        .one(db)
        .await?;
    let Some((role_id, user_id)) = set else {
        return Ok(Value::Null);
    };
    let name = match user_id.as_deref().filter(|id| !id.is_empty()) {
        Some(user_id) => staff_member::Entity::find()
            .select_only()
            .columns([
                staff_member::Column::DisplayName,
                staff_member::Column::Username,
            ])
            .filter(staff_member::Column::GuildId.eq(data_id))
            .filter(staff_member::Column::UserId.eq(user_id))
            .order_by_asc(staff_member::Column::CreatedAt)
            .into_tuple::<(Option<String>, Option<String>)>()
            .one(db)
            .await?
            .and_then(|(shown, account)| shown.or(account)),
        None => None,
    };
    Ok(json!({ "userId": user_id, "roleId": role_id, "name": name }))
}

/// The members the `places` name, by their line in the staff.
async fn people(
    db: &ADb,
    places: &[(String, String, String)],
) -> Result<HashMap<String, Person>, DbErr> {
    let lines: HashSet<&str> = places.iter().map(|(_, line, _)| line.as_str()).collect();
    if lines.is_empty() {
        return Ok(HashMap::new());
    }
    let people: Vec<Person> = staff_member::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::UserId,
            staff_member::Column::Username,
            staff_member::Column::DisplayName,
            staff_member::Column::AvatarUrl,
        ])
        .filter(staff_member::Column::Id.is_in(lines))
        .into_tuple()
        .all(db)
        .await?;
    Ok(people
        .into_iter()
        .map(|person| (person.0.clone(), person))
        .collect())
}
