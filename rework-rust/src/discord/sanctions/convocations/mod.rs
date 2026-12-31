//! The convocations: the moderators summon a member. A message in the channel, which the
//! member acknowledges with ✅, a thread where they suggest a time or say they are free
//! now, and what happens when they gave no sign in time.
// Bot: convocationService.ts.
pub mod buttons;
pub mod command;
pub mod expiry;
pub mod form;
mod shown;
pub mod signs;

use runique::{prelude::*, translation::Lang};

use base_database::db::now;
use entities_team::convocation::{ActiveModel, Column, Entity, Model};
use guild_core::network::data_server;

const PENDING: &str = "PENDING";
/// Acknowledged, or answered in any way: nothing happens at the deadline any more.
const ANSWERED: &str = "ANSWERED";
const EXPIRED: &str = "EXPIRED";
const CLOSED: &str = "CLOSED";

const ACKNOWLEDGED: &str = "✅";

/// The convocation `id`, among those of the server.
async fn find(db: &ADb, guild_id: Option<&str>, id: &str) -> Result<Option<Model>, DbErr> {
    let Some(guild_id) = guild_id else {
        return Ok(None);
    };
    let data_id = data_server(db, guild_id).await;
    search!(Entity => Id eq id, GuildId eq data_id)
        .first(db)
        .await
}

/// The member gave a sign, whichever it was.
async fn mark_answered(db: &ADb, id: &str) -> Result<(), DbErr> {
    let answered = ActiveModel {
        status: Set(ANSWERED.to_string()),
        answered_at: Set(Some(now())),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(answered)
        .filter(Column::Id.eq(id))
        .filter(Column::Status.eq(PENDING))
        .exec(db)
        .await?;
    Ok(())
}

fn text(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    guild_moderation::bot_texts::said(lang, &format!("x7_convocation_{name}"), values)
}
