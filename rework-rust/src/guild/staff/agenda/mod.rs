//! The calls, the meetings, the tasks, the polls, and when the staff is free.
pub mod availability;
pub mod call_rights;
pub mod calls;
pub mod date_polls;
pub mod meetings;
pub mod polls;
pub mod tasks;

use runique::{prelude::*, utils::aliases::ADb};

use crate::refused;
use base_web::response::Failure;
use entities_team::staff_member;
use guild_core::{access::InGuild, network::data_server};

/// Refuses who isn't in the staff: any role of the dashboard comes this far.
/// Gives the server whose data is used.
async fn staff_only(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    let data_id = data_server(db, &member.guild_id).await;
    let lines = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .filter(staff_member::Column::UserId.eq(member.session.user_id.as_str()))
        .count(db)
        .await?;
    if lines == 0 {
        return Err(refused(StatusCode::FORBIDDEN, "api.staff_only"));
    }
    Ok(data_id)
}
