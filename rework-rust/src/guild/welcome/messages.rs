//! `GET /announcement`: the messages of arrival, departure and boost.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::sea_query::OnConflict;
use runique::{prelude::*, utils::aliases::ADb};

use super::enter;
use base_database::db::read_column;
use base_web::response::Failure;
use entities_servers::{guild, welcome_config as settings};
use guild_core::{
    access::{Doing, InGuild},
    language,
};

/// `GET /announcement`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let saved = settings_of(db, &member.guild_id).await?;
    Ok(answer(&saved))
}

pub(super) fn answer(settings: &settings::Model) -> Response {
    Json(json!({ "config": shown_settings(settings) })).into_response()
}

/// The line of the server. One that never opened the page gets its own here, everything
/// off, with the usual messages in its own language.
pub async fn settings_of(db: &ADb, guild_id: &str) -> Result<settings::Model, DbErr> {
    if let Some(saved) = search!(settings::Entity => GuildId eq guild_id)
        .first(db)
        .await?
    {
        return Ok(saved);
    }

    let chosen: Option<Option<String>> =
        read_column::<guild::Entity, _>(db, guild::Column::Language, (guild::Column::Id, guild_id))
            .await?;
    let lang = language::spoken(guild_id, chosen.flatten().as_deref()).await;
    // Two requests may write the line at once: the second one changes nothing, and
    // gets the line of the first.
    settings::Entity::insert(settings::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        welcome_enabled: Set(false),
        welcome_message: Set(lang.get("bot.x6_welcome_default_welcome").into_owned()),
        welcome_image_enabled: Set(false),
        leave_enabled: Set(false),
        leave_message: Set(lang.get("bot.x6_welcome_default_leave").into_owned()),
        boost_enabled: Set(false),
        boost_message: Set(lang.get("bot.x6_welcome_default_boost").into_owned()),
        boost_image_enabled: Set(false),
        tag_auto_role_enabled: Set(false),
        ..Default::default()
    })
    .on_conflict(
        OnConflict::column(settings::Column::GuildId)
            .update_column(settings::Column::GuildId)
            .to_owned(),
    )
    .exec_with_returning(db)
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub guild_id: &'a str,
    pub welcome_enabled: bool,
    pub welcome_channel_id: Option<&'a str>,
    pub welcome_message: &'a str,
    pub welcome_image_enabled: bool,
    pub welcome_image_url: Option<&'a str>,
    pub welcome_layout: &'a str,
    pub welcome_card_background: &'a str,
    pub welcome_card_color: Option<&'a str>,
    pub welcome_extra_messages: &'a [String],
    pub welcome_ping_member: bool,
    pub welcome_buttons: &'a Value,
    pub welcome_delete_on_leave: bool,
    pub leave_enabled: bool,
    pub leave_channel_id: Option<&'a str>,
    pub leave_message: &'a str,
    pub leave_image_enabled: bool,
    pub leave_image_url: Option<&'a str>,
    /// The drawings of the card editor, `null` for the usual card.
    pub welcome_card_design: Option<&'a Value>,
    pub leave_card_design: Option<&'a Value>,
    pub boost_card_design: Option<&'a Value>,
    pub boost_enabled: bool,
    pub boost_channel_id: Option<&'a str>,
    pub boost_message: &'a str,
    pub boost_image_enabled: bool,
    pub boost_image_url: Option<&'a str>,
    pub join_role_id: Option<&'a str>,
    pub tag_auto_role_enabled: bool,
    pub tag_auto_role_id: Option<&'a str>,
    pub status_scan_enabled: bool,
    pub status_scan_keyword: &'a str,
    pub status_scan_role_id: Option<&'a str>,
    pub status_scan_scope: &'a str,
}

fn shown_settings(settings: &settings::Model) -> ShownSettings<'_> {
    ShownSettings {
        guild_id: &settings.guild_id,
        welcome_enabled: settings.welcome_enabled,
        welcome_channel_id: settings.welcome_channel_id.as_deref(),
        welcome_message: &settings.welcome_message,
        welcome_image_enabled: settings.welcome_image_enabled,
        welcome_image_url: settings.welcome_image_url.as_deref(),
        welcome_layout: &settings.welcome_layout,
        welcome_card_background: &settings.welcome_card_background,
        welcome_card_color: settings.welcome_card_color.as_deref(),
        welcome_extra_messages: settings
            .welcome_extra_messages
            .as_deref()
            .unwrap_or_default(),
        welcome_ping_member: settings.welcome_ping_member,
        welcome_buttons: &settings.welcome_buttons,
        welcome_delete_on_leave: settings.welcome_delete_on_leave,
        leave_enabled: settings.leave_enabled,
        leave_channel_id: settings.leave_channel_id.as_deref(),
        leave_message: &settings.leave_message,
        leave_image_enabled: settings.leave_image_enabled,
        leave_image_url: settings.leave_image_url.as_deref(),
        welcome_card_design: settings.welcome_card_design.as_ref(),
        leave_card_design: settings.leave_card_design.as_ref(),
        boost_card_design: settings.boost_card_design.as_ref(),
        boost_enabled: settings.boost_enabled,
        boost_channel_id: settings.boost_channel_id.as_deref(),
        boost_message: &settings.boost_message,
        boost_image_enabled: settings.boost_image_enabled,
        boost_image_url: settings.boost_image_url.as_deref(),
        join_role_id: settings.join_role_id.as_deref(),
        tag_auto_role_enabled: settings.tag_auto_role_enabled,
        tag_auto_role_id: settings.tag_auto_role_id.as_deref(),
        status_scan_enabled: settings.status_scan_enabled,
        status_scan_keyword: &settings.status_scan_keyword,
        status_scan_role_id: settings.status_scan_role_id.as_deref(),
        status_scan_scope: &settings.status_scan_scope,
    }
}
