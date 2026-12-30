//! `/giveaways/templates`: the draws kept ready to run again.
mod checking;

use runique::prelude::Serialize;
use runique::prelude::serde_json::Map;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{
    Doing, appearance, enter,
    entry_conditions::{self, EntryCondition},
    note,
};
use crate::formulaires::GiveawayTemplate;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use checking::{Before, check};
use entities_community_life::giveaway_template::{ActiveModel, Column, Entity, Model};
use entities_games::rpg_item as item;
use guild_core::{
    access::{InGuild, Own},
    hold_server,
    network::data_server_of,
};

#[derive(Deserialize)]
pub struct TemplateInPath {
    template_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTemplate<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub prize: &'a str,
    pub description: Option<&'a str>,
    pub winner_count: i32,
    pub duration_minutes: i32,
    pub channel_id: Option<&'a str>,
    pub rpg_xp: i32,
    pub rpg_coins: i32,
    pub rpg_item_id: Option<&'a str>,
    pub need_validation: bool,
    pub ignore_bonuses: bool,
    pub conditions: Option<Vec<EntryCondition<'a>>>,
    pub create_discord_event: bool,
    pub style_overrides: Map<String, Value>,
    pub preset_id: Option<&'a str>,
}

/// A template as the page reads it. What it stores is read again as the bot
/// reads it: a condition or a look that can no longer be used is left out.
pub fn template_as_json(row: &Model) -> ShownTemplate<'_> {
    let conditions = row.conditions.as_ref().filter(|stored| !stored.is_null());
    let look = row.style_overrides.as_ref().unwrap_or(&Value::Null);
    ShownTemplate {
        id: &row.id,
        guild_id: &row.guild_id,
        name: &row.name,
        prize: &row.prize,
        description: row.description.as_deref(),
        winner_count: row.winner_count,
        duration_minutes: row.duration_minutes,
        channel_id: row.channel_id.as_deref(),
        rpg_xp: row.rpg_xp,
        rpg_coins: row.rpg_coins,
        rpg_item_id: row.rpg_item_id.as_deref(),
        need_validation: row.need_validation,
        ignore_bonuses: row.ignore_bonuses,
        conditions: conditions.map(entry_conditions::usable),
        create_discord_event: row.create_discord_event,
        style_overrides: appearance::usable_appearance(look),
        preset_id: row.preset_id.as_deref(),
    }
}

/// The bot answers 400 to whatever keeps a template from being written.
fn refused(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

fn not_written(cause: DbErr) -> Failure {
    tracing::error!(error = %cause, "modèle de giveaway non enregistré");
    refused("api.giveaway_template_not_written")
}

/// What the page sends of a template, checked.
fn sent_template(sent: &Value) -> Result<ActiveModel, Failure> {
    if !sent.is_object() && !sent.is_array() {
        return Err(refused("api.request_body_invalid"));
    }
    let template = GiveawayTemplate::read(sent)?;
    // None: the template follows the conditions of the server.
    let conditions = match sent.get("conditions").filter(|sent| !sent.is_null()) {
        None => None,
        Some(sent) => match entry_conditions::usable_conditions(sent) {
            (conditions, 0) => Some(json!(conditions)),
            (_, refused) => {
                let refused = refused.to_string();
                let why = tf("api.giveaway_conditions_invalid", &[&refused]);
                return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
            }
        },
    };
    let look = sent.get("styleOverrides").unwrap_or(&Value::Null);
    Ok(ActiveModel {
        conditions: Set(conditions),
        style_overrides: Set(Some(Value::Object(appearance::usable_appearance(look)))),
        ..template
    })
}

#[derive(Serialize)]
pub struct TemplateAnswer<'a> {
    pub template: ShownTemplate<'a>,
}

/// `POST /giveaways/templates`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::ChangingTemplate).await?;
    let item_data_id = data_server_of(db, &member.guild_id, item::Entity).await;
    let mut template = sent_template(&sent)?;
    let transaction = db.begin().await.map_err(not_written)?;
    hold_server(&transaction, &data_id)
        .await
        .map_err(not_written)?;
    check(&transaction, &data_id, &item_data_id, &template, None).await?;
    template.guild_id = Set(data_id);
    let template = template.insert(&transaction).await.map_err(not_written)?;
    transaction.commit().await.map_err(not_written)?;

    let details = format!("Modèle « {} » : {}", template.name, template.prize);
    note(db, &member, "Modèle de giveaway créé", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(TemplateAnswer {
        template: template_as_json(&template),
    })
    .into_response())
}

#[derive(Serialize)]
pub struct ChangeTemplateAnswer<'a> {
    pub template: ShownTemplate<'a>,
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
    let item_data_id = data_server_of(db, &member.guild_id, item::Entity).await;
    let mut template = sent_template(&sent)?;
    let transaction = db.begin().await.map_err(not_written)?;
    hold_server(&transaction, &data_id)
        .await
        .map_err(not_written)?;
    let before = search!(Entity => Id eq template_id, GuildId eq data_id.as_str())
        .into_select()
        .into_partial_model::<Before>()
        .one(&transaction)
        .await
        .map_err(not_written)?
        .ok_or_else(|| refused("api.giveaway_template_not_found"))?;
    check(
        &transaction,
        &data_id,
        &item_data_id,
        &template,
        Some(&before),
    )
    .await?;
    template.id = Set(before.id);
    let template = template.update(&transaction).await.map_err(not_written)?;
    transaction.commit().await.map_err(not_written)?;

    let details = format!("Modèle « {} » : {}", template.name, template.prize);
    note(db, &member, "Modèle de giveaway modifié", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(ChangeTemplateAnswer {
        template: template_as_json(&template),
    })
    .into_response())
}

/// `DELETE /giveaways/templates/{template_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member, Doing::RemovingTemplate).await?;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(template_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(&engine.db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.giveaway_template_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

#[derive(Serialize)]
pub struct TemplatesAnswer<'a> {
    pub templates: Vec<ShownTemplate<'a>>,
}

/// `GET /giveaways/templates`: by name.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member, Doing::Reading).await?;

    let rows = search!(Entity => GuildId eq data_id, asc Name)
        .all(&engine.db)
        .await?;

    let templates: Vec<_> = rows.iter().map(template_as_json).collect();
    Ok(Json(TemplatesAnswer { templates }).into_response())
}
