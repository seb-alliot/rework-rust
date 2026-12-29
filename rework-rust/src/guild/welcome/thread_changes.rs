//! What the dashboard writes of the welcome thread: `PATCH /welcome-thread` for its
//! settings, `PUT …/steps` for its messages and `PUT …/pages` for its menu.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};
use runique::sea_orm::TransactionTrait;
use runique::translation::tf;

use super::{
    bad_request, check_chosen, enter, sent_pages, sent_steps, thread,
    thread_rows::{replace_pages, replace_steps},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::whole_row::{changed_row, whole_row};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{is_truthy, whole_in};
use entities_servers::welcome_thread_config::Model;
use guild_core::{
    access::{Doing, InGuild, Own},
    journal,
};

const SETTINGS: [&str; 18] = [
    "enabled",
    "channelId",
    "threadNameTemplate",
    "threadMode",
    "autoArchiveMinutes",
    "typingEnabled",
    "inactivityDeleteEnabled",
    "inactivityDeleteHours",
    "webhookName",
    "webhookAvatarUrl",
    "menuEnabled",
    "menuStyle",
    "menuPlaceholder",
    "embedTitle",
    "embedDescription",
    "embedColor",
    "embedImageUrl",
    "embedThumbnailUrl",
];
/// The hours a thread may stay silent before it goes: thirty days at most.
const LEAST_HOURS: i32 = 1;
const MOST_HOURS: i32 = 720;

/// `PATCH /welcome-thread`: the settings sent, the others staying as they are.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    if !is_truthy(&body) {
        return Err(bad_request("api.body_missing"));
    }
    let mut sent = match body {
        Value::Object(sent) => sent,
        _ => Map::new(),
    };
    sent.retain(|name, _| SETTINGS.contains(&name.as_str()));
    check_settings(&mut sent)?;

    let current = thread::settings_of(db, &member.guild_id).await?;
    let known = whole_row(&current);
    check_chosen(&member.guild_id, &known, &sent, &["channelId"], &[]).await?;
    let saved = if sent.is_empty() {
        current
    } else {
        let row = changed_row(&current, &sent).map_err(|_| bad_request("api.payload_invalid"))?;
        row.update(db).await?
    };
    let details = format!(
        "Config mise à jour. Activé: {}, Salon: {}, Menu: {}",
        saved.enabled,
        saved.channel_id.as_deref().unwrap_or("aucun"),
        saved.menu_style,
    );
    let action = "Mise à jour Thread d'accueil";
    tell_changed(&engine, &member, &saved, action, &details).await;
    thread::answer(db, &saved).await
}

/// `PUT /welcome-thread/steps`: the messages of the thread, all of them.
pub async fn save_steps(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let steps = sent_steps::rows(&body, &member.guild_id)?;
    let details = format!("Séquence remplacée : {} message(s)", steps.len());

    let saved = thread::settings_of(db, &member.guild_id).await?;
    let transaction = db.begin().await?;
    replace_steps(&transaction, &member.guild_id, steps).await?;
    transaction.commit().await?;

    let action = "Mise à jour séquence Thread d'accueil";
    tell_changed(&engine, &member, &saved, action, &details).await;
    thread::answer(db, &saved).await
}

/// `PUT /welcome-thread/pages`: the choices of the menu, all of them.
pub async fn save_pages(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let pages = sent_pages::rows(&body, &member.guild_id)?;
    let details = format!("Pages remplacées : {} page(s)", pages.len());

    let saved = thread::settings_of(db, &member.guild_id).await?;
    let transaction = db.begin().await?;
    replace_pages(&transaction, &member.guild_id, pages).await?;
    transaction.commit().await?;

    let action = "Mise à jour pages Thread d'accueil";
    tell_changed(&engine, &member, &saved, action, &details).await;
    thread::answer(db, &saved).await
}

/// Refuses what the bot could not open a thread with.
fn check_settings(sent: &mut Map<String, Value>) -> Result<(), Failure> {
    let is_one_of = |name: &str, choices: &[Value]| {
        let value = sent.get(name);
        value.is_none_or(|value| choices.contains(value))
    };
    if !is_one_of("threadMode", &[json!("public"), json!("private")]) {
        return Err(bad_request("api.welcome_thread_mode_invalid"));
    }
    if !is_one_of("menuStyle", &[json!("buttons"), json!("select")]) {
        return Err(bad_request("api.welcome_thread_menu_style_invalid"));
    }
    let delays = [60, 1440, 4320, 10080].map(|minutes| json!(minutes));
    if !is_one_of("autoArchiveMinutes", &delays) {
        return Err(bad_request("api.welcome_thread_archive_invalid"));
    }
    if let Some(hours) = sent.get_mut("inactivityDeleteHours") {
        let Some(whole) = whole_in(hours, &(LEAST_HOURS..=MOST_HOURS)) else {
            let limits = [LEAST_HOURS, MOST_HOURS];
            let why = tf("api.welcome_thread_inactivity_invalid", &limits);
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        };
        *hours = json!(whole);
    }
    Ok(())
}

async fn tell_changed(
    engine: &AEngine,
    member: &InGuild,
    saved: &Model,
    action: &str,
    details: &str,
) {
    forget_server_at_once(engine, &member.guild_id).await;
    let entry = journal::Entry {
        module: "WelcomeThread",
        action,
        details,
        kind: "Manuel",
        channel_id: saved.channel_id.as_deref(),
    };
    journal::note(&engine.db, member, entry).await;
}
