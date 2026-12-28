//! What the page of the double accounts does to a link: confirmed, rejected or
//! removed.
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;

use super::{Doing, links::enter_as_moderator};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_discord::server_content::server;
use base_web::response::Failure;
use entities_sanctions::linked_account::{ActiveModel, Column, Entity, LinkedAccountStatus, Model};
use guild_core::{access::InGuild, journal, language, network::data_server};
use member_notifications::sending::{self, Kind, Notice, Severity};

const JOURNAL: &str = "Membres";

/// Refuses those who may not confirm or reject a link.
pub async fn check_link_decision(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter_as_moderator(db, member, Doing::Writing).await
}

/// Refuses those who may not remove a link.
pub async fn check_link_removal(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter_as_moderator(db, member, Doing::Removing).await
}

/// Confirms the link `id`, or rejects it. A confirmed link is told to both
/// accounts. Whoever calls it has gone through [`check_link_decision`].
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    is_confirmed: bool,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let status = if is_confirmed {
        LinkedAccountStatus::Validated
    } else {
        LinkedAccountStatus::Rejected
    };
    let decided = ActiveModel {
        status: Set(status.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    let link = Entity::update_many()
        .set(decided)
        .filter(of_server(&data_id, id))
        .exec_with_returning(db)
        .await?;
    let (first, second) = accounts_in(link)?;

    let entry = journal::Entry {
        module: JOURNAL,
        action: if is_confirmed {
            "Validation Compte Lié"
        } else {
            "Rejet Compte Lié"
        },
        details: &format!(
            "Statut: {} | Compte 1: {first} | Compte 2: {second}",
            status.db_value()
        ),
        kind: "Settings",
        channel_id: None,
    };
    journal::note_about(db, member, entry, accounts_of(&first, &second)).await;
    if is_confirmed {
        let told = Told {
            kind: &sending::ACCOUNTS_LINKED,
            title: "api.accounts_linked_title",
            message: "api.accounts_linked_message",
            severity: Severity::Success,
        };
        tell_both(db, member, [first.as_str(), second.as_str()], told).await;
    }
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

/// Removes the link `id`: both accounts are told. Whoever calls it has gone
/// through [`check_link_removal`].
pub async fn remove(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;

    let link = Entity::delete_many()
        .filter(of_server(&data_id, id))
        .exec_with_returning(db)
        .await?;
    let (first, second) = accounts_in(link)?;

    let entry = journal::Entry {
        module: JOURNAL,
        action: "Suppression Compte Lié",
        details: &format!("Compte 1: {first} | Compte 2: {second}"),
        kind: "Settings",
        channel_id: None,
    };
    journal::note_about(db, member, entry, accounts_of(&first, &second)).await;
    let told = Told {
        kind: &sending::ACCOUNTS_UNLINKED,
        title: "api.accounts_unlinked_title",
        message: "api.accounts_unlinked_message",
        severity: Severity::Warning,
    };
    tell_both(db, member, [first.as_str(), second.as_str()], told).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

/// The link `id` of the server. Another server's isn't found: it could be confirmed or
/// removed from here otherwise.
fn of_server(data_id: &str, id: &str) -> Condition {
    Condition::all()
        .add(Column::Id.eq(id))
        .add(Column::GuildId.eq(data_id))
}

/// The two accounts of the link just written, refused when none was.
fn accounts_in(written: Vec<Model>) -> Result<(String, String), Failure> {
    let link = written.into_iter().next();
    link.map(|link| (link.user1_id, link.user2_id))
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.link_not_found")))
}

/// What the journal files the entry under.
fn accounts_of(first: &str, second: &str) -> String {
    format!("Comptes: {first} et {second}")
}

/// What both accounts of a link are told about it, by the keys of its texts.
struct Told {
    kind: &'static Kind,
    title: &'static str,
    /// Given both accounts, then the server.
    message: &'static str,
    severity: Severity,
}

/// Tells them in the language of the server. A notification that can't be sent
/// doesn't undo what it tells.
async fn tell_both(db: &ADb, member: &InGuild, accounts: [&str; 2], told: Told) {
    let guild_id = member.guild_id.as_str();
    let lang = language::spoken_on(db, guild_id).await;
    let server = server::server(guild_id).await.ok();
    let named = server.as_deref().and_then(Option::as_ref);
    let unnamed = lang.get("api.the_server");
    let name = named.map_or(&*unnamed, |server| server.name.as_str());
    let [first, second] = accounts;
    let title = lang.get(told.title);
    let message = lang.format(told.message, &[first, second, name]);
    let tell = async |account: &str| {
        let notice = Notice {
            guild_id,
            user_id: account,
            kind: told.kind,
            title: &title,
            message: &message,
            severity: told.severity,
            link: None,
            actor_id: Some(&member.session.user_id),
            data: None,
        };
        if let Err(error) = sending::send(db, notice).await {
            tracing::warn!(%error, account, "compte non prévenu de sa liaison");
        }
    };
    tokio::join!(tell(first), tell(second));
}
