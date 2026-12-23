//! `/giveaways/templates`: the draws kept ready to run again.
use runique::prelude::serde_json::{Value, json};
use runique::{
    db::sql_dialect::like_pattern,
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue, Condition};

use super::{Doing, appearance, enter, entry_conditions, note};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        format::is_discord_id,
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, length, text},
    },
    entities::{
        giveaway_config_preset as preset,
        giveaway_template::{ActiveModel, Column, Entity, Model},
        rpg_item as item,
    },
    guild::access::{InGuild, Own},
};

#[derive(Deserialize)]
pub struct TemplateInPath {
    template_id: String,
}

/// The longest a draw may last, in minutes: a year.
const LONGEST_DRAW: i32 = 525_600;
const MOST_REWARDS: i32 = 1_000_000;

/// A template as the page reads it. What it stores is read again as the bot
/// reads it: a condition or a look that can no longer be used is left out.
fn shown(row: &Model) -> Value {
    let conditions = row.conditions.as_ref().filter(|stored| !stored.is_null());
    let look = row.style_overrides.as_ref().unwrap_or(&Value::Null);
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
        "conditions": conditions.map(entry_conditions::usable),
        "createDiscordEvent": row.create_discord_event,
        "styleOverrides": appearance::kept(look),
        "presetId": row.preset_id,
    })
}

/// The bot answers 400 to whatever keeps a template from being written.
fn refused(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

fn not_written(cause: DbErr) -> Failure {
    tracing::error!(error = %cause, "modèle de giveaway non enregistré");
    refused("api.giveaway_template_not_written")
}

/// A text of `longest` letters at most; a longer one counts as none.
fn short(sent: Option<&Value>, longest: usize) -> Option<String> {
    let text = text(sent);
    (!text.is_empty() && length(text) <= longest).then(|| text.to_string())
}

/// What the page sends of a template, checked; `NotSet` for the saved
/// configuration it goes with when it isn't named: correcting a template
/// doesn't part it from that one.
fn sent_template(sent: &Value) -> Result<ActiveModel, Failure> {
    if !sent.is_object() && !sent.is_array() {
        return Err(refused("api.request_body_invalid"));
    }
    let of = |name: &str| sent.get(name);
    let is_on = |name: &str| of(name) == Some(&Value::Bool(true));
    let name = short(of("name"), 80);
    let name = name.ok_or_else(|| refused("api.giveaway_template_name_invalid"))?;
    let prize = short(of("prize"), 200);
    let prize = prize.ok_or_else(|| refused("api.giveaway_template_prize_invalid"))?;
    // None: the template follows the conditions of the server.
    let conditions = match of("conditions").filter(|sent| !sent.is_null()) {
        None => None,
        Some(sent) => match entry_conditions::sorted_out(sent) {
            (conditions, 0) => Some(Value::Array(conditions)),
            (_, refused) => {
                let refused = refused.to_string();
                let why = tf("api.giveaway_conditions_invalid", &[&refused]);
                return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
            }
        },
    };
    let channel_id = of("channelId").and_then(Value::as_str);
    let look = of("styleOverrides").unwrap_or(&Value::Null);
    Ok(ActiveModel {
        name: Set(name),
        prize: Set(prize),
        description: Set(short(of("description"), 2_000)),
        winner_count: Set(clamped(of("winnerCount"), 1..=20, 1)),
        duration_minutes: Set(clamped(of("durationMinutes"), 1..=LONGEST_DRAW, 1_440)),
        channel_id: Set(channel_id
            .filter(|id| is_discord_id(id))
            .map(str::to_string)),
        rpg_xp: Set(clamped(of("rpgXp"), 0..=MOST_REWARDS, 0)),
        rpg_coins: Set(clamped(of("rpgCoins"), 0..=MOST_REWARDS, 0)),
        rpg_item_id: Set(short(of("rpgItemId"), 100)),
        need_validation: Set(is_on("needValidation")),
        ignore_bonuses: Set(is_on("ignoreBonuses")),
        conditions: Set(conditions),
        create_discord_event: Set(is_on("createDiscordEvent")),
        style_overrides: Set(Some(Value::Object(appearance::kept(look)))),
        preset_id: of("presetId").map_or(NotSet, |sent| Set(short(Some(sent), 100))),
        ..Default::default()
    })
}

/// Refuses an item the server can't give, a saved configuration of another
/// server and a name already taken. `before` is the template being changed: what
/// it already had isn't checked again.
async fn check(
    db: &ADb,
    data_id: &str,
    template: &ActiveModel,
    before: Option<&Model>,
) -> Result<(), Failure> {
    let item_id = chosen(&template.rpg_item_id);
    let had = before.and_then(|before| before.rpg_item_id.as_deref());
    if let Some(item_id) = item_id.filter(|id| had != Some(*id)) {
        let given_here = Condition::any()
            .add(item::Column::GuildId.is_null())
            .add(item::Column::GuildId.eq(data_id));
        let known = item::Entity::find_by_id(item_id)
            .filter(given_here)
            .count(db)
            .await
            .map_err(not_written)?;
        if known == 0 {
            return Err(refused("api.giveaway_template_item_unknown"));
        }
    }
    let preset_id = chosen(&template.preset_id);
    let had = before.and_then(|before| before.preset_id.as_deref());
    if let Some(preset_id) = preset_id.filter(|id| had != Some(*id)) {
        let known = preset::Entity::find_by_id(preset_id)
            .filter(preset::Column::GuildId.eq(data_id))
            .count(db)
            .await
            .map_err(not_written)?;
        if known == 0 {
            return Err(refused("api.giveaway_template_preset_unknown"));
        }
    }
    let name: &String = template.name.as_ref();
    let mut same_name = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Name.ilike(like_pattern("", name, "")));
    if let Some(before) = before {
        same_name = same_name.filter(Column::Id.ne(before.id.as_str()));
    }
    if same_name.count(db).await.map_err(not_written)? > 0 {
        return Err(refused("api.giveaway_template_name_taken"));
    }
    Ok(())
}

fn chosen(value: &ActiveValue<Option<String>>) -> Option<&str> {
    match value {
        Set(value) => value.as_deref(),
        _ => None,
    }
}

/// `POST /giveaways/templates`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::ChangingTemplate).await?;
    let mut template = sent_template(&sent)?;
    check(db, &data_id, &template, None).await?;
    template.guild_id = Set(data_id);
    let template = template.insert(db).await.map_err(not_written)?;

    let details = format!("Modèle « {} » : {}", template.name, template.prize);
    note(db, &member, "Modèle de giveaway créé", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "template": shown(&template) })).into_response())
}

/// `PUT /giveaways/templates/{template_id}`: what is left out takes its usual
/// value.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::ChangingTemplate).await?;
    let mut template = sent_template(&sent)?;
    let before = Entity::find_by_id(template_id)
        .filter(Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await
        .map_err(not_written)?
        .ok_or_else(|| refused("api.giveaway_template_not_found"))?;
    check(db, &data_id, &template, Some(&before)).await?;
    template.id = Set(before.id);
    let template = template.update(db).await.map_err(not_written)?;

    let details = format!("Modèle « {} » : {}", template.name, template.prize);
    note(db, &member, "Modèle de giveaway modifié", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "template": shown(&template) })).into_response())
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

/// `GET /giveaways/templates`: by name.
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

    let templates: Vec<Value> = rows.iter().map(shown).collect();
    Ok(Json(json!({ "templates": templates })).into_response())
}
