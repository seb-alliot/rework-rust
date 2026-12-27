//! `GET /tutoring/candidates`: what "New tutoring" offers to choose from:
//! the staff, the poles, the grades and the sections a newcomer can be given.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t};
use sea_orm::DerivePartialModel;

use super::{Doing, enter, is_in_charge, staff_line};
use base_web::response::Failure;
use entities_settings::dashboard_feature_config as section;
use entities_team::{
    staff_hierarchy as pole, staff_member, staff_role as grade, testing_period as period,
    testing_period::TestingPeriodStatus,
};
use guild_core::{access::InGuild, notifications::feature_settings::is_listed};

#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff_member::Entity")]
struct StaffLine {
    id: String,
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    grade: String,
    is_tutor: bool,
}

#[derive(Serialize)]
pub struct ShownCandidates<'a> {
    pub members: Vec<ListedStaff<'a>>,
    pub hierarchies: Vec<ListedPole<'a>>,
    pub grades: Vec<ListedGrade<'a>>,
    pub features: Vec<ListedSection<'a>>,
}

#[derive(Serialize)]
pub struct ListedSection<'a> {
    pub key: &'a str,
    pub label: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedGrade<'a> {
    pub name: &'a str,
    pub hierarchy_id: Option<&'a str>,
}

#[derive(Serialize)]
pub struct ListedPole<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedStaff<'a> {
    pub id: &'a str,
    pub user_id: &'a str,
    pub username: Option<&'a str>,
    pub display_name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
    pub grade: &'a str,
    pub is_tutor: bool,
    pub in_tutoring: bool,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let data_id = data_id.as_str();
    let guild_id = member.guild_id.as_str();
    let is_tutor = if member.access.can_manage_settings() {
        false
    } else {
        let line = staff_line(db, data_id, &member.session.user_id).await?;
        line.is_some_and(|(_, is_tutor)| is_tutor)
    };
    if !is_in_charge(&member, is_tutor) {
        let why = t("api.tutoring_managers_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }

    // The sections are the server's own, and so are its tutorings; the staff
    // is shared inside a network. `enter` added the sections the server missed.
    let (staff, in_tutoring, poles, grades, sections) = tokio::try_join!(
        staff_member::Entity::find()
            .filter(staff_member::Column::GuildId.eq(data_id))
            .order_by_asc(staff_member::Column::Username)
            .into_partial_model::<StaffLine>()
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

    let in_tutoring: HashSet<String> = in_tutoring.into_iter().collect();
    let staff: Vec<_> = staff
        .iter()
        .map(|member| ListedStaff {
            id: &member.id,
            user_id: &member.user_id,
            username: member.username.as_deref(),
            display_name: member.display_name.as_deref(),
            avatar_url: member.avatar_url.as_deref(),
            grade: &member.grade,
            is_tutor: member.is_tutor,
            in_tutoring: in_tutoring.contains(&member.id),
        })
        .collect();
    let poles: Vec<_> = poles
        .iter()
        .map(|(id, name)| ListedPole { id, name })
        .collect();
    let grades: Vec<_> = grades
        .iter()
        .map(|(name, pole_id)| ListedGrade {
            name,
            hierarchy_id: pole_id.as_deref(),
        })
        .collect();
    let sections: Vec<_> = sections
        .iter()
        .filter(|(key, _)| is_listed(key))
        .map(|(key, name)| ListedSection { key, label: name })
        .collect();
    let choices = ShownCandidates {
        members: staff,
        hierarchies: poles,
        grades,
        features: sections,
    };
    Ok(Json(choices).into_response())
}
