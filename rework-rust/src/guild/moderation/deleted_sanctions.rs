//! `GET /api/dashboard/guilds/{guild_id}/sanctions/deleted`: the sanctions
//! deleted that can still be restored, the latest first. For administrators
//! only: the bin is there against an abuse of power.
//!
//! Deleting and restoring stay with the bot, which names the member on
//! Discord.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    common::{format::iso_date, response::Failure},
    entities::sanction_deletion::{Column, Entity, Model},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

const SANCTIONS: &str = "sanctions";
const MOST_LISTED: u64 = 100;
/// The bot empties the bin of what is older.
const DAYS_KEPT: u32 = 90;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, SANCTIONS).await?;
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    let data_id = data_server(db, &member.guild_id).await;

    let deleted = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::RestoredAt.is_null())
        .order_by_desc(Column::DeletedAt)
        .limit(MOST_LISTED)
        .all(db)
        .await?;

    let items: Vec<Value> = deleted.into_iter().map(shown).collect();
    Ok(Json(json!({ "items": items, "retentionDays": DAYS_KEPT })).into_response())
}

fn shown(deleted: Model) -> Value {
    json!({
        "id": deleted.id,
        "guildId": deleted.guild_id,
        "sanctionId": deleted.sanction_id,
        "snapshot": deleted.snapshot,
        "reportIds": deleted.report_ids.unwrap_or_default(),
        "evidenceFileIds": deleted.evidence_file_ids.unwrap_or_default(),
        "deletedByUserId": deleted.deleted_by_user_id,
        "deletedByTag": deleted.deleted_by_tag,
        "deletedAt": iso_date(&deleted.deleted_at),
        "restoredAt": deleted.restored_at.as_ref().map(iso_date),
    })
}
