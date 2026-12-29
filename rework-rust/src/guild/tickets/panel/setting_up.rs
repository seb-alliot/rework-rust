//! `POST /tickets/config/setup`: the channels the module lacks, then its panel, in one
//! click.
// Bot: modules/tickets.ts.
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use super::{Item, Provisioned, admins_only, provision, send_panel};
use crate::{
    cycle::{NotDone, said_with},
    records::journal,
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{
    rights::{bot_rights, permissions::MANAGE_CHANNELS},
    server_content::server,
};
use base_web::response::Failure;
use guild_core::{
    access::{InGuild, Own},
    journal::{Entry, note},
    provisioning::{Pause, UnderWay},
};

/// How the member is named when their session has no name.
const UNNAMED: &str = "Utilisateur";

pub async fn set_up(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    crate::enter(&engine.db, &member).await?;
    admins_only(&member, "api.ticket_setup_admins_only")?;
    let guild_id = member.guild_id.as_str();
    let known = server::server(guild_id).await?;
    let Some(on_discord) = &*known else {
        let why = t("api.ticket_setup_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let key = format!("tickets:{guild_id}");
    let Some(_under_way) = UnderWay::start(&key) else {
        let why = t("api.ticket_setup_under_way");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    if let Some(pause) = Pause::running(&engine, &key).await {
        let minutes = pause.minutes().to_string();
        let why = tf("api.ticket_setup_paused", &[&pause.by, &minutes]);
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why));
    }
    let rights = bot_rights::on_server(guild_id).await;
    let may_make = rights.and_then(|rights| rights.grants(on_discord, MANAGE_CHANNELS));
    match may_make {
        Some(true) => {}
        Some(false) => {
            let why = t("api.ticket_setup_no_permission");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
        None => {
            let why = NotDone::Failed("permissions du bot illisibles".to_string());
            return Err(interrupted(why, &[]));
        }
    }

    let session = &member.session;
    // In the language of the server, which reads the channels and Discord's own journal.
    let lang = journal::spoken(&engine, guild_id).await;
    let by = format!("{} ({})", session.username, session.user_id);
    let reason = said_with(&lang, "setup_reason_tickets", &[("user", &by)]);
    let mut done = provision(&engine.db, guild_id, &lang, &reason, None).await;
    forget_server_at_once(&engine, guild_id).await;
    if let Some(why) = done.failure.take() {
        return Err(interrupted(why, &done.items));
    }
    // It replaces the panel already there: nothing piles up.
    let sent = send_panel(&engine, guild_id, None).await;
    sent.map_err(|why| interrupted(why, &done.items))?;

    // After the panel: a failure there may be tried again at once.
    if done.items.iter().any(|item| item.created) {
        let by = match session.username.as_str() {
            "" => UNNAMED,
            username => username,
        };
        Pause::start(&engine, &key, by).await;
    }
    write_down(&engine, &member, &done).await;
    Ok(Json(json!({ "success": true, "items": done.items, "panelSent": true })).into_response())
}

async fn write_down(engine: &AEngine, member: &InGuild, done: &Provisioned) {
    let names = |created: bool| {
        let items = done.items.iter().filter(|item| item.created == created);
        let names: Vec<&str> = items.map(|item| item.name.as_str()).collect();
        if names.is_empty() {
            "aucun".to_string()
        } else {
            names.join(", ")
        }
    };
    let details = format!("Créés : {}. Repris : {}.", names(true), names(false));
    let entry = Entry {
        module: "Tickets",
        action: "Mise en route tickets",
        details: &details,
        kind: "Manuel",
        channel_id: done.panel_channel_id(),
    };
    note(&engine.db, member, entry).await;
}

/// Tells what was made all the same.
fn interrupted(why: NotDone, items: &[Item]) -> Failure {
    let why = match why {
        NotDone::Refused(why) => why,
        NotDone::Failed(why) => {
            tracing::error!(%why, "mise en route des tickets interrompue");
            t("api.unexpected_error").into_owned()
        }
    };
    let error = tf("api.ticket_setup_failed", &[why.as_str()]);
    let said = json!({ "error": error, "items": items });
    Failure::Refused(StatusCode::INTERNAL_SERVER_ERROR, said)
}
