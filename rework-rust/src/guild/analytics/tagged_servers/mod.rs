//! The servers whose tag the members wear: how many members each, and the
//! sheet of one of them.
mod assets_used;
mod described;
pub mod insights;
mod kept_sheets;
mod public_profile;
pub mod sheet;
pub mod wearers;
mod worn_tags;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_servers::member_profile as profile;

/// Refuses the sheet of a server no member wears the tag of: any identifier
/// would otherwise tell about the servers of others.
async fn check_is_worn(db: &ADb, data_id: &str, server_id: &str) -> Result<(), Failure> {
    if !is_discord_id(server_id) {
        let why = t("api.server_id_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let worn = search!(profile::Entity => GuildId eq data_id, PrimaryGuildId eq server_id)
        .into_select()
        .select_only()
        .column(profile::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
    if worn.is_none() {
        let why = t("api.tag_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    Ok(())
}
