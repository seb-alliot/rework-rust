//! `GET /staff/hierarchies`: the poles of the staff, each with its grades
//! and its members.
use runique::prelude::Serialize;
use runique::prelude::*;
use sea_orm::DerivePartialModel;

use super::roles::ShownGrade;
use crate::enter;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::{
    staff_hierarchy::{Column, Entity, Model},
    staff_member, staff_member_hierarchy_grade as pole_grade, staff_role,
};
use guild_core::{access::InGuild, network::data_server};
use guild_tutoring::by_owner;

/// A pole, without its grades and its members.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPole<'a> {
    id: &'a str,
    guild_id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    color: Option<&'a str>,
    icon: Option<&'a str>,
    sort_order: i32,
    parent_hierarchy_id: Option<&'a str>,
    responsable_user_id: Option<&'a str>,
    discord_role_id: Option<&'a str>,
    pole_role_id: Option<&'a str>,
    separator_role_id: Option<&'a str>,
    separator_style: Option<&'a str>,
    is_staff: bool,
    enabled: bool,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownPole<'a> {
    fn from(pole: &'a Model) -> Self {
        Self {
            id: &pole.id,
            guild_id: &pole.guild_id,
            name: &pole.name,
            description: pole.description.as_deref(),
            color: pole.color.as_deref(),
            icon: pole.icon.as_deref(),
            sort_order: pole.sort_order,
            parent_hierarchy_id: pole.parent_hierarchy_id.as_deref(),
            responsable_user_id: pole.responsable_user_id.as_deref(),
            discord_role_id: pole.discord_role_id.as_deref(),
            pole_role_id: pole.pole_role_id.as_deref(),
            separator_role_id: pole.separator_role_id.as_deref(),
            separator_style: pole.separator_style.as_deref(),
            is_staff: pole.is_staff,
            enabled: pole.enabled,
            created_at: IsoDate(pole.created_at),
            updated_at: IsoDate(pole.updated_at),
        }
    }
}

/// The grade of a member in a pole.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceInPole<'a> {
    id: &'a str,
    staff_member_id: &'a str,
    hierarchy_id: &'a str,
    grade: &'a str,
    joined_at: IsoDate,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a pole_grade::Model> for PlaceInPole<'a> {
    fn from(place: &'a pole_grade::Model) -> Self {
        Self {
            id: &place.id,
            staff_member_id: &place.staff_member_id,
            hierarchy_id: &place.hierarchy_id,
            grade: &place.grade,
            joined_at: IsoDate(place.joined_at),
            created_at: IsoDate(place.created_at),
            updated_at: IsoDate(place.updated_at),
        }
    }
}

/// What a pole shows of one of its members.
#[derive(DerivePartialModel, Serialize)]
#[sea_orm(entity = "staff_member::Entity")]
#[serde(rename_all = "camelCase")]
struct MemberCard {
    id: String,
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    grade: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MemberOfPole<'a> {
    #[serde(flatten)]
    place: PlaceInPole<'a>,
    staff_member: Option<&'a MemberCard>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoleInFull<'a> {
    #[serde(flatten)]
    pole: ShownPole<'a>,
    roles: Vec<ShownGrade<'a>>,
    member_grades: Vec<MemberOfPole<'a>>,
}

#[derive(Serialize)]
pub struct HierarchiesAnswer<'a> {
    pub hierarchies: Vec<PoleInFull<'a>>,
}

/// `GET /staff/hierarchies`, in the order the server gave them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let poles = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;
    let pole_ids: Vec<&str> = poles.iter().map(|pole| pole.id.as_str()).collect();

    let grades = staff_role::Entity::find()
        .filter(staff_role::Column::HierarchyId.is_in(pole_ids.iter().copied()))
        .filter(staff_role::Column::Enabled.eq(true))
        .order_by_desc(staff_role::Column::Level)
        .order_by_asc(staff_role::Column::SortOrder)
        .all(db);
    let places = pole_grade::Entity::find()
        .filter(pole_grade::Column::HierarchyId.is_in(pole_ids.iter().copied()))
        .order_by_asc(pole_grade::Column::CreatedAt)
        .all(db);
    let (grades, places) = tokio::try_join!(grades, places)?;

    let member_ids: HashSet<&str> = places
        .iter()
        .map(|place| place.staff_member_id.as_str())
        .collect();
    let members: Vec<MemberCard> = staff_member::Entity::find()
        .filter(staff_member::Column::Id.is_in(member_ids))
        .into_partial_model()
        .all(db)
        .await?;
    let members: HashMap<&str, &MemberCard> = members
        .iter()
        .map(|member| (member.id.as_str(), member))
        .collect();

    let mut grades = by_owner(&grades, |grade| grade.hierarchy_id.as_deref().unwrap_or(""));
    let mut places = by_owner(&places, |place| &place.hierarchy_id);
    let hierarchies = poles
        .iter()
        .map(|pole| {
            let id = pole.id.as_str();
            let grades = grades.remove(id).unwrap_or_default();
            let places = places.remove(id).unwrap_or_default();
            PoleInFull {
                pole: pole.into(),
                roles: grades.into_iter().map(ShownGrade::from).collect(),
                member_grades: places
                    .into_iter()
                    .map(|place| MemberOfPole {
                        place: place.into(),
                        staff_member: members.get(place.staff_member_id.as_str()).copied(),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Json(HierarchiesAnswer { hierarchies }).into_response())
}
