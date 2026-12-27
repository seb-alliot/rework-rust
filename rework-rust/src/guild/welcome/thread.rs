//! `GET /welcome-thread`: the thread opened for a newcomer, the steps it
//! goes through and the pages of its menu.
use runique::prelude::Serialize;
use runique::prelude::*;
use sea_orm::sea_query::OnConflict;

use super::enter;
use base_web::response::Failure;
use entities_servers::{
    welcome_menu_page as page, welcome_thread_config as thread, welcome_thread_step as step,
};
use guild_core::access::InGuild;

#[derive(Serialize)]
struct ConfigAnswer<'a> {
    config: ShownThread<'a>,
}

#[derive(Serialize)]
struct ShownThread<'a> {
    #[serde(flatten)]
    settings: ShownThreadSettings<'a>,
    steps: Vec<ShownStep<'a>>,
    pages: Vec<ShownPage<'a>>,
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
    let (saved, steps, pages) = tokio::try_join!(
        thread::Entity::find_by_id(guild_id).one(db),
        step::Entity::find()
            .filter(step::Column::GuildId.eq(guild_id))
            .order_by_asc(step::Column::Order)
            .all(db),
        page::Entity::find()
            .filter(page::Column::GuildId.eq(guild_id))
            .order_by_asc(page::Column::Order)
            .all(db),
    )?;
    let saved = match saved {
        Some(saved) => saved,
        None => {
            // Two requests may write the line at once: the second one changes
            // nothing, and gets the line of the first.
            thread::Entity::insert(thread::ActiveModel {
                guild_id: Set(guild_id.to_string()),
                ..Default::default()
            })
            .on_conflict(
                OnConflict::column(thread::Column::GuildId)
                    .update_column(thread::Column::GuildId)
                    .to_owned(),
            )
            .exec_with_returning(db)
            .await?
        }
    };

    let config = ShownThread {
        settings: shown_thread_settings(&saved),
        steps: steps.iter().map(shown_step).collect(),
        pages: pages.iter().map(shown_page).collect(),
    };
    Ok(Json(ConfigAnswer { config }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownThreadSettings<'a> {
    guild_id: &'a str,
    enabled: bool,
    channel_id: Option<&'a str>,
    thread_name_template: &'a str,
    thread_mode: &'a str,
    auto_archive_minutes: i32,
    typing_enabled: bool,
    inactivity_delete_enabled: bool,
    inactivity_delete_hours: i32,
    webhook_name: &'a str,
    webhook_avatar_url: Option<&'a str>,
    menu_enabled: bool,
    menu_style: &'a str,
    menu_placeholder: &'a str,
    embed_title: &'a str,
    embed_description: &'a str,
    embed_color: &'a str,
    embed_image_url: Option<&'a str>,
    embed_thumbnail_url: Option<&'a str>,
}

fn shown_thread_settings(settings: &thread::Model) -> ShownThreadSettings<'_> {
    ShownThreadSettings {
        guild_id: &settings.guild_id,
        enabled: settings.enabled,
        channel_id: settings.channel_id.as_deref(),
        thread_name_template: &settings.thread_name_template,
        thread_mode: &settings.thread_mode,
        auto_archive_minutes: settings.auto_archive_minutes,
        typing_enabled: settings.typing_enabled,
        inactivity_delete_enabled: settings.inactivity_delete_enabled,
        inactivity_delete_hours: settings.inactivity_delete_hours,
        webhook_name: &settings.webhook_name,
        webhook_avatar_url: settings.webhook_avatar_url.as_deref(),
        menu_enabled: settings.menu_enabled,
        menu_style: &settings.menu_style,
        menu_placeholder: &settings.menu_placeholder,
        embed_title: &settings.embed_title,
        embed_description: &settings.embed_description,
        embed_color: &settings.embed_color,
        embed_image_url: settings.embed_image_url.as_deref(),
        embed_thumbnail_url: settings.embed_thumbnail_url.as_deref(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownStep<'a> {
    id: &'a str,
    guild_id: &'a str,
    order: i32,
    content: &'a str,
    name: Option<&'a str>,
    avatar_url: Option<&'a str>,
    delay_ms: i32,
}

fn shown_step(step: &step::Model) -> ShownStep<'_> {
    ShownStep {
        id: &step.id,
        guild_id: &step.guild_id,
        order: step.order,
        content: &step.content,
        name: step.name.as_deref(),
        avatar_url: step.avatar_url.as_deref(),
        delay_ms: step.delay_ms,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownPage<'a> {
    id: &'a str,
    guild_id: &'a str,
    order: i32,
    label: &'a str,
    emoji: Option<&'a str>,
    summary: Option<&'a str>,
    action_type: &'a str,
    role_id: Option<&'a str>,
    role_action: &'a str,
    role_group: Option<&'a str>,
    link_url: Option<&'a str>,
    embed_title: Option<&'a str>,
    embed_description: Option<&'a str>,
    embed_color: &'a str,
    embed_image_url: Option<&'a str>,
    embed_thumbnail_url: Option<&'a str>,
}

fn shown_page(page: &page::Model) -> ShownPage<'_> {
    ShownPage {
        id: &page.id,
        guild_id: &page.guild_id,
        order: page.order,
        label: &page.label,
        emoji: page.emoji.as_deref(),
        summary: page.summary.as_deref(),
        action_type: &page.action_type,
        role_id: page.role_id.as_deref(),
        role_action: &page.role_action,
        role_group: page.role_group.as_deref(),
        link_url: page.link_url.as_deref(),
        embed_title: page.embed_title.as_deref(),
        embed_description: page.embed_description.as_deref(),
        embed_color: &page.embed_color,
        embed_image_url: page.embed_image_url.as_deref(),
        embed_thumbnail_url: page.embed_thumbnail_url.as_deref(),
    }
}
