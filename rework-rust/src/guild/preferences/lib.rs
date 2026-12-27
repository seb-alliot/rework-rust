//! `/api/dashboard/guilds/{guild_id}/user-settings`: how the member likes their
//! dashboard. Its layout belongs to the server, its looks follow them
//! everywhere.
pub mod formulaires;
pub mod layout_presets;
mod routes;
mod todo;
pub mod widget;

pub use routes::routes;
use runique::prelude::serde_json::{self, Value};
use runique::translation::t;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{DerivePartialModel, TransactionTrait};

use crate::formulaires::DashboardLooks;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{now, set_if_present};
use base_web::{
    request::{JsonBody, keep_sent_null},
    response::{Failure, json_error},
};
use entities_settings::dashboard_user_settings::{ActiveModel, Column, Entity, Model};
use guild_core::access::Own;

/// What a write changes for this server, beside the looks (`DashboardLooks`): the
/// fields it sends, the others stay.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Changes {
    /// `null` goes back to the usual one.
    #[serde(deserialize_with = "keep_sent_null")]
    bento_layout: Option<Value>,
    #[serde(deserialize_with = "keep_sent_null")]
    home_todo_prefs: Option<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let user_id = &member.session.user_id;
    let (here, latest) = tokio::try_join!(
        on_server(&engine.db, &member.guild_id, user_id),
        latest(&engine.db, user_id),
    )?;
    let looks = latest.as_ref().map(Looks::shown);
    Ok(Json(ShownPreferences::of(here.as_ref(), looks)).into_response())
}

pub async fn save_preferences(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let looks = DashboardLooks::read(&body);
    let (Ok(looks), Ok(changes)) = (looks, serde_json::from_value::<Changes>(body)) else {
        return Ok(json_error(
            StatusCode::BAD_REQUEST,
            &t("api.preferences_invalid"),
        ));
    };
    let (guild_id, user_id) = (&member.guild_id, &member.session.user_id);
    let transaction = engine.db.begin().await?;
    start_line(&transaction, guild_id, user_id).await?;
    let layout = changes.bento_layout;
    let layout = layout.map(|layout| Some(layout).filter(|layout| !layout.is_null()));
    let home_todo = changes.home_todo_prefs.as_ref().map(todo::normalized);
    // On every server; without any change, no query is sent.
    Entity::update_many()
        .set(looks)
        .filter(Column::UserId.eq(user_id.as_str()))
        .exec(&transaction)
        .await?;
    // Last: the line it gives back is the one saved.
    let saved = Entity::update_many()
        .set(ActiveModel {
            bento_layout: set_if_present(layout),
            home_todo_prefs: set_if_present(home_todo.map(Some)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id.as_str()))
        .filter(Column::UserId.eq(user_id.as_str()))
        .exec_with_returning(&transaction)
        .await?;
    let saved = saved.first();
    transaction.commit().await?;
    let settings = ShownPreferences::of(saved, saved.map(ShownLooks::from));
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(SavedAnswer { ok: true, settings }).into_response())
}

/// What the member put aside in the home page's to-do list.
pub async fn home_todo(db: &ADb, guild_id: &str, user_id: &str) -> Result<Value, DbErr> {
    let saved = line_of(guild_id, user_id)
        .select_only()
        .column(Column::HomeTodoPrefs)
        .into_tuple::<Option<Value>>()
        .one(db)
        .await?
        .flatten();
    Ok(todo::normalized(&saved.unwrap_or_default()))
}

