//! `/staff/blacklist/{user_id}`: letting someone back in the staff. Putting
//! someone on the list is in `new_measures`.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use crate::{enter, record_write, refused};
use base_database::db::now;
use base_web::response::Failure;
use entities_team::{staff_blacklist as blacklist, staff_member};
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};
use guild_members::member_file::member_profile::linked_accounts::of_member_or_alone;

/// The grade of who is only in the staff to be kept out of it.
const KEPT_OUT: &str = "Blacklisted";

/// A line of the staff, its grade, then the name and the account of the member.
type StaffLine = (String, String, Option<String>, String);

#[derive(Deserialize)]
pub struct AccountInPath {
    user_id: String,
}

/// `DELETE /staff/blacklist/{user_id}`: every account linked to this one is let
/// back in too.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(AccountInPath { user_id }): Path<AccountInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;

    let accounts = of_member_or_alone(db, &data_id, &user_id).await;
    let staff: Vec<StaffLine> = search!(staff_member::Entity =>
        GuildId eq staff_data_id, UserId in (accounts))
    .into_select()
    .select_only()
    .columns([
        staff_member::Column::Id,
        staff_member::Column::Grade,
        staff_member::Column::Username,
        staff_member::Column::UserId,
    ])
    .into_tuple()
    .all(db)
    .await?;
    if staff.is_empty() {
        return Err(refused(StatusCode::NOT_FOUND, "api.staff_member_not_found"));
    }

    let transaction = db.begin().await?;
    blacklist::Entity::update_many()
        .set(blacklist::ActiveModel {
            is_active: Set(false),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(blacklist::Column::GuildId.eq(data_id))
        .filter(blacklist::Column::StaffUserId.is_in(staff.iter().map(|(line, ..)| line.as_str())))
        .filter(blacklist::Column::IsActive.eq(true))
        .exec(&transaction)
        .await?;
    let kept_out: Vec<&str> = staff
        .iter()
        .filter(|(_, grade, ..)| grade == KEPT_OUT)
        .map(|(line, ..)| line.as_str())
        .collect();
    if !kept_out.is_empty() {
        staff_member::Entity::delete_many()
            .filter(staff_member::Column::Id.is_in(kept_out))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let names: Vec<&str> = staff
        .iter()
        .map(|(_, _, username, user_id)| {
            let username = username.as_deref();
            username.filter(|name| !name.is_empty()).unwrap_or(user_id)
        })
        .collect();
    let details = format!("Blacklist retirée pour {}", names.join(", "));
    record_write(&engine, &member, "Retrait blacklist staff", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
