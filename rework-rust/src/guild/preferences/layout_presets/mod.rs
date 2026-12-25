//! `/api/dashboard/guilds/{guild_id}/layout-presets`: the layouts of the home
//! page a member saved under a name, to put back later or to share with a
//! link.
mod answers;

pub use answers::{CreatedPreset, PresetAnswer, PresetsAnswer, ShareTokenAnswer, ShownPreset};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{Condition, TransactionTrait};

use super::{ActiveModel as SettingsChange, Column as SettingsColumn, Entity as Settings};
use base::{
    auth::signed_in::SignedIn,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::now,
        security::crypto::random_text,
        web::{request::JsonBody, response::Failure},
        writing::format::iso_date,
    },
};
use entities_settings::dashboard_layout_preset::{ActiveModel, Column, Entity, Model};
use guild_core::access::Own;

/// The bytes of a share link's token: nobody guesses one.
const TOKEN_BYTES: usize = 24;

#[derive(Deserialize)]
pub struct PresetInPath {
    preset_id: String,
}

#[derive(Deserialize)]
pub struct SharedInPath {
    share_token: String,
}

/// `GET /layout-presets`: the member's own, the latest change first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let presets = kept_by(&engine.db, &member.guild_id, &member.session.user_id).await?;
    let presets: Vec<_> = presets.iter().map(preset_as_json).collect();
    Ok(Json(PresetsAnswer { presets }).into_response())
}

/// The presets `user_id` keeps on this server, the latest change first.
pub async fn kept_by(db: &ADb, guild_id: &str, user_id: &str) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::CreatorId.eq(user_id))
        .order_by_desc(Column::UpdatedAt)
        .all(db)
        .await
}

/// `POST /layout-presets`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let sent = Sent::read(&body)?;
    let is_public = body.get("isPublic").and_then(Value::as_bool);
    let preset = ActiveModel {
        description: Set(Some(sent.description.unwrap_or_default().to_string())),
        is_public: Set(is_public.unwrap_or(false)),
        ..sent.saved_by(&member.guild_id, &member.session.user_id)
    };
    let preset = preset.insert(&engine.db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    created(preset)
}

/// `POST /layout-presets/import`: a preset someone else shared, kept as the
/// member's own and private.
pub async fn import(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let sent = Sent::read(&body)?;
    let preset = ActiveModel {
        description: Set(Some(match sent.description {
            Some(description) => description.to_string(),
            None => t("api.preset_imported").into_owned(),
        })),
        is_public: Set(false),
        ..sent.saved_by(&member.guild_id, &member.session.user_id)
    };
    let preset = preset.insert(&engine.db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    created(preset)
}

/// `DELETE /layout-presets/{preset_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PresetInPath { preset_id }): Path<PresetInPath>,
) -> Result<Response, Failure> {
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(preset_id.as_str()))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::CreatorId.eq(member.session.user_id.as_str()))
        .exec(&engine.db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /layout-presets/{preset_id}/share`: opens the preset to whoever has
/// its link. Sharing again gives the same link.
pub async fn share(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PresetInPath { preset_id }): Path<PresetInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let preset = Entity::find_by_id(preset_id.as_str())
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::CreatorId.eq(member.session.user_id.as_str()))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let token = match preset.share_token.clone() {
        Some(token) => token,
        None => random_text::<TOKEN_BYTES>().ok_or_else(|| {
            let why = t("api.preset_share_unavailable");
            Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
        })?,
    };
    let mut shared: ActiveModel = preset.into();
    shared.share_token = Set(Some(token.clone()));
    shared.is_public = Set(true);
    shared.update(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(ShareTokenAnswer {
        share_token: token.clone(),
        share_url: format!("/?importPreset={token}"),
    })
    .into_response())
}

/// `POST /layout-presets/{preset_id}/apply`: the preset becomes the member's
/// layout on this server. Their own presets and the server's shared ones can
/// be applied.
pub async fn apply(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PresetInPath { preset_id }): Path<PresetInPath>,
) -> Result<Response, Failure> {
    let (guild_id, user_id) = (member.guild_id.as_str(), member.session.user_id.as_str());
    let preset = Entity::find_by_id(preset_id.as_str())
        .filter(Column::GuildId.eq(guild_id))
        .filter(
            Condition::any()
                .add(Column::CreatorId.eq(user_id))
                .add(Column::IsPublic.eq(true)),
        )
        .one(&engine.db)
        .await?
        .ok_or_else(not_found)?;

    let transaction = engine.db.begin().await?;
    super::start_line(&transaction, guild_id, user_id).await?;
    Settings::update_many()
        .set(SettingsChange {
            bento_layout: Set(Some(preset.layout.clone())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(SettingsColumn::GuildId.eq(guild_id))
        .filter(SettingsColumn::UserId.eq(user_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true, "layout": preset.layout })).into_response())
}

/// `GET /api/dashboard/presets/shared/{share_token}`: the preset a share link
/// names, for any signed-in user to import on a server of theirs.
pub async fn read_shared(
    Extension(engine): Extension<AEngine>,
    SignedIn(_): SignedIn,
    Path(SharedInPath { share_token }): Path<SharedInPath>,
) -> Result<Response, Failure> {
    let preset = Entity::find()
        .filter(Column::ShareToken.eq(share_token.as_str()))
        .filter(Column::IsPublic.eq(true))
        .one(&engine.db)
        .await?;
    let Some(preset) = preset else {
        let why = t("api.shared_preset_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok(Json(PresetAnswer {
        preset: preset_as_json(&preset),
    })
    .into_response())
}

/// What a member sends to save a layout.
struct Sent<'a> {
    name: &'a str,
    description: Option<&'a str>,
    layout: &'a Value,
}

impl<'a> Sent<'a> {
    /// Refuses a preset without a name or without a layout.
    fn read(body: &'a Value) -> Result<Self, Failure> {
        let name = body.get("name").and_then(Value::as_str);
        let layout = body.get("layout").filter(|layout| !is_empty(layout));
        let (Some(name), Some(layout)) = (name.filter(|name| !name.is_empty()), layout) else {
            let why = t("api.preset_incomplete");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        };
        let description = body.get("description").and_then(Value::as_str);
        Ok(Self {
            name,
            description: description.filter(|description| !description.is_empty()),
            layout,
        })
    }

    /// The preset to save for its author, without its description.
    fn saved_by(&self, guild_id: &str, user_id: &str) -> ActiveModel {
        ActiveModel {
            guild_id: Set(guild_id.to_string()),
            creator_id: Set(user_id.to_string()),
            name: Set(self.name.to_string()),
            layout: Set(self.layout.clone()),
            ..Default::default()
        }
    }
}

/// What JavaScript takes for no value at all.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty(),
        _ => false,
    }
}

fn created(preset: Model) -> Result<Response, Failure> {
    let answer = CreatedPreset {
        preset: preset_as_json(&preset),
    };
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.preset_not_found"))
}

fn preset_as_json(preset: &Model) -> ShownPreset<'_> {
    ShownPreset {
        id: &preset.id,
        guild_id: &preset.guild_id,
        creator_id: &preset.creator_id,
        name: &preset.name,
        description: preset.description.as_deref(),
        layout: &preset.layout,
        is_public: preset.is_public,
        share_token: preset.share_token.as_deref(),
        created_at: iso_date(&preset.created_at),
        updated_at: iso_date(&preset.updated_at),
    }
}
