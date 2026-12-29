//! The end of the cell, put off by a day and told to its members: it can't be closed on
//! the sly. `POST /wellbeing/dissolution/cancel` gives it up.
// Bot: wellbeingDissolution.ts. The bot closes the cell when the day comes.
use runique::chrono::TimeDelta;
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{Cell, alerts, closed, listed, refused};
use base_database::db::now;
use base_web::response::Failure;
use entities_support::wellbeing_config::{ActiveModel, Column, Entity, Model};
use guild_core::access::Own;

const DELAY_HOURS: i64 = 24;
/// The cell alone is turned off, its module stays on.
const CELL_ALONE: &str = "CONFIG";

/// Writes in `changes` that the member asks for the end of the cell. The day already
/// announced stays.
pub(super) fn plan(cell: &Cell, before: &Model, changes: &mut ActiveModel) {
    let planned = before.dissolution_at;
    let planned = planned.unwrap_or_else(|| now() + TimeDelta::hours(DELAY_HOURS));
    changes.dissolution_at = Set(Some(planned));
    changes.dissolution_by_id = Set(Some(cell.user_id().to_owned()));
    changes.dissolution_by_name = Set(Some(cell.user_name().to_owned()));
    changes.dissolution_kind = Set(Some(CELL_ALONE.to_owned()));
}

/// Tells the members of the cell, whatever alerts it chose, that it closes at `at`.
pub(super) fn tell_planned(db: &ADb, cell: &Cell, config: &Model, at: NaiveDateTime) {
    let until = format!(" <t:{}:R>", at.and_utc().timestamp());
    let actor = alerts::mention(cell.user_id());
    let values = [("actor", &*actor), ("until", &*until)];
    let text = alerts::text_of("alert_dissolution_requested", &values);
    tell(db, cell, config, text);
}

fn tell(db: &ADb, cell: &Cell, config: &Model, text: String) {
    let alert = alerts::Alert {
        event: alerts::DISSOLUTION,
        actor_id: cell.user_id(),
        text,
        also_told: listed(&config.team_user_ids).to_vec(),
    };
    alerts::send(db, config, alert);
}

/// `POST /wellbeing/dissolution/cancel`: the owner alone.
pub async fn cancel(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter(db, member).await?;
    if !cell.is_owner {
        return Err(closed("api.wellbeing_owner_cancels"));
    }
    let kept = ActiveModel {
        dissolution_at: Set(None),
        dissolution_by_id: Set(None),
        dissolution_by_name: Set(None),
        dissolution_kind: Set(None),
        updated_at: Set(now()),
        ..Default::default()
    };
    let kept = Entity::update_many()
        .set(kept)
        .filter(Column::GuildId.eq(cell.guild_id()))
        .filter(Column::DissolutionAt.is_not_null())
        .exec(db)
        .await?;
    if kept.rows_affected == 0 {
        let why = "api.wellbeing_not_closing";
        return Err(refused(StatusCode::CONFLICT, why));
    }

    if let Some(config) = &cell.config {
        let actor = alerts::mention(cell.user_id());
        let text = alerts::text_of("alert_dissolution_cancelled", &[("actor", &actor)]);
        tell(db, &cell, config, text);
    }
    let action = "Configuration Cellule de suivi";
    let details = "Désactivation de la cellule annulée.";
    cell.noted(&engine, "Sécurité", action, details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
