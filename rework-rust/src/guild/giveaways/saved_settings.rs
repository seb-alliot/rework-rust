//! `/giveaways/config/presets`: the configurations of the draws saved under
//! a name, which the page applies again in one click.
use runique::prelude::serde_json::{Value, json};
use runique::{db::sql_dialect::like_pattern, prelude::*, translation::t};

use super::{Doing, appearance, enter, note, settings};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::now,
        format::iso_date,
        request::JsonBody,
        response::Failure,
        sent_values::{length, text},
    },
    entities::giveaway_config_preset::{ActiveModel, Column, Entity, Model},
    guild::access::{InGuild, Own},
};

const LONGEST_NAME: usize = 80;

#[derive(Deserialize)]
pub struct SavedInPath {
    preset_id: String,
}

/// A saved configuration. Its settings are read again rather than served as
/// stored: what no longer passes the checks of today disappears here.
fn shown(saved: &Model) -> Value {
    json!({
        "id": saved.id,
        "guildId": saved.guild_id,
        "name": saved.name,
        "settings": appearance::kept_settings(&saved.settings),
        "createdAt": iso_date(&saved.created_at),
        "updatedAt": iso_date(&saved.updated_at),
    })
}

/// `GET /giveaways/config/presets`: the latest changed first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;

    let saved = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::UpdatedAt)
        .all(db)
        .await?;

    let saved: Vec<Value> = saved.iter().map(shown).collect();
    Ok(Json(json!({ "presets": saved })).into_response())
}

/// The bot answers 400 to whatever keeps a saved configuration from being
/// changed, the database included.
fn refused(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

/// The name sent, checked.
fn name_in(body: &Value) -> Result<&str, Failure> {
    if !body.is_object() && !body.is_array() {
        return Err(refused("api.request_body_invalid"));
    }
    let name = text(body.get("name"));
    if name.is_empty() || length(name) > LONGEST_NAME {
        return Err(refused("api.giveaway_saved_settings_name_invalid"));
    }
    Ok(name)
}

fn not_added(cause: DbErr) -> Failure {
    tracing::error!(error = %cause, "sauvegarde de configuration giveaway non créée");
    refused("api.giveaway_saved_settings_not_added")
}

/// `POST /giveaways/config/presets`: `{ name, settings? }`. Without
/// `settings`, keeps the ones in force.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::ChangingSettings).await?;
    let name = name_in(&body)?;
    let sent = body
        .get("settings")
        .filter(|sent| sent.is_object() || sent.is_array());
    let settings = match sent {
        Some(sent) => appearance::kept_settings(sent),
        None => {
            let in_force = settings::in_force(&engine, &member.guild_id).await;
            appearance::kept_settings(&in_force.map_err(not_added)?.0)
        }
    };
    let same_name = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::Name.ilike(like_pattern("", name, "")))
        .count(db)
        .await
        .map_err(not_added)?;
    if same_name > 0 {
        return Err(refused("api.giveaway_saved_settings_name_taken"));
    }

    let saved = ActiveModel {
        guild_id: Set(data_id),
        name: Set(name.to_string()),
        settings: Set(Value::Object(settings)),
        ..Default::default()
    };
    let saved = saved.insert(db).await.map_err(not_added)?;

    let details = format!("Sauvegarde « {} »", saved.name);
    let action = "Sauvegarde de configuration giveaway créée";
    note(db, &member, action, &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "preset": shown(&saved) })).into_response())
}

fn not_changed(cause: DbErr) -> Failure {
    tracing::error!(error = %cause, "sauvegarde de configuration giveaway non modifiée");
    refused("api.giveaway_saved_settings_not_changed")
}

/// `PUT /giveaways/config/presets/{preset_id}`: `{ name, settings? }`.
/// Without `settings`, only the name changes.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SavedInPath { preset_id }): Path<SavedInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::ChangingSettings).await?;

    let name = name_in(&body)?;
    let settings = body
        .get("settings")
        .filter(|sent| sent.is_object() || sent.is_array());

    let of_server = || Entity::find().filter(Column::GuildId.eq(data_id.as_str()));
    let known = of_server()
        .filter(Column::Id.eq(preset_id.as_str()))
        .one(db)
        .await
        .map_err(not_changed)?;
    if known.is_none() {
        return Err(refused("api.giveaway_saved_settings_missing"));
    }
    let same_name = of_server()
        .filter(Column::Name.ilike(like_pattern("", name, "")))
        .filter(Column::Id.ne(preset_id.as_str()))
        .count(db)
        .await
        .map_err(not_changed)?;
    if same_name > 0 {
        return Err(refused("api.giveaway_saved_settings_name_taken"));
    }

    let mut changed = ActiveModel {
        id: Set(preset_id),
        name: Set(name.to_string()),
        updated_at: Set(now()),
        ..Default::default()
    };
    if let Some(settings) = settings {
        changed.settings = Set(Value::Object(appearance::kept_settings(settings)));
    }
    let saved = changed.update(db).await.map_err(not_changed)?;

    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "preset": shown(&saved) })).into_response())
}

/// `DELETE /giveaways/config/presets/{preset_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SavedInPath { preset_id }): Path<SavedInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::RemovingSettings).await?;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(preset_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.giveaway_saved_settings_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}
