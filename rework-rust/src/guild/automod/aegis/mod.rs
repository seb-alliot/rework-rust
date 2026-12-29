//! The settings of AegisAI, which scores how toxic a message is, as its page writes
//! them (`pages::dashboard::security::aegis`). Unlike most settings, a value that
//! isn't accepted refuses the whole change.
//!
//! Reading them stays with the bot, which tells with them whether AegisAI
//! answers; so does trying a sentence.
pub mod detections;
mod sent_settings;

pub use sent_settings::send;

use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};

use crate::formulaires::AegisSettings;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{create_or_change, now};
use base_web::response::Failure;
use entities_protection::aegis_config::{ActiveModel, Column, Model};
use form_shared::{
    save_in_row,
    settings_parts::{is_saved, names_saved},
    why_refused,
};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
    network::data_server,
};

/// The section whose rights open the page. No module gates it.
const AUTOMOD: &str = "automod";

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// Refuses a member the section doesn't let configure. An administrator does
/// everything.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of_any_module(db, member).await?.rights(AUTOMOD);
    if member.access.can_manage_settings() || rights.can_configure {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// The settings of the server `data_id`, held until the end of `transaction`; those
/// of a server that never saved any are the usual ones.
async fn held(transaction: &DatabaseTransaction, data_id: String) -> Result<Model, DbErr> {
    let row = ActiveModel {
        guild_id: Set(data_id),
        ..Default::default()
    };
    create_or_change(transaction, row, &[Column::GuildId]).await
}

/// Tells the bot, which reads the settings from its cache at every message, and the
/// journal.
async fn finish(engine: &AEngine, member: &InGuild, changes: &[String]) {
    forget_server_at_once(engine, &member.guild_id).await;
    note(engine, member, &changes.join(" ; ")).await;
}

async fn note(engine: &AEngine, member: &InGuild, details: &str) {
    let entry = journal::Entry {
        module: "AutoMod",
        action: "Kotbo × AegisAI",
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
}

/// Saves the settings `sent` from the page. After `check_write`.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: AegisSettings,
    request: &Page,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    save_in_row(sent.forms_mut(), AegisSettings::NAME, "guild_id", &data_id);
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };

    let transaction = request.db_atomic().await?;
    let saved = held(&transaction, data_id).await?;
    // Those of the tab that is open, or those saved before.
    let threshold = |name: &str, saved: i32| {
        let sent = form.cleaned::<i32>(name);
        sent.filter(|_| is_saved(form.forms(), name))
            .unwrap_or(saved)
    };
    let review = threshold(AegisSettings::REVIEW_THRESHOLD, saved.review_threshold);
    let auto = threshold(AegisSettings::AUTO_THRESHOLD, saved.auto_threshold);
    AegisSettings::check_thresholds(review, auto).map_err(|why| refused(&why))?;

    let written = names_saved::<AegisSettings>(form.forms()).join(", ");
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(form.forms()));
    }
    transaction.commit().await?;
    finish(engine, member, &[format!("réglages : {written}")]).await;
    Ok(())
}

/// Turns Aegis on or off, and keeps whether the messages may train the model. What is
/// `None` stays as it is. After `check_write`.
pub async fn change_state(
    engine: &AEngine,
    member: &InGuild,
    enabled: Option<bool>,
    consent: Option<bool>,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let transaction = db.begin().await?;
    let saved = held(&transaction, data_id).await?;
    AegisSettings::check_thresholds(saved.review_threshold, saved.auto_threshold)
        .map_err(|why| refused(&why))?;
    // The question is asked before the module first runs.
    if enabled == Some(true) && consent.or(saved.training_consent).is_none() {
        let why = json!({ "error": t("api.aegis_consent_missing"), "needsConsent": true });
        return Err(Failure::Refused(StatusCode::CONFLICT, why));
    }

    let mut row: ActiveModel = saved.into();
    let mut changes = Vec::new();
    if let Some(enabled) = enabled {
        row.enabled = Set(enabled);
        let change = if enabled {
            "module activé"
        } else {
            "module désactivé"
        };
        changes.push(change.to_string());
    }
    if let Some(consent) = consent {
        // Who answered, and when, is kept with the answer.
        row.training_consent = Set(Some(consent));
        row.training_consent_by_id = Set(Some(member.session.user_id.clone()));
        row.training_consent_at = Set(Some(now()));
        let answer = if consent { "oui" } else { "non" };
        changes.push(format!("partage pour l'entraînement : {answer}"));
    }
    row.update(&transaction).await?;
    transaction.commit().await?;
    finish(engine, member, &changes).await;
    Ok(())
}