/// Changes what the member put aside there, starting from what is saved by then.
pub async fn change_home_todo(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    change: impl FnOnce(Value) -> Value + Send,
) -> Result<(), DbErr> {
    let transaction = engine.db.begin().await?;
    start_line(&transaction, guild_id, user_id).await?;
    let saved = line_of(guild_id, user_id)
        .select_only()
        .column(Column::HomeTodoPrefs)
        .lock_exclusive()
        .into_tuple::<Option<Value>>()
        .one(&transaction)
        .await?
        .flatten();
    let changed = todo::normalized(&change(todo::normalized(&saved.unwrap_or_default())));
    Entity::update_many()
        .set(ActiveModel {
            home_todo_prefs: Set(Some(changed)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}

/// Gives the member a line on the server when they have none.
async fn start_line<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    user_id: &str,
) -> Result<(), DbErr> {
    if line_of(guild_id, user_id).count(db).await? > 0 {
        return Ok(());
    }
    // The new line is the latest one: it must wear the same looks.
    let looks = latest(db, user_id)
        .await?
        .map_or_else(Default::default, appearance_columns);
    Entity::insert_many([ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        updated_at: Set(now()),
        ..looks
    }])
    .on_conflict_do_nothing_on([Column::GuildId, Column::UserId])
    .exec_without_returning(db)
    .await?;
    Ok(())
}

async fn on_server<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    user_id: &str,
) -> Result<Option<Model>, DbErr> {
    line_of(guild_id, user_id).one(db).await
}

fn line_of(guild_id: &str, user_id: &str) -> Select<Entity> {
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
}

/// The looks of the dashboard, which follow the member on every server.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Looks {
    theme_id: String,
    custom_theme: Option<Value>,
    accent_color: String,
    sidebar_behavior: String,
    compact_mode: bool,
    timezone: Option<String>,
}

impl Looks {
    fn shown(&self) -> ShownLooks<'_> {
        ShownLooks {
            theme_id: &self.theme_id,
            custom_theme: self.custom_theme.as_ref(),
            accent_color: &self.accent_color,
            sidebar_behavior: &self.sidebar_behavior,
            compact_mode: self.compact_mode,
            timezone: self.timezone.as_deref(),
        }
    }
}

/// The last line written on any server: its looks are the member's.
async fn latest<C: ConnectionTrait>(db: &C, user_id: &str) -> Result<Option<Looks>, DbErr> {
    Entity::find()
        .filter(Column::UserId.eq(user_id))
        .order_by_desc(Column::UpdatedAt)
        .into_partial_model::<Looks>()
        .one(db)
        .await
}

fn appearance_columns(settings: Looks) -> ActiveModel {
    ActiveModel {
        theme_id: Set(settings.theme_id),
        custom_theme: Set(settings.custom_theme),
        accent_color: Set(settings.accent_color),
        sidebar_behavior: Set(settings.sidebar_behavior),
        compact_mode: Set(settings.compact_mode),
        timezone: Set(settings.timezone),
        ..Default::default()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownPreferences<'a> {
    /// Without any saved looks, none are sent: defaults would replace those the
    /// member chose on this device.
    #[serde(flatten)]
    looks: Option<ShownLooks<'a>>,
    bento_layout: Option<&'a Value>,
    home_todo_prefs: Value,
}

impl<'a> ShownPreferences<'a> {
    fn of(here: Option<&'a Model>, looks: Option<ShownLooks<'a>>) -> Self {
        let home_todo = here.and_then(|here| here.home_todo_prefs.as_ref());
        Self {
            looks,
            bento_layout: here.and_then(|here| here.bento_layout.as_ref()),
            home_todo_prefs: todo::normalized(home_todo.unwrap_or(&Value::Null)),
        }
    }
}

/// The looks of a line, as they are sent.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownLooks<'a> {
    theme_id: &'a str,
    custom_theme: Option<&'a Value>,
    accent_color: &'a str,
    sidebar_behavior: &'a str,
    compact_mode: bool,
    timezone: Option<&'a str>,
}

impl<'a> From<&'a Model> for ShownLooks<'a> {
    fn from(settings: &'a Model) -> Self {
        Self {
            theme_id: &settings.theme_id,
            custom_theme: settings.custom_theme.as_ref(),
            accent_color: &settings.accent_color,
            sidebar_behavior: &settings.sidebar_behavior,
            compact_mode: settings.compact_mode,
            timezone: settings.timezone.as_deref(),
        }
    }
}

#[derive(Serialize)]
struct SavedAnswer<'a> {
    ok: bool,
    settings: ShownPreferences<'a>,
}
