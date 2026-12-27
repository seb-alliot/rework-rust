//! `/analytics/views`: a tab, a period and filters kept under a name, to
//! come back to in one click. Private to their author, or shared with the
//! team.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
};
use sea_orm::TransactionTrait;

use crate::{enter, enter_to_write};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use entities_measures::analytics_saved_view::{ActiveModel, Column, Entity, Model};
use guild_core::{
    access::{InGuild, Own},
    hold_server,
};

const MOST_SHOWN: u64 = 100;
const MOST_PER_MEMBER: u64 = 30;
const LONGEST_NAME: usize = 60;
/// The longest a view is, once written as JSON.
const LONGEST_VIEW: usize = 4000;

#[derive(Deserialize)]
pub struct ViewInPath {
    id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownView<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub name: &'a str,
    pub payload: &'a Value,
    pub shared: bool,
    pub created_at: String,
    pub mine: bool,
}

fn view_as_json<'a>(view: &'a Model, reader_id: &'a str) -> ShownView<'a> {
    ShownView {
        id: &view.id,
        guild_id: &view.guild_id,
        user_id: &view.user_id,
        name: &view.name,
        payload: &view.payload,
        shared: view.shared,
        created_at: iso_date(&view.created_at),
        mine: view.user_id == reader_id,
    }
}

/// `GET /analytics/views`: the member's own views and those shared with the
/// team, the oldest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let reader_id = member.session.user_id.as_str();
    let views = search!(
        Entity =>
        GuildId eq member.guild_id.as_str(),
        or(UserId eq reader_id, Shared eq true),
        asc CreatedAt
    )
    .limit(MOST_SHOWN)
    .all(db)
    .await?;
    let views: Vec<_> = views
        .iter()
        .map(|view| view_as_json(view, reader_id))
        .collect();
    Ok(Json(views).into_response())
}

/// `POST /analytics/views`: open to whoever reads the statistics.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let name = body.get("name").and_then(Value::as_str).unwrap_or_default();
    let name = cut_text(name.trim(), LONGEST_NAME);
    let payload = body
        .get("payload")
        .filter(|payload| payload.is_object() || payload.is_array())
        .filter(|payload| length(&payload.to_string()) <= LONGEST_VIEW);
    let (false, Some(payload)) = (name.is_empty(), payload) else {
        let why = t("api.saved_view_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };

    let reader_id = member.session.user_id.as_str();
    let transaction = db.begin().await?;
    hold_server(&transaction, &member.guild_id).await?;
    let kept = search!(Entity => GuildId eq member.guild_id.as_str(), UserId eq reader_id)
        .into_select()
        .count(&transaction)
        .await?;
    if kept >= MOST_PER_MEMBER {
        let why = tf("api.saved_view_limit", &[MOST_PER_MEMBER]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    let view = ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        user_id: Set(reader_id.to_string()),
        name: Set(name.to_string()),
        payload: Set(payload.clone()),
        shared: Set(body.get("shared").and_then(Value::as_bool) == Some(true)),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(view_as_json(&view, reader_id))).into_response())
}

/// `DELETE /analytics/views/{id}`: the author removes their view, an
/// administrator any of them.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ViewInPath { id }): Path<ViewInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let author: Option<String> = Entity::find_by_id(id.as_str())
        .select_only()
        .column(Column::UserId)
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .into_tuple()
        .one(db)
        .await?;
    let Some(author_id) = author else {
        let why = t("api.saved_view_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    if author_id != member.session.user_id && !member.access.can_manage_settings() {
        let why = t("api.saved_view_author_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    Entity::delete_by_id(id).exec(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
