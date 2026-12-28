//! `PATCH /birthdays/config`, and what the page of the birthdays sends: how they are
//! celebrated, by the rules of `formulaires::birthdays::BirthdaySettings`. When the
//! calendar leaves a channel where it is posted, the bot takes the whole request:
//! it removes the message left behind.
mod sent_settings;

use runique::prelude::Serialize;
use runique::{
    axum::{body::Body, http},
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};
use sea_orm::TransactionTrait;

use super::{BIRTHDAYS, ShownSettings, role_manageable, settings as shown};
use crate::formulaires::BirthdaySettings;
use base_bot::relay::forward_to_bot;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_discord::{rights::bot_rights, server_content::server};
use base_web::{request::json_and_request, response::Failure};
use entities_community_life::birthday_config as config;
use form_shared::{camel_case, save_in_row};
use guild_core::{access::InGuild, features::sections::Sections, journal, network::data_server};
use sent_settings::{CALENDAR_CHANNEL, changes_in, check, leaves_a_calendar};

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

/// Saves the settings the page `sent`, one of its tabs. `to_bot` makes the request the
/// bot takes when the calendar leaves a channel.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: BirthdaySettings,
    request: &Page,
    to_bot: impl FnOnce(&Value) -> http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, member, BIRTHDAYS).await?;
    let data_id = data_server(db, guild_id).await;
    save_in_row(
        sent.forms_mut(),
        BirthdaySettings::NAME,
        "guild_id",
        &data_id,
    );
    if sent.id_saved(CALENDAR_CHANNEL).is_some() {
        // Without its key, the calendar is drawn again at the bot's next round.
        sent.add_value("calendar_key", "");
    }
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(&form)),
    };
    let (before, asked, bot) = tokio::join!(
        search!(config::Entity => GuildId eq data_id.as_str()).first(db),
        server::server(guild_id),
        bot_rights::on_server(guild_id),
    );
    let before = before?;
    if let Some(channel_id) = form.id_saved(CALENDAR_CHANNEL)
        && leaves_a_calendar(before.as_ref(), channel_id.as_deref())
    {
        return Ok(forward_to_bot(to_bot(&form.body())).await);
    }

    let asked = asked.ok();
    let server = asked.as_deref().and_then(Option::as_ref);
    let named = |name: &str| form.id_saved(name).flatten();
    check(db, &data_id, guild_id, named, server, bot.as_ref()).await?;

    // `save` changes a row: it is made for a server that never saved any.
    let transaction = db.begin().await?;
    let row = config::ActiveModel {
        guild_id: Set(data_id.clone()),
        ..Default::default()
    };
    let before = create_or_change(&transaction, row, &[config::Column::GuildId]).await?;
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(&form));
    }
    let saved = config::Entity::find_by_id(data_id)
        .one(&transaction)
        .await?
        .unwrap_or(before);
    transaction.commit().await?;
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
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, BIRTHDAYS).await?;
    let (sent, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    let mut changes = changes_in(&sent)?;
    let data_id = data_server(db, guild_id).await;
    let (before, asked, bot) = tokio::join!(
        search!(config::Entity => GuildId eq data_id.as_str()).first(db),
        server::server(guild_id),
        bot_rights::on_server(guild_id),
    );
    let before = before?;
    if let Some(channel_id) = changes.calendar_channel_id.try_as_ref()
        && leaves_a_calendar(before.as_ref(), channel_id.as_deref())
    {
        return Ok(forward_to_bot(request).await);
    }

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
    changes.guild_id = Set(data_id);
    let saved = create_or_change(db, changes, &[config::Column::GuildId]).await?;

    finish(&engine, &member, &saved).await;
    let role_manageable = role_manageable(saved.role_id.as_deref(), server, bot.as_ref());
    Ok(Json(ChangedSettings {
        config: shown(Some(&saved)),
        role_manageable,
    })
    .into_response())
}
