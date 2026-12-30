//! `PATCH /birthdays/config`, and what the page of the birthdays sends: how they are
//! celebrated, by the rules of `formulaires::birthdays::BirthdaySettings`. When the
//! calendar leaves a channel where it is posted, the message left behind is removed.
mod sent_settings;

use runique::prelude::Serialize;
use runique::sea_orm::TransactionTrait;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use super::{BIRTHDAYS, ShownSettings, role_manageable, settings as shown};
use crate::formulaires::BirthdaySettings;
use base_database::db::create_or_change;
use base_discord::{requests::messages, rights::bot_rights, server_content::server};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_community_life::birthday_config as config;
use form_shared::{camel_case, save_in_row};
use guild_core::{access::InGuild, features::sections::Sections, journal, network::data_server};
use sent_settings::{CALENDAR_CHANNEL, check, left_behind};

pub(crate) use sent_settings::changes_in;
pub use sent_settings::why_refused;

/// A refusal with the text `key` and, for the page to say it its own way, the
/// code of the same name.
fn bad_request(key: &str) -> Failure {
    let why = match key {
        "api.bday_message_too_long" => tf(key, &[BirthdaySettings::LONGEST_MESSAGE]),
        "api.bday_too_many_messages" => tf(key, &[BirthdaySettings::MOST_EXTRA_MESSAGES]),
        "api.bday_bad_gift" => tf(key, &[BirthdaySettings::MOST_GIVEN]),
        _ => t(key).into_owned(),
    };
    let code = key.trim_start_matches("api.");
    Failure::Refused(
        StatusCode::BAD_REQUEST,
        json!({ "error": why, "code": code }),
    )
}

/// Removes the calendar left in a channel, which nobody would draw again. Already gone,
/// or closed to the bot, it changes nothing to the settings.
async fn remove_left(calendar: Option<(String, String)>) {
    if let Some((channel_id, message_id)) = calendar
        && let Err(error) = messages::remove(&channel_id, &message_id, "").await
    {
        tracing::warn!(%error, channel_id, "ancien calendrier des anniversaires non retiré");
    }
}

/// Tells the journal and the bot.
async fn finish(engine: &AEngine, member: &InGuild, saved: &config::Model) {
    let entry = journal::Entry {
        module: "Anniversaires",
        action: "Mise à jour configuration Anniversaires",
        details: &told(saved),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

/// An identifier as the journal tells it.
fn id(id: &Option<String>) -> &str {
    id.as_deref().unwrap_or("aucun")
}

/// What the journal tells of the settings now in force.
fn told(saved: &config::Model) -> String {
    let is_on = |on: bool| if on { "oui" } else { "non" };
    let messages = match &saved.message {
        Some(_) => {
            let others = saved.extra_messages.as_deref().unwrap_or_default().len();
            (1 + others).to_string()
        }
        None => "par défaut".to_string(),
    };
    let boost = match saved.gift_xp_boost {
        boost if boost > 0.0 => format!("x{boost}"),
        _ => "aucun".to_string(),
    };
    format!(
        "Salon : {}, heure : {} h, rôle : {}, messages : {messages}, embed : {}, vœux : {}, \
         message privé : {}, rappel : {}, calendrier : {}, cadeau : {} pièces, {} XP, \
         boost d'XP offert : {}, rôle offert : {}, objet offert : {}, dons entre membres : {}.",
        id(&saved.channel_id),
        saved.announce_hour,
        id(&saved.role_id),
        is_on(saved.embed_enabled),
        is_on(saved.wish_button),
        is_on(saved.dm_enabled),
        id(&saved.reminder_channel_id),
        id(&saved.calendar_channel_id),
        saved.gift_coins,
        saved.gift_xp,
        boost,
        id(&saved.gift_role_id),
        id(&saved.gift_item_id),
        is_on(saved.member_gifts),
    )
}

/// Saves the settings the page `sent`, one of its tabs.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: BirthdaySettings,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, member, BIRTHDAYS).await?;
    let data_id = data_server(db, guild_id).await;
    save_in_row(
        sent.forms_mut(),
        BirthdaySettings::NAME,
        "guild_id",
        guild_id,
    );
    let (before, asked, bot) = tokio::join!(
        search!(config::Entity => GuildId eq guild_id).first(db),
        server::server(guild_id),
        bot_rights::on_server(guild_id),
    );
    let before = before?;
    let mut left = None;
    if let Some(channel_id) = sent.id_saved(CALENDAR_CHANNEL) {
        // Without its key, the calendar is drawn again at the bot's next round.
        sent.add_value("calendar_key", "");
        left = left_behind(before.as_ref(), channel_id.as_deref());
        if left.is_some() {
            sent.add_value("calendar_message_id", "");
        }
    }
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(&form)),
    };
    let asked = asked.ok();
    let server = asked.as_deref().and_then(Option::as_ref);
    let named = |name: &str| form.id_saved(name).flatten();
    check(db, &data_id, guild_id, named, server, bot.as_ref()).await?;

    // `save` changes a row: it is made for a server that never saved any.
    let transaction = db.begin().await?;
    let row = config::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        ..Default::default()
    };
    let before = create_or_change(&transaction, row, &[config::Column::GuildId]).await?;
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(&form));
    }
    let saved = config::Entity::find_by_id(guild_id.to_string())
        .one(&transaction)
        .await?
        .unwrap_or(before);
    transaction.commit().await?;
    remove_left(left).await;
    finish(engine, member, &saved).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedSettings<'a> {
    pub config: ShownSettings<'a>,
    pub role_manageable: Option<bool>,
}

/// `PATCH /birthdays/config`: only what is sent changes.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, BIRTHDAYS).await?;
    let mut changes = changes_in(&sent)?;
    let data_id = data_server(db, guild_id).await;
    let (before, asked, bot) = tokio::join!(
        search!(config::Entity => GuildId eq guild_id).first(db),
        server::server(guild_id),
        bot_rights::on_server(guild_id),
    );
    let before = before?;
    let asked = asked.ok();
    let server = asked.as_deref().and_then(Option::as_ref);
    let named = |name: &str| {
        let id = sent.get(camel_case(name)).and_then(Value::as_str);
        let id = id.map(str::trim).filter(|id| !id.is_empty());
        id.map(str::to_string)
    };
    check(db, &data_id, guild_id, named, server, bot.as_ref()).await?;

    if changes.calendar_channel_id.is_set() {
        // Without its key, the calendar is drawn again at the bot's next round.
        changes.calendar_key = Set(None);
    }
    let left = changes
        .calendar_channel_id
        .try_as_ref()
        .and_then(|channel_id| left_behind(before.as_ref(), channel_id.as_deref()));
    if left.is_some() {
        changes.calendar_message_id = Set(None);
    }
    changes.guild_id = Set(guild_id.to_string());
    let saved = create_or_change(db, changes, &[config::Column::GuildId]).await?;
    remove_left(left).await;

    finish(&engine, &member, &saved).await;
    let role_manageable = role_manageable(saved.role_id.as_deref(), server, bot.as_ref());
    Ok(Json(ChangedSettings {
        config: shown(Some(&saved)),
        role_manageable,
    })
    .into_response())
}
