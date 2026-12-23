//! `GET /giveaways/templates` and `DELETE /giveaways/templates/{template_id}`:
//! the draws kept ready to run again.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{Doing, appearance, enter, entry_conditions};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::response::Failure,
    entities::giveaway_template::{Column, Entity},
    guild::access::{InGuild, Own},
};

#[derive(Deserialize)]
pub struct TemplateInPath {
    template_id: String,
}

/// `DELETE /giveaways/templates/{template_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::RemovingTemplate).await?;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(template_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.giveaway_template_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// `GET /giveaways/templates`: by name. What a template stores is read again
/// as the bot reads it: a condition or a look that can no longer be used is
/// left out.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;

    let rows = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::Name)
        .all(db)
        .await?;

    let templates: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            let conditions = row
                .conditions
                .as_ref()
                .filter(|stored| !stored.is_null())
                .map(entry_conditions::usable);
            let look = row.style_overrides.unwrap_or(Value::Null);
            json!({
                "id": row.id,
                "guildId": row.guild_id,
                "name": row.name,
                "prize": row.prize,
                "description": row.description,
                "winnerCount": row.winner_count,
                "durationMinutes": row.duration_minutes,
                "channelId": row.channel_id,
                "rpgXp": row.rpg_xp,
                "rpgCoins": row.rpg_coins,
                "rpgItemId": row.rpg_item_id,
                "needValidation": row.need_validation,
                "ignoreBonuses": row.ignore_bonuses,
                "conditions": conditions,
                "createDiscordEvent": row.create_discord_event,
                "styleOverrides": appearance::kept(&look),
                "presetId": row.preset_id,
            })
        })
        .collect();
    Ok(Json(json!({ "templates": templates })).into_response())
}
