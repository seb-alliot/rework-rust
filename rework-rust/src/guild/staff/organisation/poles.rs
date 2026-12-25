//! `GET /staff/hierarchies`: the poles of the staff, each with its grades
//! and its members.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::roles;
use crate::enter;
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_team::{
    staff_hierarchy::{Column, Entity, Model},
    staff_member, staff_member_hierarchy_grade as pole_grade, staff_role,
};
use guild_core::{access::InGuild, network::data_server};

pub(crate) fn pole_as_json(pole: &Model) -> Value {
    json!({
        "id": pole.id,
        "guildId": pole.guild_id,
        "name": pole.name,
        "description": pole.description,
        "color": pole.color,
        "icon": pole.icon,
        "sortOrder": pole.sort_order,
        "parentHierarchyId": pole.parent_hierarchy_id,
        "responsableUserId": pole.responsable_user_id,
        "discordRoleId": pole.discord_role_id,
        "poleRoleId": pole.pole_role_id,
        "separatorRoleId": pole.separator_role_id,
        "separatorStyle": pole.separator_style,
        "isStaff": pole.is_staff,
        "enabled": pole.enabled,
        "createdAt": iso_date(&pole.created_at),
        "updatedAt": iso_date(&pole.updated_at),
    })
}

/// What a pole shows of one of its members.
type MemberCard = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
);

fn member_card(member: &MemberCard) -> Value {
    let (id, user_id, username, display_name, avatar_url, grade) = member;
    json!({
        "id": id,
        "userId": user_id,
        "username": username,
        "displayName": display_name,
        "avatarUrl": avatar_url,
        "grade": grade,
    })
}

#[derive(Serialize)]
pub struct HierarchiesAnswer {
    pub hierarchies: Vec<Value>,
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
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::UserId,
            staff_member::Column::Username,
            staff_member::Column::DisplayName,
            staff_member::Column::AvatarUrl,
            staff_member::Column::Grade,
        ])
        .filter(staff_member::Column::Id.is_in(member_ids))
        .into_tuple()
        .all(db)
        .await?;
    let members: HashMap<&str, Value> = members
        .iter()
        .map(|member| (member.0.as_str(), member_card(member)))
        .collect();

    let hierarchies: Vec<Value> = poles
        .iter()
        .map(|pole| {
            let grades: Vec<_> = grades
                .iter()
                .filter(|grade| grade.hierarchy_id.as_deref() == Some(pole.id.as_str()))
                .map(roles::role_as_json)
                .collect();
            let places: Vec<_> = places
                .iter()
                .filter(|place| place.hierarchy_id == pole.id)
                .map(|place| {
                    json!({
                        "id": place.id,
                        "staffMemberId": place.staff_member_id,
                        "hierarchyId": place.hierarchy_id,
                        "grade": place.grade,
                        "joinedAt": iso_date(&place.joined_at),
                        "createdAt": iso_date(&place.created_at),
                        "updatedAt": iso_date(&place.updated_at),
                        "staffMember": members.get(place.staff_member_id.as_str()),
                    })
                })
                .collect();
            let mut pole = pole_as_json(pole);
            pole["roles"] = grades.into();
            pole["memberGrades"] = places.into();
            pole
        })
        .collect();
    Ok(Json(HierarchiesAnswer { hierarchies }).into_response())
}
