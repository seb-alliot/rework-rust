//! `POST /api/admin/staff-servers/reconcile`: the servers of the staff take
//! again the plan of the community's they are linked to.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use crate::{
    administration::{Admin, Decision},
    common::response::Failure,
    entities::staff_server_link::{Column, Entity},
    guild::staff_server::inherited_plan::{Followed, follow},
};

pub async fn reconcile(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let servers: Vec<String> = Entity::find()
        .select_only()
        .column(Column::StaffGuildId)
        .distinct()
        .filter(Column::Enabled.eq(true))
        .into_tuple()
        .all(db)
        .await?;

    let (mut inherited, mut released, mut unchanged) = (0, 0, 0);
    for guild_id in &servers {
        match follow(&engine, guild_id).await {
            Ok(Followed::Inherited) => inherited += 1,
            Ok(Followed::Released) => released += 1,
            Ok(Followed::Unchanged) => unchanged += 1,
            // One that can't doesn't keep the others from it.
            Err(error) => {
                tracing::error!(%error, guild_id, "serveur staff non réconcilié");
                unchanged += 1;
            }
        }
    }

    let checked = servers.len();
    let counts = json!({
        "checked": checked,
        "inherited": inherited,
        "released": released,
        "unchanged": unchanged,
    });
    let decision = Decision {
        action: "staff_server.reconcile",
        summary: format!(
            "Serveurs staff réconciliés : {inherited} alignés, {released} détachés sur {checked}"
        ),
        metadata: Some(counts),
        ..Default::default()
    };
    admin.log(db, decision).await;
    Ok(Json(json!({
        "ok": true,
        "checked": checked,
        "inherited": inherited,
        "released": released,
        "unchanged": unchanged,
    }))
    .into_response())
}
