//! The calls, the meetings, the tasks, the polls, and when the staff is free.
pub mod availability;
pub mod call_rights;
pub mod calls;
pub mod date_polls;
pub mod meetings;
pub mod new_date_poll;
pub mod new_poll;
pub mod planned_calls;
pub mod planned_meetings;
pub mod polls;
pub mod tasks;

use runique::prelude::*;

use crate::refused;
use base_database::db::read_column;
use base_scheduling::time_zones::zone_of;
use base_web::response::Failure;
use entities_servers::guild;
use entities_team::staff_member;
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};
use runique::chrono_tz::Tz;

/// Refuses who isn't in the staff: any role of the dashboard comes this far.
/// Gives the server whose planning is used.
async fn staff_only(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let lines = search!(
        staff_member::Entity =>
        GuildId eq staff_data_id,
        UserId eq member.session.user_id.as_str()
    )
    .count(db)
    .await?;
    if lines == 0 {
        return Err(refused(StatusCode::FORBIDDEN, "api.staff_only"));
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// The time zone the server reads its hours in.
async fn clock_of_server(db: &ADb, guild_id: &str) -> Result<Tz, DbErr> {
    let of_server = (guild::Column::Id, guild_id);
    let zone = read_column::<guild::Entity, String>(db, guild::Column::Timezone, of_server).await?;
    Ok(zone_of(zone.as_deref()))
}
