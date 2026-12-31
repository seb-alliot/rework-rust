//! The end of a cell, asked by its owner a day before: told to its members, then applied.
// Bot: wellbeingDissolution.ts.
use base_database::db::now;
use base_writing::sent_values::date;
use discord_shared::{checks::failures::Failed, module::Request, server::servers::is_served_here};
use entities_support::wellbeing_config as config;
use guild_core::modules::switch;
use guild_wellbeing::{
    alerts::{self, Alert, DISSOLUTION},
    listed,
};
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{WELLBEING, config_of};

/// Closes the cells whose day has come, and turns their module off when it was asked.
pub async fn apply_due(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let due = search!(config::Entity => DissolutionAt lte now())
        .all(db)
        .await?;
    for cell in due.iter().filter(|cell| is_served_here(&cell.guild_id)) {
        if let Err(failure) = close(engine, cell).await {
            let guild_id = cell.guild_id.as_str();
            tracing::error!(%failure, guild_id, "cellule non fermée");
        }
    }
    Ok(())
}

async fn close(engine: &AEngine, cell: &config::Model) -> Result<(), Failed> {
    let (db, guild_id) = (&engine.db, cell.guild_id.as_str());
    let over = config::ActiveModel {
        enabled: Set(false),
        dissolution_at: Set(None),
        dissolution_by_id: Set(None),
        dissolution_by_name: Set(None),
        dissolution_kind: Set(None),
        updated_at: Set(now()),
        ..Default::default()
    };
    let closed = config::Entity::update_many()
        .set(over)
        .filter(config::Column::GuildId.eq(guild_id))
        .filter(config::Column::DissolutionAt.lte(now()))
        .exec(db)
        .await?;
    // Given up in the meantime.
    if closed.rows_affected == 0 {
        return Ok(());
    }
    if cell.dissolution_kind.as_deref() == Some("MODULE") {
        switch::change(engine, guild_id, WELLBEING, false).await?;
    }
    let text = alerts::text_of("alert_dissolution_applied", &[]);
    tell(db, cell, "", text);
    Ok(())
}

/// Told whatever alerts the cell chose.
fn tell(db: &ADb, cell: &config::Model, actor_id: &str, text: String) {
    let alert = Alert {
        event: DISSOLUTION,
        actor_id,
        text,
        also_told: listed(&cell.team_user_ids).to_vec(),
    };
    alerts::send(db, cell, alert);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Asked {
    actor_id: String,
    expires_at: Value,
}

/// The module of the cell was asked off from the dashboard: its members learn when.
pub async fn tell_planned(request: &Request) -> Result<Value, Failed> {
    const UNREADABLE: Failed = Failed::Undelivered("fermeture de la cellule illisible");
    let asked = Asked::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let at = date(&asked.expires_at).ok_or(UNREADABLE)?;
    let db = &request.engine.db;
    if let Some(cell) = config_of(db, &request.guild_id).await? {
        let until = format!(" <t:{}:R>", at.and_utc().timestamp());
        let actor = alerts::mention(&asked.actor_id);
        let values = [("actor", &*actor), ("until", &*until)];
        let text = alerts::text_of("alert_dissolution_requested", &values);
        tell(db, &cell, &asked.actor_id, text);
    }
    Ok(json!({}))
}
