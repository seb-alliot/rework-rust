//! `/staff/blacklist/{user_id}`: letting someone back in the staff. Putting
//! someone on the list stays with the bot: it takes their Discord roles.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use crate::{enter, record_write, refused};
use base::common::{database::db::now, web::response::Failure};
use entities_team::{staff_blacklist as blacklist, staff_member};
use guild_core::{access::InGuild, network::data_server};
use guild_members::member_file::member_profile::linked_accounts::of_member_or_alone;

/// The grade of who is only in the staff to be kept out of it.
const KEPT_OUT: &str = "Blacklisted";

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

    let accounts = of_member_or_alone(db, &data_id, &user_id).await;
    let staff = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .filter(staff_member::Column::UserId.is_in(accounts))
        .all(db)
        .await?;
    if staff.is_empty() {
        return Err(refused(StatusCode::NOT_FOUND, "api.staff_member_not_found"));
    }

    blacklist::Entity::update_many()
        .set(blacklist::ActiveModel {
            is_active: Set(false),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(blacklist::Column::GuildId.eq(data_id))
        .filter(blacklist::Column::StaffUserId.is_in(staff.iter().map(|line| line.id.as_str())))
        .filter(blacklist::Column::IsActive.eq(true))
        .exec(db)
        .await?;
    for line in staff.iter().filter(|line| line.grade == KEPT_OUT) {
        let removed = staff_member::Entity::delete_by_id(line.id.as_str())
            .exec(db)
            .await;
        if let Err(error) = removed {
            tracing::warn!(%error, "ligne de staff d'un compte blacklisté non supprimée");
        }
    }

    let names: Vec<&str> = staff
        .iter()
        .map(|line| {
            let username = line.username.as_deref();
            username
                .filter(|name| !name.is_empty())
                .unwrap_or(&line.user_id)
        })
        .collect();
    let details = format!("Blacklist retirée pour {}", names.join(", "));
    record_write(&engine, &member, "Retrait blacklist staff", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
