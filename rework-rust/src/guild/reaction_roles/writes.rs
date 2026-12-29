//! What the dashboard changes of the menus of roles: `POST /reaction-roles`, then
//! `PATCH`, `DELETE` and `POST …/republish` at `/reaction-roles/{menu_id}`.
use runique::sea_orm::ActiveValue::Unchanged;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    bad_request, enter, message, new_roles,
    sent_menu::{SentButton, SentMenu, menu_in},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::{db::set_if_present, whole_row::whole_row};
use base_discord::{
    requests::messages,
    server_content::{choices::are_of_server, server},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use entities_community_life::reaction_role_menu::{ActiveModel, Entity, Model};
use guild_core::{
    access::{Doing, InGuild, Own},
    role_grants::check_may_give,
};

#[derive(Deserialize)]
pub struct MenuInPath {
    menu_id: String,
}

/// `POST /reaction-roles`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let menu = create(&engine, &member, &body).await?;
    Ok(Json(json!({ "menu": whole_row(&menu) })).into_response())
}

/// `PATCH /reaction-roles/{menu_id}`: what is sent, the rest staying as it is.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MenuInPath { menu_id }): Path<MenuInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let menu = change(&engine, &member, &menu_id, &body).await?;
    Ok(Json(json!({ "menu": whole_row(&menu) })).into_response())
}

/// `POST /reaction-roles/{menu_id}/republish`.
pub async fn publish_again(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MenuInPath { menu_id }): Path<MenuInPath>,
) -> Result<Response, Failure> {
    let answer = republish(&engine, &member, &menu_id).await?;
    Ok(Json(answer).into_response())
}

/// `DELETE /reaction-roles/{menu_id}`.
pub async fn delete(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MenuInPath { menu_id }): Path<MenuInPath>,
) -> Result<Response, Failure> {
    remove(&engine, &member, &menu_id).await?;
    Ok(Json(json!({ "success": true })).into_response())
}

/// Saves the menu `sent`, makes the roles it lacks, and posts it.
pub async fn create(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Model, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    publish_new(engine, member, sent).await
}

/// [`create`] whatever the module and its rights: who calls checks what it needs.
pub async fn publish_new(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<Model, Failure> {
    let sent = menu_in(sent)?;
    let SentMenu {
        title: Some(title),
        channel_id: Some(channel_id),
        buttons: Some(mut buttons),
        ..
    } = sent
    else {
        return Err(bad_request("api.role_menu_incomplete"));
    };
    check_choices(member, Some(&channel_id), &buttons).await?;
    new_roles::make(engine, member, &mut buttons).await?;

    let menu = ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        channel_id: Set(channel_id),
        title: Set(title),
        options: Set(saved(buttons)),
        button_mode: set_if_present(sent.mode.map(str::to_string)),
        description: Set(sent.description.flatten()),
        show_counts: Set(sent.shows_counts.unwrap_or(false)),
        embed_color: Set(sent.color.flatten()),
        ..<ActiveModel as Default>::default()
    };
    let menu = menu.insert(&engine.db).await?;
    let menu = message::publish(engine, menu).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(menu)
}

