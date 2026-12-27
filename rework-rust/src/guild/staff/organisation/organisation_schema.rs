//! `GET /staff/hierarchies/schema`: the poles in use as the organisation chart
//! draws them, with their grades and members, and who leads the whole staff.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::grades_from_discord;
use crate::enter;
use base_web::response::Failure;
use entities_servers::guild;
use entities_team::{
    staff_hierarchy as pole, staff_member, staff_member_hierarchy_grade as pole_grade,
    staff_role as grade,
};
use guild_core::{access::InGuild, network::data_server};
use guild_tutoring::by_owner;

/// What the chart shows of a member: their line, their account, their names
/// and their picture.
type Person = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// What the chart shows of a pole.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "pole::Entity")]
struct Pole {
    id: String,
    name: String,
    description: Option<String>,
    color: Option<String>,
    icon: Option<String>,
    sort_order: i32,
    parent_hierarchy_id: Option<String>,
    responsable_user_id: Option<String>,
}

/// What the chart shows of a grade.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "grade::Entity")]
struct Grade {
    id: String,
    hierarchy_id: Option<String>,
    name: String,
    level: i32,
    sort_order: i32,
    is_responsable: bool,
    discord_role_id: Option<String>,
    color: Option<String>,
}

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
    pub name: Option<&'a str>,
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaAnswer<'a> {
    pub chief_staff: Option<StaffLeader>,
    pub hierarchies: Vec<ShownPole<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffLeader {
    pub user_id: Option<String>,
    pub role_id: Option<String>,
    pub name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPole<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub color: Option<&'a str>,
    pub icon: Option<&'a str>,
    pub sort_order: i32,
    pub parent_hierarchy_id: Option<&'a str>,
    pub responsable: Option<ShownSuperior<'a>>,
    pub roles: Vec<ListedHierarchy<'a>>,
    pub member_count: usize,
    pub members: Vec<ListedStaffMember<'a>>,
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
        .into_partial_model::<Pole>()
        .all(db);
    let (chief, poles) = tokio::try_join!(staff_leader(db, &member.guild_id, &data_id), poles)?;
    let pole_ids: Vec<&str> = poles.iter().map(|pole| pole.id.as_str()).collect();
    if pole_ids.is_empty() {
        return Ok(Json(SchemaAnswer {
            chief_staff: chief,
            hierarchies: Vec::new(),
        })
        .into_response());
    }

    let grades = grade::Entity::find()
        .filter(grade::Column::HierarchyId.is_in(pole_ids.iter().copied()))
        .filter(grade::Column::Enabled.eq(true))
        .order_by_asc(grade::Column::SortOrder)
        .order_by_asc(grade::Column::Level)
        .into_partial_model::<Grade>()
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

    let mut grades: HashMap<&str, Vec<ListedHierarchy>> = in_poles(&grades);
    let mut places = by_owner(&places, |(pole_id, ..)| pole_id);
    let hierarchies = poles
        .iter()
        .map(|pole| {
            let members: Vec<(&Person, &str)> = places
                .remove(pole.id.as_str())
                .unwrap_or_default()
                .into_iter()
                .filter_map(|(_, line, grade)| Some((people.get(line)?, grade.as_str())))
                .collect();
            let grades = grades.remove(pole.id.as_str()).unwrap_or_default();
            shown(pole, grades, &members)
        })
        .collect();
    Ok(Json(SchemaAnswer {
        chief_staff: chief,
        hierarchies,
    })
    .into_response())
}

/// The grades of each pole, in their order.
fn in_poles(grades: &[Grade]) -> HashMap<&str, Vec<ListedHierarchy<'_>>> {
    let mut of_poles: HashMap<&str, Vec<ListedHierarchy>> = HashMap::new();
    for grade in grades {
        let Some(pole_id) = grade.hierarchy_id.as_deref() else {
            continue;
        };
        of_poles.entry(pole_id).or_default().push(ListedHierarchy {
            id: &grade.id,
            name: &grade.name,
            level: grade.level,
            sort_order: grade.sort_order,
            is_responsable: grade.is_responsable,
            discord_role_id: grade.discord_role_id.as_deref(),
            color: grade.color.as_deref(),
        });
    }
    of_poles
}

fn shown<'a>(
    pole: &'a Pole,
    grades: Vec<ListedHierarchy<'a>>,
    members: &[(&'a Person, &'a str)],
) -> ShownPole<'a> {
    let leader = pole.responsable_user_id.as_deref();
    let leader = leader.filter(|id| !id.is_empty()).map(|leader| {
        let person = members.iter().find(|(person, _)| person.1 == leader);
        ShownSuperior {
            user_id: leader,
            name: person.and_then(|(person, _)| person.3.as_deref().or(person.2.as_deref())),
        }
    });
    let members: Vec<_> = members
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
    ShownPole {
        id: &pole.id,
        name: &pole.name,
        description: pole.description.as_deref(),
        color: pole.color.as_deref(),
        icon: pole.icon.as_deref(),
        sort_order: pole.sort_order,
        parent_hierarchy_id: pole.parent_hierarchy_id.as_deref(),
        responsable: leader,
        roles: grades,
        member_count: members.len(),
        members,
    }
}

/// Who leads the whole staff, as the server's settings name them.
async fn staff_leader(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
) -> Result<Option<StaffLeader>, DbErr> {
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
        return Ok(None);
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
    Ok(Some(StaffLeader {
        user_id,
        role_id,
        name,
    }))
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
