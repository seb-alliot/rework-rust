//! `PUT /wellbeing/cases/{case_id}/network-referent`: a case entrusted to someone of
//! another cell of the network. `POST /wellbeing/network/cases/{case_id}/notes`: what they
//! write on it, from their own server.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{
    CaseInPath,
    case_notes::{content_in, note_answer, write_note},
    case_record::{add_changes, locked_whole},
    network_cases::{FROM_NETWORK, entrusted_case},
    network_referents::pool,
    whole_case::case_answer,
};
use crate::{Cell, Place, alerts, check_session, refused};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use entities_support::{wellbeing_case as case, wellbeing_config as config};
use guild_core::access::Own;

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// `{ userId, guildId }`, the server being the one whose cell they are in; nobody without
/// `userId`.
pub async fn entrust(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let id_in = |name: &str| Some(cut_text(text(sent.get(name)), 20)).filter(|id| !id.is_empty());
    let user_id = id_in("userId");
    let guild_id = user_id.and_then(|_| id_in("guildId"));
    // Discord is asked before the case is locked.
    let shared = match guild_id {
        Some(_) => pool(db, &cell, None).await?,
        None => None,
    };

    let transaction = db.begin().await?;
    let before = locked_whole(&transaction, &cell, &case_id, Place::Desk).await?;
    if let Some(user_id) = user_id {
        let guild_id =
            guild_id.ok_or_else(|| bad_request("api.wellbeing_network_server_missing"))?;
        let shared = shared.ok_or_else(|| bad_request("api.wellbeing_network_not_shared"))?;
        if before.subject_user_id.as_deref() == Some(user_id) {
            return Err(bad_request("api.wellbeing_task_assignee_is_subject"));
        }
        if !shared.iter().any(|one| one.is(user_id, guild_id)) {
            return Err(bad_request("api.wellbeing_network_not_member"));
        }
    }
    let known = (
        before.network_referent_id.as_deref(),
        before.network_referent_guild_id.as_deref(),
    );
    if known == (user_id, guild_id) {
        drop(transaction);
        return case_answer(db, &case_id, StatusCode::OK, None).await;
    }
    let entrusted = case::ActiveModel {
        id: Set(case_id.clone()),
        network_referent_id: Set(user_id.map(str::to_owned)),
        network_referent_guild_id: Set(guild_id.map(str::to_owned)),
        last_activity_at: Set(now()),
        ..Default::default()
    };
    entrusted.update(&transaction).await?;
    let to = user_id.map(str::to_owned);
    let line = [("NETWORK_REFERENT", before.network_referent_id.clone(), to)];
    add_changes(&transaction, &cell, &case_id, &line).await?;
    transaction.commit().await?;

    let details = match (user_id, guild_id) {
        (Some(user_id), Some(guild_id)) => {
            let server = alerts::server_name(guild_id).await;
            format!("Dossier {case_id} confié à {user_id}, membre de la cellule de {server}.")
        }
        _ => format!("Dossier {case_id} : référent du réseau retiré."),
    };
    let action = "Référent du réseau Cellule de suivi";
    cell.noted(&engine, "Sécurité", action, &details).await;
    let done = if let Some(user_id) = user_id {
        let home = alerts::server_name(cell.guild_id()).await;
        let text = alerts::text_of("network_referent_text", &[("guildName", &home)]);
        alerts::send_to(db, cell.guild_id(), vec![user_id.to_owned()], text);
        "confié à un référent du réseau"
    } else {
        "retiré à son référent du réseau"
    };
    cell.tell_case_change(db, done, Vec::new());
    case_answer(db, &case_id, StatusCode::OK, None).await
}

/// `POST /wellbeing/network/cases/{case_id}/notes`: `{ content }`.
pub async fn add_note(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_session(&member)?;
    let cell = Cell::enter(db, member).await?;
    let (case, _) = entrusted_case(db, &cell, &case_id).await?;
    let content = content_in(&sent)?;

    let transaction = db.begin().await?;
    // Locked for its history, and still entrusted to them.
    let still_theirs = case::Entity::find_by_id(case_id.as_str())
        .filter(case::Column::NetworkReferentId.eq(cell.user_id()))
        .filter(case::Column::NetworkReferentGuildId.eq(cell.guild_id()))
        .filter(case::Column::DeletedAt.is_null())
        .select_only()
        .column(case::Column::AssigneeId)
        .lock_exclusive()
        .into_tuple::<Option<String>>()
        .one(&transaction)
        .await?;
    let Some(assignee) = still_theirs else {
        return Err(refused(
            StatusCode::NOT_FOUND,
            "api.wellbeing_case_not_shared",
        ));
    };
    let from = Some(FROM_NETWORK);
    let note = write_note(&transaction, &cell, &case_id, content, from).await?;
    transaction.commit().await?;

    // The cell of the case, and who follows it there, learn of the note.
    let owner = search!(config::Entity => GuildId eq case.guild_id.as_str())
        .first(db)
        .await?;
    if let Some(owner) = owner {
        let action = "annoté par son référent du réseau";
        let also_told = assignee.into_iter().collect();
        alerts::tell_other_cell(db, &owner, cell.user_id(), action, also_told);
    }
    Ok(note_answer(&note))
}
