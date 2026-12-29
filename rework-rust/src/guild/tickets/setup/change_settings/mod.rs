//! `PATCH /tickets/config`: saves how the support of the server is set up.
//! The page sends every setting at once: most of those left out go back to
//! their usual value, as the bot does; the ones added later stay as they are.
//! The panel members open a ticket from is sent again by another route, which
//! the bot answers.
mod sent_settings;

use runique::sea_orm::ActiveValue;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::ticket_types;
use crate::{
    enter,
    formulaires::{TicketSettings, hours_sent},
};
use base_bot::told::live_updates::{TICKETS, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::{
    db::{now, read_column},
    whole_row::whole_row,
};
use base_security::crypto::{hex, random_bytes};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_servers::guild::{ActiveModel, Column, Entity};
use form_shared::sent_columns::checked;
use guild_core::access::{InGuild, Own};
use sent_settings::{Sent, with_automations, with_limits, with_looks, with_rules};

pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter_to_change(db, &member).await?;

    let sent = Sent(body);
    let address = TicketSettings::address_in(text(sent.get("ticketWebSlug")))
        .map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &t(why)))?;
    let secret = sent.get("ticketInboundEmailSecret");
    let secret = secret.map(|secret| TicketSettings::secret_in(text(Some(secret))));
    let takes_mails = sent.is_on("ticketInboundEmailEnabled");
    let changes = ActiveModel {
        ticket_web_slug: sent.if_sent("ticketWebSlug", |_| address.clone()),
        ..with_automations(
            &sent,
            with_limits(&sent, with_rules(&sent, with_looks(&sent))),
        )
    };
    let changes = completed(
        db,
        guild_id,
        address.as_deref(),
        (takes_mails, secret),
        changes,
    )
    .await?;
    save_settings(&engine, guild_id, changes).await
}

/// The same from the form of the page.
pub async fn change_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: TicketSettings,
    request: &Page,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter_to_change(db, member).await?;
    sent.with_whole_numbers();
    let form = checked(sent, request).await?;
    let mut changes = form.changes();
    if let Some(sent) = request.prisme.checked_data() {
        changes.ticket_types = Set(ticket_types::types(&TicketSettings::kinds(sent)));
        let profiles = ticket_types::profiles(&TicketSettings::profiles(sent));
        changes.ticket_reply_profiles = Set(Some(profiles));
        changes.ticket_support_hours = Set(hours_sent(sent));
    }
    let secret = TicketSettings::secret_in(form.secret());
    let address = form.address();
    let changes = completed(
        db,
        guild_id,
        address.as_deref(),
        (form.takes_mails(), Some(secret)),
        changes,
    )
    .await?;
    save_settings(engine, guild_id, changes).await
}

/// The section's own rules can't open this to a role. Gives the server whose data this
/// one uses.
pub(super) async fn enter_to_change(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    let data_id = enter(db, member).await?;
    if member.access.can_manage_settings() {
        return Ok(data_id);
    }
    let why = t("api.ticket_settings_admins_only");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

/// `changes` with what depends on the database: the address must be free, the
/// secret of the mails, and the automatic answer that needs a key. `mails`: whether
/// the server takes them, and the secret sent.
async fn completed(
    db: &ADb,
    guild_id: &str,
    address: Option<&str>,
    (takes_mails, sent): (bool, Option<&str>),
    mut changes: ActiveModel,
) -> Result<ActiveModel, Failure> {
    let (free, secret, kept) = tokio::join!(
        check_is_free(db, guild_id, address),
        mail_secret(db, guild_id, takes_mails, sent),
        keep_answer_with_key(db, guild_id, &mut changes),
    );
    // The first refusal is the one of the address, as when they were read in turn.
    free?;
    let secret = secret?;
    kept?;
    changes.ticket_inbound_email_secret = secret;
    Ok(changes)
}

async fn save_settings(
    engine: &AEngine,
    guild_id: &str,
    changes: ActiveModel,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let saved = Entity::update_many()
        .set(ActiveModel {
            updated_at: Set(now()),
            ..changes
        })
        .filter(Column::Id.eq(guild_id))
        .exec_with_returning(db)
        .await?;
    forget_server_at_once(engine, guild_id).await;
    tell_pages(guild_id, TICKETS);
    // The bot answers with everything it knows of the server.
    let config = saved.first().map(whole_row);
    Ok(Json(json!({ "success": true, "config": config })).into_response())
}

/// The automatic answer only goes on with the key of AI of the server: Kotbo would pay
/// for it otherwise.
async fn keep_answer_with_key(
    db: &ADb,
    guild_id: &str,
    changes: &mut ActiveModel,
) -> Result<(), Failure> {
    if changes.ticket_ai_auto_reply_enabled != Set(true) {
        return Ok(());
    }
    if !has_ai_key(db, guild_id).await? {
        changes.ticket_ai_auto_reply_enabled = Set(false);
    }
    Ok(())
}

/// Whether the tickets use a key of AI of the server. Without a choice they use the one of
/// Kotbo, and `off` uses none.
pub async fn has_ai_key(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let modules =
        read_column::<Entity, serde_json::Value>(db, Column::AiModules, (Column::Id, guild_id))
            .await?;
    let choice = modules
        .as_ref()
        .and_then(|modules| modules["tickets"].as_str());
    Ok(choice.is_some_and(|choice| !matches!(choice, "kotbo" | "off")))
}

/// Refuses an address of the form that another server took.
async fn check_is_free(db: &ADb, guild_id: &str, address: Option<&str>) -> Result<(), Failure> {
    let Some(address) = address else {
        return Ok(());
    };
    let taken = search!(Entity => TicketWebSlug eq address, Id ne guild_id)
        .count(db)
        .await?;
    if taken > 0 {
        let why = t("api.ticket_address_taken");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    Ok(())
}

/// What proves a mail comes from the server's own relay. Mails are never taken
/// without one: the one kept, or a new one. `sent`: the one written, if any was sent.
async fn mail_secret(
    db: &ADb,
    guild_id: &str,
    is_on: bool,
    sent: Option<&str>,
) -> Result<ActiveValue<Option<String>>, Failure> {
    if !is_on && sent.is_none() {
        return Ok(NotSet);
    }
    let written = sent.unwrap_or_default();
    if !written.is_empty() {
        return Ok(Set(Some(written.to_string())));
    }
    if !is_on {
        return Ok(Set(None));
    }
    let known = read_column::<Entity, Option<String>>(
        db,
        Column::TicketInboundEmailSecret,
        (Column::Id, guild_id),
    )
    .await?;
    if let Some(known) = known.flatten().filter(|known| !known.is_empty()) {
        return Ok(Set(Some(known)));
    }
    let secret = random_bytes::<24>().map(|bytes| format!("ies_{}", hex(&bytes)));
    let secret = secret.ok_or_else(|| {
        let why = t("api.ticket_settings_failed");
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
    })?;
    Ok(Set(Some(secret)))
}
