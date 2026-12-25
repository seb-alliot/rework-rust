//! `GET /welcome-thread`: the thread opened for a newcomer, the steps it
//! goes through and the pages of its menu.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use base::common::web::response::Failure;
use entities_servers::{
    welcome_menu_page as page, welcome_thread_config as thread, welcome_thread_step as step,
};
use guild_core::access::InGuild;

#[derive(Serialize)]
pub struct ConfigAnswer {
    pub config: Value,
}

/// `GET /welcome-thread`. A server that never opened the page gets its line
/// here, with the usual settings.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let saved = match thread::Entity::find_by_id(guild_id).one(db).await? {
        Some(saved) => saved,
        None => {
            // Two requests may write the line at once: the second one
            // changes nothing.
            thread::Entity::insert_many([thread::ActiveModel {
                guild_id: Set(guild_id.to_string()),
                ..Default::default()
            }])
            .on_conflict_do_nothing()
            .exec_without_returning(db)
            .await?;
            thread::Entity::find_by_id(guild_id)
                .one(db)
                .await?
                .ok_or_else(|| {
                    DbErr::RecordNotFound(format!("welcome_thread_configs {guild_id}"))
                })?
        }
    };
    let (steps, pages) = tokio::try_join!(
        step::Entity::find()
            .filter(step::Column::GuildId.eq(guild_id))
            .order_by_asc(step::Column::Order)
            .all(db),
        page::Entity::find()
            .filter(page::Column::GuildId.eq(guild_id))
            .order_by_asc(page::Column::Order)
            .all(db),
    )?;

    let mut shown = shown_thread_settings(&saved);
    shown["steps"] = steps.iter().map(shown_step).collect::<Vec<Value>>().into();
    shown["pages"] = pages.iter().map(shown_page).collect::<Vec<Value>>().into();
    Ok(Json(ConfigAnswer { config: shown }).into_response())
}

fn shown_thread_settings(settings: &thread::Model) -> Value {
    json!({
        "guildId": settings.guild_id,
        "enabled": settings.enabled,
        "channelId": settings.channel_id,
        "threadNameTemplate": settings.thread_name_template,
        "threadMode": settings.thread_mode,
        "autoArchiveMinutes": settings.auto_archive_minutes,
        "typingEnabled": settings.typing_enabled,
        "inactivityDeleteEnabled": settings.inactivity_delete_enabled,
        "inactivityDeleteHours": settings.inactivity_delete_hours,
        "webhookName": settings.webhook_name,
        "webhookAvatarUrl": settings.webhook_avatar_url,
        "menuEnabled": settings.menu_enabled,
        "menuStyle": settings.menu_style,
        "menuPlaceholder": settings.menu_placeholder,
        "embedTitle": settings.embed_title,
        "embedDescription": settings.embed_description,
        "embedColor": settings.embed_color,
        "embedImageUrl": settings.embed_image_url,
        "embedThumbnailUrl": settings.embed_thumbnail_url,
    })
}

fn shown_step(step: &step::Model) -> Value {
    json!({
        "id": step.id,
        "guildId": step.guild_id,
        "order": step.order,
        "content": step.content,
        "name": step.name,
        "avatarUrl": step.avatar_url,
        "delayMs": step.delay_ms,
    })
}

fn shown_page(page: &page::Model) -> Value {
    json!({
        "id": page.id,
        "guildId": page.guild_id,
        "order": page.order,
        "label": page.label,
        "emoji": page.emoji,
        "summary": page.summary,
        "actionType": page.action_type,
        "roleId": page.role_id,
        "roleAction": page.role_action,
        "roleGroup": page.role_group,
        "linkUrl": page.link_url,
        "embedTitle": page.embed_title,
        "embedDescription": page.embed_description,
        "embedColor": page.embed_color,
        "embedImageUrl": page.embed_image_url,
        "embedThumbnailUrl": page.embed_thumbnail_url,
    })
}
