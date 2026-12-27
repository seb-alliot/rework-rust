//! How the server talks, written in its row.
use runique::{prelude::*, utils::aliases::ADb};

use super::enter;
use base_web::response::Failure;
use entities_servers::guild;
use guild_core::access::{Doing, InGuild};

/// How the server talks, for the assistants that write on it; empty when it says nothing.
pub async fn tone(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    enter(db, member, Doing::Reading).await?;
    let tone = search!(guild::Entity => Id eq member.guild_id.as_str())
        .into_select()
        .select_only()
        .column(guild::Column::McpTone)
        .into_tuple::<Option<String>>()
        .one(db)
        .await?;
    Ok(tone.flatten().unwrap_or_default())
}