/// Changes the menu, then writes its message again. In another channel, it is posted
/// there and the first one is removed: two of them would give the same roles.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    menu_id: &str,
    sent: &Value,
) -> Result<Model, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    if !is_truthy(sent) {
        return Err(bad_request("api.request_body_invalid"));
    }
    let mut sent = menu_in(sent)?;
    let menu = menu_of(engine, member, menu_id).await?;
    let moved_to = sent.channel_id.take().filter(|id| *id != menu.channel_id);
    let mut buttons = sent.buttons.take();
    let picked = buttons.as_deref().unwrap_or_default();
    check_choices(member, moved_to.as_deref(), picked).await?;
    if let Some(buttons) = &mut buttons {
        new_roles::make(engine, member, buttons).await?;
    }

    let mut changes = ActiveModel {
        id: Unchanged(menu.id.clone()),
        title: set_if_present(sent.title),
        options: set_if_present(buttons.map(saved)),
        button_mode: set_if_present(sent.mode.map(str::to_string)),
        description: set_if_present(sent.description),
        show_counts: set_if_present(sent.shows_counts),
        embed_color: set_if_present(sent.color),
        ..<ActiveModel as Default>::default()
    };
    let has_moved = moved_to.is_some();
    if let Some(channel_id) = moved_to {
        changes.channel_id = Set(channel_id);
        changes.message_id = Set(None);
    }
    let changed = if changes.is_changed() {
        changes.update(db).await?
    } else {
        menu.clone()
    };
    // Forgotten in the database first: the bot would take its removal for the staff's.
    if has_moved {
        remove_message(&menu).await;
    }
    let menu = message::publish(engine, changed).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(menu)
}

/// Puts back the message of a menu someone removed from Discord. Gives the menu and
/// `messageStatus`: `ok`, `missing`, or `unknown` when Discord doesn't say.
pub async fn republish(
    engine: &AEngine,
    member: &InGuild,
    menu_id: &str,
) -> Result<Value, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    let menu = menu_of(engine, member, menu_id).await?;
    let menu = message::publish(engine, menu).await;
    forget_server_at_once(engine, &member.guild_id).await;
    let status = message_status(&menu).await;
    Ok(json!({ "menu": whole_row(&menu), "messageStatus": status }))
}

/// Deletes the menu, which stops its buttons at once, then its message.
pub async fn remove(engine: &AEngine, member: &InGuild, menu_id: &str) -> Result<(), Failure> {
    enter(&engine.db, member, Doing::Removing).await?;
    let menu = menu_of(engine, member, menu_id).await?;
    menu.clone().delete(&engine.db).await?;
    remove_message(&menu).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

async fn menu_of(engine: &AEngine, member: &InGuild, menu_id: &str) -> Result<Model, Failure> {
    let guild_id = member.guild_id.as_str();
    let menu = search!(Entity => Id eq menu_id, GuildId eq guild_id)
        .first(&engine.db)
        .await?;
    menu.ok_or_else(|| {
        let why = t("api.role_menu_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })
}

/// Refuses a role the member could not give themselves, as the bot gives it for them,
/// and a channel of another server.
async fn check_choices(
    member: &InGuild,
    channel_id: Option<&str>,
    buttons: &[SentButton],
) -> Result<(), Failure> {
    let roles: Vec<&str> = buttons
        .iter()
        .map(|button| button.role_id.as_str())
        .collect();
    check_may_give(member, &roles).await?;
    if are_of_server(&member.guild_id, channel_id.as_slice(), &[]).await? {
        return Ok(());
    }
    Err(bad_request("api.choice_not_on_server"))
}

fn saved(buttons: Vec<SentButton>) -> Value {
    buttons.into_iter().map(SentButton::saved).collect()
}

/// A message that stays gives nothing any more: its menu is gone, or elsewhere.
async fn remove_message(menu: &Model) {
    let Some(message_id) = menu.message_id.as_deref().filter(|id| !id.is_empty()) else {
        return;
    };
    if let Err(error) = messages::remove(&menu.channel_id, message_id, "").await {
        tracing::warn!(%error, menu_id = %menu.id, "ancien message du menu de rôles non supprimé");
    }
}

async fn message_status(menu: &Model) -> &'static str {
    let Some(message_id) = menu.message_id.as_deref() else {
        return "missing";
    };
    let server = server::server(&menu.guild_id).await;
    if let Ok(server) = &server
        && let Some(server) = &**server
        && server.channel(&menu.channel_id).is_none()
    {
        return "missing";
    }
    match messages::is_there(&menu.channel_id, message_id).await {
        Ok(true) => "ok",
        Ok(false) => "missing",
        Err(_) => "unknown",
    }
}
