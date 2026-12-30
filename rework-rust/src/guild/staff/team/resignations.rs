//! `GET /staff/resignations`: who asked to leave the staff. Asking and
//! deciding are in `resignation_changes`.
use runique::prelude::Serialize;
use runique::prelude::*;
use runique::sea_orm::{DerivePartialModel, QueryTrait};

use crate::enter;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::{
    staff_member,
    staff_resignation::{Column, Entity, Model},
};
use guild_core::{access::InGuild, network::data_server_of};

#[derive(Serialize)]
pub struct ResignationsAnswer<'a> {
    pub resignations: Vec<ListedResignation<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedResignation<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub staff_user_id: &'a str,
    pub reason: &'a str,
    pub status: &'a str,
    pub decision_by_user_id: Option<&'a str>,
    pub decision_note: Option<&'a str>,
    pub decided_at: Option<IsoDate>,
    pub ticket_channel_id: Option<&'a str>,
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
    #[serde(skip_serializing_if = "Option::is_none")]
    staff_member: Option<&'a StaffCard>,
}

impl<'a> ListedResignation<'a> {
    fn of(resignation: &'a Model, staff_member: Option<&'a StaffCard>) -> Self {
        Self {
            id: &resignation.id,
            guild_id: &resignation.guild_id,
            staff_user_id: &resignation.staff_user_id,
            reason: &resignation.reason,
            status: resignation.status.db_value(),
            decision_by_user_id: resignation.decision_by_user_id.as_deref(),
            decision_note: resignation.decision_note.as_deref(),
            decided_at: resignation.decided_at.map(IsoDate),
            ticket_channel_id: resignation.ticket_channel_id.as_deref(),
            created_at: IsoDate(resignation.created_at),
            updated_at: IsoDate(resignation.updated_at),
            staff_member,
        }
    }
}

impl<'a> From<&'a Model> for ListedResignation<'a> {
    fn from(resignation: &'a Model) -> Self {
        Self::of(resignation, None)
    }
}

/// What a resignation shows of who asked.
#[derive(DerivePartialModel, Serialize)]
#[sea_orm(entity = "staff_member::Entity")]
#[serde(rename_all = "camelCase")]
struct StaffCard {
    #[serde(skip_serializing)]
    id: String,
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    grade: String,
}

/// `GET /staff/resignations`, those waiting first, then the latest. An
/// administrator reads them all, anyone else only their own.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let mut asked = search!(Entity => GuildId eq data_id, asc Status, desc CreatedAt);
    if !member.access.can_manage_settings() {
        let own_lines = staff_member::Entity::find()
            .select_only()
            .column(staff_member::Column::Id)
            .filter(staff_member::Column::UserId.eq(member.session.user_id.as_str()))
            .into_query();
        asked = asked.filter(Column::StaffUserId.in_subquery(own_lines));
    }
    let asked = asked.all(db).await?;

    let staff_ids: HashSet<&str> = asked
        .iter()
        .map(|resignation| resignation.staff_user_id.as_str())
        .collect();
    let staff: Vec<StaffCard> = search!(staff_member::Entity => Id in (staff_ids))
        .into_select()
        .into_partial_model()
        .all(db)
        .await?;
    let staff: HashMap<&str, &StaffCard> = staff
        .iter()
        .map(|member| (member.id.as_str(), member))
        .collect();

    let resignations: Vec<_> = asked
        .iter()
        .map(|resignation| {
            let who = staff.get(resignation.staff_user_id.as_str()).copied();
            ListedResignation::of(resignation, who)
        })
        .collect();
    Ok(Json(ResignationsAnswer { resignations }).into_response())
}
