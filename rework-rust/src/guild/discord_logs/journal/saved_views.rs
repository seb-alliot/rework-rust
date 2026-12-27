//! `/logs/views`: the filters and the period of the page of the logs, kept under
//! a name for oneself, for the team or behind a link.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::NaiveDate;
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, Condition};

use super::{LONGEST_VALUE, MOST_VALUES, is_identifier};
use crate::LOGS;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, date_in, length},
};
use entities_settings::log_saved_view::{ActiveModel, Column, Entity, Model};
use guild_core::{access::InGuild, features::sections::Sections};

const MOST_BY_MEMBER: u64 = 50;
const MOST_LISTED: u64 = 200;
const LONGEST_NAME: usize = 60;
const LONGEST_OWNER: usize = 80;
const LONGEST_PRESET: usize = 40;
const TOKEN_BYTES: usize = 18;

const PRIVATE: &str = "private";
const LINK: &str = "link";
const VISIBILITIES: [&str; 3] = [PRIVATE, "team", LINK];
/// The bot only takes the first two: the page also keeps the views of the others.
const SOURCES: [&str; 4] = ["staff", "discord", "audit", "automod"];
const PERIODS: [&str; 4] = ["7", "30", "90", "custom"];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedFilters {
    pub who: Vec<String>,
    pub module: Vec<String>,
    pub channel: Vec<String>,
    pub q: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedPeriod {
    pub preset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// What a view keeps.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewView {
    pub name: String,
    pub visibility: String,
    pub source: String,
    pub preset: String,
    pub filters: SavedFilters,
    pub period: SavedPeriod,
    pub day: Option<String>,
}

/// The fields sent alone change.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ViewChanges {
    pub name: Option<String>,
    pub visibility: Option<String>,
    pub source: Option<String>,
    pub preset: Option<String>,
    pub filters: Option<SavedFilters>,
    pub period: Option<SavedPeriod>,
    #[serde(deserialize_with = "sent_day")]
    pub day: Option<Option<String>>,
}

/// A day sent as `null` takes away the one kept.
fn sent_day<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(field).map(Some)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    pub id: String,
    pub name: String,
    pub visibility: String,
    pub owner_id: String,
    pub owner_name: String,
    pub share_token: Option<String>,
    pub source: String,
    pub preset: String,
    pub filters: SavedFilters,
    pub period: SavedPeriod,
    pub day: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<Model> for SavedView {
    fn from(row: Model) -> Self {
        Self {
            filters: serde_json::from_value(row.filters).unwrap_or_default(),
            period: serde_json::from_value(row.period).unwrap_or_default(),
            created_at: iso_date(&row.created_at),
            updated_at: iso_date(&row.updated_at),
            id: row.id,
            name: row.name,
            visibility: row.visibility,
            owner_id: row.owner_id,
            owner_name: row.owner_name,
            share_token: row.share_token,
            source: row.source,
            preset: row.preset,
            day: row.day,
        }
    }
}

fn is_short_list(values: &[String]) -> bool {
    values.len() <= MOST_VALUES && values.iter().all(|value| length(value) <= LONGEST_VALUE)
}

impl NewView {
    fn is_valid(&self) -> bool {
        let filters = &self.filters;
        let dates = [&self.period.from, &self.period.to];
        let mut dates = dates.into_iter().flatten();
        let day = self.day.as_deref();
        (1..=LONGEST_NAME).contains(&length(self.name.trim()))
            && VISIBILITIES.contains(&self.visibility.as_str())
            && SOURCES.contains(&self.source.as_str())
            && length(&self.preset) <= LONGEST_PRESET
            && is_short_list(&filters.who)
            && is_short_list(&filters.module)
            && is_short_list(&filters.channel)
            && filters.channel.iter().all(|id| is_identifier(id))
            && length(&filters.q) <= LONGEST_VALUE
            && PERIODS.contains(&self.period.preset.as_str())
            && dates.all(|date| date_in(date).is_some())
            && day.is_none_or(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d").is_ok())
    }

    /// The view `row`, once changed.
    fn changed(row: Model, changes: ViewChanges) -> Self {
        let kept = SavedView::from(row);
        Self {
            name: changes.name.unwrap_or(kept.name),
            visibility: changes.visibility.unwrap_or(kept.visibility),
            source: changes.source.unwrap_or(kept.source),
            preset: changes.preset.unwrap_or(kept.preset),
            filters: changes.filters.unwrap_or(kept.filters),
            period: changes.period.unwrap_or(kept.period),
            day: changes.day.unwrap_or(kept.day),
        }
    }

    /// `token`: that of the link the view already has.
    fn row(self, token: Option<String>) -> Result<ActiveModel, Failure> {
        let is_linked = self.visibility == LINK;
        let token = match token.filter(|_| is_linked) {
            None if is_linked => Some(new_token()?),
            token => token,
        };
        let json = |value: Result<_, _>| value.map_err(|_| invalid());
        Ok(ActiveModel {
            name: Set(self.name.trim().to_string()),
            visibility: Set(self.visibility),
            share_token: Set(token),
            source: Set(self.source),
            preset: Set(self.preset.trim().to_string()),
            filters: Set(json(serde_json::to_value(&self.filters))?),
            period: Set(json(serde_json::to_value(&self.period))?),
            day: Set(self.day),
            ..Default::default()
        })
    }
}

fn new_token() -> Result<String, Failure> {
    let mut drawn = [0; TOKEN_BYTES];
    getrandom::fill(&mut drawn).map_err(|why| {
        tracing::error!(%why, "tirage du jeton d'une vue des journaux impossible");
        Failure::refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            &t("api.logs_view_failed"),
        )
    })?;
    Ok(URL_SAFE_NO_PAD.encode(drawn))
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
    Ok(Json(json!({ "views": views })).into_response())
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
    Ok(Json(json!({ "view": view })).into_response())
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
    Ok((StatusCode::CREATED, Json(json!({ "view": view }))).into_response())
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
    Ok(Json(json!({ "view": view })).into_response())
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
