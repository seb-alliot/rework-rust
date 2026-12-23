//! `GET /tutoring/candidates`: what "New tutoring" offers to choose from:
//! the staff, the poles, the grades and the sections a newcomer can be given.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{Doing, enter, is_in_charge, staff_line};
use crate::{
    common::response::Failure,
    entities::{
        dashboard_feature_config as section, guild, staff_hierarchy as pole, staff_member,
        staff_role as grade,
        testing_period::{self as period, TestingPeriodStatus},
    },
    guild::{access::InGuild, features, notifications::feature_settings::is_listed},
};

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let data_id = data_id.as_str();
    let guild_id = member.guild_id.as_str();
    let line = staff_line(db, data_id, &member.session.user_id).await?;
    if !is_in_charge(&member, line.is_some_and(|(_, is_tutor)| is_tutor)) {
        let why = t("api.tutoring_managers_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }

    // The sections are the server's own, and so are its tutorings; the staff
    // is shared inside a network.
    if let Some(server) = guild::Entity::find_by_id(guild_id).one(db).await? {
        features::of_server(db, &server).await?;
    }
    let (staff, in_tutoring, poles, grades, sections) = tokio::try_join!(
        staff_member::Entity::find()
            .filter(staff_member::Column::GuildId.eq(data_id))
            .order_by_asc(staff_member::Column::Username)
            .all(db),
        period::Entity::find()
            .select_only()
            .column(period::Column::StaffUserId)
            .filter(period::Column::GuildId.eq(guild_id))
            .filter(period::Column::Status.eq(TestingPeriodStatus::Ongoing))
            .into_tuple::<String>()
            .all(db),
        pole::Entity::find()
            .select_only()
            .columns([pole::Column::Id, pole::Column::Name])
            .filter(pole::Column::GuildId.eq(data_id))
            .order_by_asc(pole::Column::Name)
            .into_tuple::<(String, String)>()
            .all(db),
        grade::Entity::find()
            .select_only()
            .columns([grade::Column::Name, grade::Column::HierarchyId])
            .filter(grade::Column::GuildId.eq(data_id))
            .filter(grade::Column::Enabled.eq(true))
            .order_by_asc(grade::Column::Level)
            .order_by_asc(grade::Column::SortOrder)
            .into_tuple::<(String, Option<String>)>()
            .all(db),
        section::Entity::find()
            .select_only()
            .columns([section::Column::FeatureKey, section::Column::FeatureName])
            .filter(section::Column::GuildId.eq(guild_id))
            .order_by_asc(section::Column::CreatedAt)
            .into_tuple::<(String, String)>()
            .all(db),
    )?;

    let staff: Vec<Value> = staff
        .iter()
        .map(|member| {
            json!({
                "id": member.id,
                "userId": member.user_id,
                "username": member.username,
                "displayName": member.display_name,
                "avatarUrl": member.avatar_url,
                "grade": member.grade,
                "isTutor": member.is_tutor,
                "inTutoring": in_tutoring.contains(&member.id),
            })
        })
        .collect();
    let poles: Vec<Value> = poles
        .iter()
        .map(|(id, name)| json!({ "id": id, "name": name }))
        .collect();
    let grades: Vec<Value> = grades
        .iter()
        .map(|(name, pole_id)| json!({ "name": name, "hierarchyId": pole_id }))
        .collect();
    let sections: Vec<Value> = sections
        .iter()
        .filter(|(key, _)| is_listed(key))
        .map(|(key, name)| json!({ "key": key, "label": name }))
        .collect();
    let choices = json!({
        "members": staff,
        "hierarchies": poles,
        "grades": grades,
        "features": sections,
    });
    Ok(Json(choices).into_response())
}
