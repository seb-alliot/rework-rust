//! `/api/dashboard/guilds/{guild_id}/user-settings`: how the member likes their
//! dashboard. Its layout belongs to the server, its looks follow them
//! everywhere.
pub mod formulaires;
pub mod layout_presets;
mod routes;
mod todo;
pub mod widget;

pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::translation::t;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::TransactionTrait;

use crate::formulaires::DashboardLooks;
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::{now, set_if_present},
        web::{
            request::{JsonBody, keep_sent_null},
            response::{Failure, json_error},
        },
    },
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
    Ok(Json(preferences_as_json(here.as_ref(), latest.as_ref())).into_response())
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
    Entity::update_many()
        .set(ActiveModel {
            bento_layout: set_if_present(layout),
            home_todo_prefs: set_if_present(home_todo.map(Some)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id.as_str()))
        .filter(Column::UserId.eq(user_id.as_str()))
        .exec(&transaction)
        .await?;
    // On every server; without any change, no query is sent.
    Entity::update_many()
        .set(looks)
        .filter(Column::UserId.eq(user_id.as_str()))
        .exec(&transaction)
        .await?;
    let saved = on_server(&transaction, guild_id, user_id).await?;
    transaction.commit().await?;
    let settings = preferences_as_json(saved.as_ref(), saved.as_ref());
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true, "settings": settings })).into_response())
}

/// What the member put aside in the home page's to-do list.
pub async fn home_todo(db: &ADb, guild_id: &str, user_id: &str) -> Result<Value, DbErr> {
    let saved = on_server(db, guild_id, user_id).await?;
    let saved = saved.and_then(|settings| settings.home_todo_prefs);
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
    let saved = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let saved = saved.and_then(|settings| settings.home_todo_prefs);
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
    if on_server(db, guild_id, user_id).await?.is_some() {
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
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .one(db)
        .await
}

/// The last line written on any server: its looks are the member's.
async fn latest<C: ConnectionTrait>(db: &C, user_id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find()
        .filter(Column::UserId.eq(user_id))
        .order_by_desc(Column::UpdatedAt)
        .one(db)
        .await
}

fn appearance_columns(settings: Model) -> ActiveModel {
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

/// Without any saved looks, none are sent: defaults would replace those the
/// member chose on this device.
fn preferences_as_json(here: Option<&Model>, looks: Option<&Model>) -> Value {
    let mut settings = looks.map_or_else(
        || json!({}),
        |looks| {
            json!({
                "themeId": looks.theme_id,
                "customTheme": looks.custom_theme,
                "accentColor": looks.accent_color,
                "sidebarBehavior": looks.sidebar_behavior,
                "compactMode": looks.compact_mode,
                "timezone": looks.timezone,
            })
        },
    );
    let home_todo = here.and_then(|here| here.home_todo_prefs.as_ref());
    settings["bentoLayout"] = json!(here.and_then(|here| here.bento_layout.as_ref()));
    settings["homeTodoPrefs"] = todo::normalized(home_todo.unwrap_or(&Value::Null));
    settings
}
