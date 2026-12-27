//! `/logs/views`: the filters and the period of the page of the logs, kept under
//! a name for oneself, for the team or behind a link.
mod view;

use runique::{
    prelude::{
        serde_json::{self, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue::Unchanged, Condition};

pub use self::view::{NewView, SavedFilters, SavedPeriod, SavedView, ViewChanges};
use crate::LOGS;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_settings::log_saved_view::{ActiveModel, Column, Entity, Model};
use guild_core::{access::InGuild, features::sections::Sections};

const MOST_BY_MEMBER: u64 = 50;
const MOST_LISTED: u64 = 200;
const LONGEST_OWNER: usize = 80;

const PRIVATE: &str = "private";
const LINK: &str = "link";

#[derive(Serialize)]
struct Views {
    views: Vec<SavedView>,
}

#[derive(Serialize)]
struct OneView {
    view: SavedView,
}

fn invalid() -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t("api.logs_view_invalid"))
}

fn unknown() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.logs_view_unknown"))
}

/// The views of the member, and those of the others they may read.
pub async fn list(db: &ADb, guild_id: &str, user_id: &str) -> Result<Vec<SavedView>, DbErr> {
    let readable = Condition::any()
        .add(Column::OwnerId.eq(user_id))
        .add(Column::Visibility.ne(PRIVATE));
    let rows = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(readable)
        .order_by_desc(Column::UpdatedAt)
        .limit(MOST_LISTED)
        .all(db)
        .await?;
    Ok(rows.into_iter().map(SavedView::from).collect())
}

pub async fn create(db: &ADb, member: &InGuild, view: NewView) -> Result<SavedView, Failure> {
    if !view.is_valid() {
        return Err(invalid());
    }
    let (guild_id, session) = (member.guild_id.as_str(), &member.session);
    let kept = search!(Entity => GuildId eq guild_id, OwnerId eq (session.user_id.as_str()));
    if kept.count(db).await? >= MOST_BY_MEMBER {
        let why = t("api.logs_views_full");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    let owner = format!("{} ({})", session.username, session.user_id);
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        owner_id: Set(session.user_id.clone()),
        owner_name: Set(cut_text(&owner, LONGEST_OWNER).to_string()),
        ..view.row(None)?
    };
    Ok(row.insert(db).await?.into())
}

/// The view `id`, for who may change it: its owner, or an administrator.
async fn own(db: &ADb, member: &InGuild, id: &str) -> Result<Model, Failure> {
    let guild_id = member.guild_id.as_str();
    let row = search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await?;
    let is_owner = |row: &Model| row.owner_id == member.session.user_id;
    let row = row.filter(|row| row.visibility != PRIVATE || is_owner(row));
    let row = row.ok_or_else(unknown)?;
    if is_owner(&row) || member.access.can_manage_settings() {
        Ok(row)
    } else {
        let why = t("api.logs_view_not_theirs");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

pub async fn update(
    db: &ADb,
    member: &InGuild,
    id: &str,
    changes: ViewChanges,
) -> Result<SavedView, Failure> {
    let row = own(db, member, id).await?;
    let (id, token) = (row.id.clone(), row.share_token.clone());
    let view = NewView::changed(row, changes);
    if !view.is_valid() {
        return Err(invalid());
    }
    let row = ActiveModel {
        id: Unchanged(id),
        ..view.row(token)?
    };
    Ok(row.update(db).await?.into())
}

/// The view a link opens, on its own server only.
pub async fn shared(db: &ADb, guild_id: &str, token: &str) -> Result<Option<SavedView>, DbErr> {
    let row = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::ShareToken.eq(token))
        .filter(Column::Visibility.eq(LINK))
        .one(db)
        .await?;
    Ok(row.map(SavedView::from))
}

async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    Sections::to_see(db, member, LOGS).await.map(|_| ())
}

/// `GET /logs/views`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let views = list(&engine.db, &member.guild_id, &member.session.user_id).await?;
    Ok(Json(Views { views }).into_response())
}

/// `GET /logs/views/shared/{token}`
pub async fn read_shared(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, token)): Path<(String, String)>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let view = shared(&engine.db, &member.guild_id, &token).await?;
    let view = view.ok_or_else(unknown)?;
    Ok(Json(OneView { view }).into_response())
}

/// `POST /logs/views`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let view = serde_json::from_value(sent).map_err(|_| invalid())?;
    let view = create(&engine.db, &member, view).await?;
    Ok((StatusCode::CREATED, Json(OneView { view })).into_response())
}

/// `PATCH /logs/views/{view_id}`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, id)): Path<(String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    if sent.as_object().is_none_or(serde_json::Map::is_empty) {
        return Err(invalid());
    }
    let changes = serde_json::from_value(sent).map_err(|_| invalid())?;
    let view = update(&engine.db, &member, &id, changes).await?;
    Ok(Json(OneView { view }).into_response())
}

/// `DELETE /logs/views/{view_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let view = own(&engine.db, &member, &id).await?;
    view.delete(&engine.db).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
