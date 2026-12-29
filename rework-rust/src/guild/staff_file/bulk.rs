//! Putting many people in a pole at once: the holders of a Discord role.
// Bot: staffManagementService.ts, the writes of `importRoleMembers`.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;
use sea_query::OnConflict;

use super::{
    Team,
    grade_history::{GradeChange, record_all},
    people::Known,
};
use base_database::db::now;
use entities_team::{staff_member, staff_member_hierarchy_grade as pole_grade};

/// Written in one statement: a database takes so many values at once.
const AT_ONCE: usize = 1000;

/// Someone to bring in, by their Discord account.
pub struct Arrival {
    pub user_id: String,
    pub known: Known,
}

/// Gives the grade `grade` of a pole to each of `people`: it is the main grade of those
/// who weren't in the staff, the others keep theirs. Gives back their lines.
pub async fn bring_in(
    team: &Team,
    pole_id: &str,
    grade: &str,
    people: &[Arrival],
) -> Result<Vec<staff_member::Model>, DbErr> {
    let mut lines = Vec::with_capacity(people.len());
    for people in people.chunks(AT_ONCE) {
        lines.extend(bring_in_some(team, pole_id, grade, people).await?);
    }
    Ok(lines)
}

async fn bring_in_some(
    team: &Team,
    pole_id: &str,
    grade: &str,
    people: &[Arrival],
) -> Result<Vec<staff_member::Model>, DbErr> {
    use pole_grade::Column as Place;
    use staff_member::Column as Line;

    let db = team.db();
    let user_ids: Vec<&str> = people.iter().map(|one| one.user_id.as_str()).collect();
    let transaction = db.begin().await?;
    let already: Vec<String> = search!(staff_member::Entity =>
        GuildId eq team.data_id.as_str(), UserId in (user_ids))
    .into_select()
    .select_only()
    .column(Line::UserId)
    .into_tuple()
    .all(&transaction)
    .await?;
    let already: HashSet<&str> = already.iter().map(String::as_str).collect();

    let arriving = people.iter().map(|one| staff_member::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(team.data_id.clone()),
        user_id: Set(one.user_id.clone()),
        grade: Set(grade.to_string()),
        username: Set(one.known.username.clone()),
        display_name: Set(one.known.display_name.clone()),
        avatar_url: Set(Some(one.known.avatar_url.clone().unwrap_or_default())),
        joined_staff_at: Set(now()),
        current_role_started_at: Set(now()),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    });
    let lines = staff_member::Entity::insert_many(arriving)
        .on_conflict(
            OnConflict::columns([Line::GuildId, Line::UserId])
                .update_columns([
                    Line::Username,
                    Line::DisplayName,
                    Line::AvatarUrl,
                    Line::UpdatedAt,
                ])
                .to_owned(),
        )
        .exec_with_returning(&transaction)
        .await?;

    let line_ids: Vec<&str> = lines.iter().map(|line| line.id.as_str()).collect();
    let before: Vec<(String, String)> = search!(pole_grade::Entity =>
        HierarchyId eq pole_id, StaffMemberId in (line_ids))
    .into_select()
    .select_only()
    .columns([Place::StaffMemberId, Place::Grade])
    .into_tuple()
    .all(&transaction)
    .await?;
    let before: HashMap<&str, &str> = before
        .iter()
        .map(|(line, grade)| (line.as_str(), grade.as_str()))
        .collect();
    let places = lines.iter().map(|line| pole_grade::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        staff_member_id: Set(line.id.clone()),
        hierarchy_id: Set(pole_id.to_string()),
        grade: Set(grade.to_string()),
        joined_at: Set(now()),
        created_at: Set(now()),
        updated_at: Set(now()),
    });
    pole_grade::Entity::insert_many(places)
        .on_conflict(
            OnConflict::columns([Place::StaffMemberId, Place::HierarchyId])
                .update_columns([Place::Grade, Place::UpdatedAt])
                .to_owned(),
        )
        .exec_without_returning(&transaction)
        .await?;
    transaction.commit().await?;

    let entered = lines
        .iter()
        .filter(|line| !already.contains(line.user_id.as_str()))
        .map(|line| GradeChange {
            user_id: &line.user_id,
            from: None,
            to: Some(grade),
            pole_id: None,
        });
    let placed = lines.iter().map(|line| GradeChange {
        user_id: &line.user_id,
        from: before.get(line.id.as_str()).copied(),
        to: Some(grade),
        pole_id: Some(pole_id),
    });
    record_all(team, entered.chain(placed)).await;
    Ok(lines)
}
