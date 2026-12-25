//! `GET /api/dashboard/guilds/{guild_id}/sanctions/deleted`: the sanctions
//! deleted that can still be restored, the latest first. For administrators
//! only: the bin is there against an abuse of power. `sanction_changes.rs` fills
//! it and empties it.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use base::common::{web::response::Failure, writing::format::iso_date};
use entities_sanctions::sanction_deletion::{Column, Entity, Model};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

const SANCTIONS: &str = "sanctions";
const MOST_LISTED: u64 = 100;
/// The bot empties the bin of what is older.
const DAYS_KEPT: u32 = 90;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemsAnswer {
    pub items: Vec<ShownSanction>,
    pub retention_days: u32,
}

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

    let items: Vec<_> = deleted.into_iter().map(sanction_as_json).collect();
    Ok(Json(ItemsAnswer {
        items,
        retention_days: DAYS_KEPT,
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSanction {
    pub id: String,
    pub guild_id: String,
    pub sanction_id: String,
    pub snapshot: Value,
    pub report_ids: Vec<String>,
    pub evidence_file_ids: Vec<String>,
    pub deleted_by_user_id: String,
    pub deleted_by_tag: Option<String>,
    pub deleted_at: String,
    pub restored_at: Option<String>,
}

fn sanction_as_json(deleted: Model) -> ShownSanction {
    ShownSanction {
        id: deleted.id,
        guild_id: deleted.guild_id,
        sanction_id: deleted.sanction_id,
        snapshot: deleted.snapshot,
        report_ids: deleted.report_ids.unwrap_or_default(),
        evidence_file_ids: deleted.evidence_file_ids.unwrap_or_default(),
        deleted_by_user_id: deleted.deleted_by_user_id,
        deleted_by_tag: deleted.deleted_by_tag,
        deleted_at: iso_date(&deleted.deleted_at),
        restored_at: deleted.restored_at.as_ref().map(iso_date),
    }
}
