//! The staff of a server.
use runique::{prelude::*, utils::aliases::ADb};

use crate::entities::{guild, staff_role};

/// The Discord roles that open the dashboard: those of the staff and the
/// moderators'. A rule on another role would have no effect. `data_id` is the
/// server whose data `guild` uses.
pub async fn roles(db: &ADb, guild: &guild::Model, data_id: &str) -> Result<Vec<String>, DbErr> {
    let mut roles: Vec<String> = staff_role::Entity::find()
        .select_only()
        .column(staff_role::Column::DiscordRoleId)
        .filter(staff_role::Column::GuildId.eq(data_id))
        .filter(staff_role::Column::Enabled.eq(true))
        .filter(staff_role::Column::DiscordRoleId.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    roles.extend(guild.moderator_role_id.clone());
    let mut known = HashSet::new();
    roles.retain(|role| !role.is_empty() && known.insert(role.clone()));
    Ok(roles)
}
