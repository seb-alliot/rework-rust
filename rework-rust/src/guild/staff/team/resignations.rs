//! `GET /staff/resignations`: who asked to leave the staff. Asking and
//! deciding act on Discord and stay with the bot.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::QueryTrait;

use crate::enter;
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_team::{
    staff_member,
    staff_resignation::{Column, Entity},
};
use guild_core::{access::InGuild, network::data_server};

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
    pub decided_at: Option<String>,
    pub ticket_channel_id: Option<&'a str>,
    pub created_at: String,
    pub updated_at: String,
    pub staff_member: Option<&'a Value>,
}

/// `GET /staff/resignations`, those waiting first, then the latest. An
/// administrator reads them all, anyone else only their own.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let mut asked = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::Status)
        .order_by_desc(Column::CreatedAt);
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
    type StaffCard = (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
    );
    let staff: Vec<StaffCard> = staff_member::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::UserId,
            staff_member::Column::Username,
            staff_member::Column::DisplayName,
            staff_member::Column::AvatarUrl,
            staff_member::Column::Grade,
        ])
        .filter(staff_member::Column::Id.is_in(staff_ids))
        .into_tuple()
        .all(db)
        .await?;
    let staff: HashMap<&str, Value> = staff
        .iter()
        .map(|(id, user_id, username, display_name, avatar_url, grade)| {
            let card = json!({
                "userId": user_id,
                "username": username,
                "displayName": display_name,
                "avatarUrl": avatar_url,
                "grade": grade,
            });
            (id.as_str(), card)
        })
        .collect();

    let resignations: Vec<_> = asked
        .iter()
        .map(|resignation| ListedResignation {
            id: &resignation.id,
            guild_id: &resignation.guild_id,
            staff_user_id: &resignation.staff_user_id,
            reason: &resignation.reason,
            status: resignation.status.db_value(),
            decision_by_user_id: resignation.decision_by_user_id.as_deref(),
            decision_note: resignation.decision_note.as_deref(),
            decided_at: resignation.decided_at.as_ref().map(iso_date),
            ticket_channel_id: resignation.ticket_channel_id.as_deref(),
            created_at: iso_date(&resignation.created_at),
            updated_at: iso_date(&resignation.updated_at),
            staff_member: staff.get(resignation.staff_user_id.as_str()),
        })
        .collect();
    Ok(Json(ResignationsAnswer { resignations }).into_response())
}
