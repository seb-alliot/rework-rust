//! `PUT /wellbeing/config`: the owner says who is in the cell, who directs it, and how it
//! works. Those it told until now and those it tells from now on all learn of it.
use runique::prelude::serde_json::Value;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    closing,
    settings::config_answer,
    settings_in_words::{described, moved},
};
use crate::{Cell, alerts, closed, listed, people::note_expiry, refused};
use base_database::db::create_or_change;
use base_discord::server_content::{channels, server};
use base_discord_people::identities;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{is_discord_id, iso_date, strings_in},
    sent_values::{cut_text, text},
};
use entities_support::wellbeing_config::{ActiveModel, Column, Entity, Model};
use guild_core::access::Own;

/// What may be told to the cell, in the order it is kept.
const EVENTS: [&str; 13] = [
    "BREAK_GLASS",
    "EMERGENCY_READ",
    "TEAM_READ",
    "CASE_CHANGE",
    "CONFIG_CHANGE",
    "REPORT",
    "REMINDER",
    "MEMBERSHIP_CHANGE",
    "PURGE_SOON",
    "UNUSUAL_ACCESS",
    "DISSOLUTION",
    "DISTRESS",
    "SANCTION_SIGNAL",
];
/// How many members are told in private.
const MOST_TOLD: usize = 10;

const ACTION: &str = "Configuration Cellule de suivi";
/// The size asked for a picture nobody sees here.
const PICTURE: u16 = 64;

/// The roles or the members of a list.
fn ids_in(sent: Option<&Value>) -> Vec<String> {
    strings_in(sent.unwrap_or(&Value::Null))
        .filter(|id| is_discord_id(id))
        .map(str::to_owned)
        .collect()
}

/// A switch, `None` when it isn't one.
fn switch(sent: &Value, name: &str) -> Option<bool> {
    sent.get(name)?.as_bool()
}

/// A whole number brought back within `least` and `most`, `None` for anything else.
fn whole(sent: &Value, name: &str, least: i32, most: i32) -> Option<i32> {
    let number = sent.get(name)?.as_f64()?;
    let number = Some(number).filter(|number| number.fract() == 0.0)?;
    Some(number.clamp(f64::from(least), f64::from(most)) as i32)
}

/// Every setting, or only those that change.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter(db, member).await?;
    if !cell.is_owner {
        return Err(closed("api.wellbeing_owner_sets"));
    }
    // A channel of another server would take the alerts away from this one.
    let channel_id = cut_text(text(sent.get("alertChannelId")), 20);
    let is_ours =
        is_discord_id(channel_id) && channels::is_of_server(channel_id, cell.guild_id()).await?;
    let channel_id = is_ours.then(|| channel_id.to_owned());

    let transaction = db.begin().await?;
    let before = search!(Entity => GuildId eq cell.guild_id())
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let (changes, is_closing) = changes_of(&cell, before.as_ref(), &sent, channel_id)?;
    let after = create_or_change(&transaction, changes, &[Column::GuildId]).await?;
    let shortened = shorten_notes(&transaction, before.as_ref(), &after).await?;
    transaction.commit().await?;

    if shortened > 0 {
        let months = after.profile_retention_months;
        let details = format!("{shortened} note(s) de fiche ramenée(s) à {months} mois.");
        cell.noted(&engine, "Sécurité", ACTION, &details).await;
    }
    let details = in_words(db, &cell, before.as_ref(), &after).await;
    cell.noted(&engine, "Manuel", ACTION, &details).await;
    tell_changed(db, &cell, before.as_ref(), &after);
    if let Some(closes_at) = after.dissolution_at.filter(|_| is_closing) {
        closing::tell_planned(db, &cell, &after, closes_at);
        let closes_at = iso_date(&closes_at);
        let details = format!(
            "Désactivation de la cellule demandée, effective le {closes_at} sauf annulation."
        );
        cell.noted(&engine, "Sécurité", ACTION, &details).await;
    }
    Ok(config_answer(&after))
}

/// What `sent` writes, and whether it asks for the end of the cell. The first time,
/// what wasn't sent is as in a new cell.
fn changes_of(
    cell: &Cell,
    before: Option<&Model>,
    sent: &Value,
    channel_id: Option<String>,
) -> Result<(ActiveModel, bool), Failure> {
    let is_first = before.is_none();
    let is_active = before.is_some_and(|before| before.enabled);
    // `None` for a list left as it is.
    let list = |name: &str| {
        let list = sent.get(name);
        (is_first || list.is_some()).then(|| ids_in(list))
    };
    let (team_users, team_roles) = (list("teamUserIds"), list("teamRoleIds"));

    let kept_users = before.map_or(&[][..], |before| listed(&before.team_user_ids));
    let kept_roles = before.map_or(&[][..], |before| listed(&before.team_role_ids));
    let users_after = team_users.as_deref().unwrap_or(kept_users);
    let roles_after = team_roles.as_deref().unwrap_or(kept_roles);
    let had_someone = !kept_users.is_empty() || !kept_roles.is_empty();
    // It would close the cell at once, without saying so.
    if is_active && had_someone && users_after.is_empty() && roles_after.is_empty() {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.wellbeing_not_emptied",
        ));
    }
    // Who stands in for the others is named in the cell, and stops when they leave it.
    let backup = match sent.get("backupUserId") {
        Some(id) => Some(cut_text(text(Some(id)), 20)),
        None => before.and_then(|before| before.backup_user_id.as_deref()),
    };
    let backup = backup.filter(|id| users_after.iter().any(|user| user == id));

    let mut changes = ActiveModel {
        guild_id: Set(cell.guild_id().to_owned()),
        backup_user_id: Set(backup.map(str::to_owned)),
        ..Default::default()
    };
    if let Some(users) = team_users {
        changes.team_user_ids = Set(Some(users));
    }
    if let Some(roles) = team_roles {
        changes.team_role_ids = Set(Some(roles));
    }
    if let Some(users) = list("directorUserIds") {
        changes.director_user_ids = Set(Some(users));
    }
    if let Some(roles) = list("directorRoleIds") {
        changes.director_role_ids = Set(Some(roles));
    }
    if is_first || sent.get("alertChannelId").is_some() {
        changes.alert_channel_id = Set(channel_id);
    }
    if let Some(users) = list("alertUserIds") {
        let mut told: Vec<String> = Vec::new();
        for id in users {
            if told.len() < MOST_TOLD && !told.contains(&id) {
                told.push(id);
            }
        }
        changes.alert_user_ids = Set(Some(told));
    }
    if let Some(events) = sent.get("alertEvents") {
        let picked: Vec<&str> = strings_in(events).collect();
        let events = EVENTS.iter().filter(|event| picked.contains(event));
        changes.alert_events = Set(Some(events.map(|event| (*event).to_owned()).collect()));
    }

    let is_closing = is_active && switch(sent, "enabled") == Some(false);
    set_switches(&mut changes, sent, is_first, is_closing);
    if let Some(before) = before.filter(|_| is_closing) {
        closing::plan(cell, before, &mut changes);
    }
    if let Some(days) = whole(sent, "staleCriticalDays", 0, 90) {
        changes.stale_critical_days = Set(days);
    }
    if let Some(days) = whole(sent, "followUpDays", 0, 180) {
        changes.follow_up_days = Set(days);
    }
    if let Some(months) = whole(sent, "profileRetentionMonths", 1, 36) {
        changes.profile_retention_months = Set(months);
    }
    Ok((changes, is_closing))
}

fn set_switches(changes: &mut ActiveModel, sent: &Value, is_first: bool, is_closing: bool) {
    // The first time, a switch that wasn't sent takes its usual place.
    let or_usual = |name, usual| switch(sent, name).or(is_first.then_some(usual));
    // The cell stays open until its last day.
    if let Some(on) = or_usual("enabled", false).filter(|_| !is_closing) {
        changes.enabled = Set(on);
    }
    if let Some(on) = or_usual("requireReason", true) {
        changes.require_reason = Set(on);
    }
    if let Some(on) = or_usual("breakGlassApproval", false) {
        changes.break_glass_approval = Set(on);
    }
    if let Some(on) = or_usual("reportEnabled", false) {
        changes.report_enabled = Set(on);
    }
    if let Some(on) = switch(sent, "crisisProtocol") {
        changes.crisis_protocol = Set(on);
    }
    if let Some(on) = switch(sent, "sanctionSignal") {
        changes.sanction_signal = Set(on);
    }
    if let Some(on) = switch(sent, "distressWatch") {
        changes.distress_watch = Set(on);
    }
    if let Some(on) = switch(sent, "networkPool") {
        changes.network_pool = Set(on);
    }
}

/// Fewer months count for the notes already written; more of them prolong none.
async fn shorten_notes(
    transaction: &DatabaseTransaction,
    before: Option<&Model>,
    after: &Model,
) -> Result<usize, Failure> {
    let months = after.profile_retention_months;
    if before.is_none_or(|before| before.profile_retention_months <= months) {
        return Ok(0);
    }
    note_expiry::shorten(transaction, &after.guild_id, months).await
}

/// The change for the journal, with the names of the roles and of the members. One that
/// can't be read is left as an identifier: the settings are already saved.
async fn in_words(db: &ADb, cell: &Cell, before: Option<&Model>, after: &Model) -> String {
    let moved = moved(before, after);
    let server = server::server(cell.guild_id()).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let role_of = |id: &str| server?.roles.iter().find(|role| role.id == id);
    let members: Vec<&str> = moved
        .into_iter()
        .filter(|id| role_of(id).is_none())
        .collect();
    let names = identities::of_members(db, cell.guild_id(), &members, PICTURE).await;
    let names = names.unwrap_or_else(|error| {
        tracing::warn!(%error, "noms des membres de la cellule non lus");
        HashMap::new()
    });
    described(before, after, |id| match role_of(id) {
        Some(role) => format!("@{}", role.name),
        None => names
            .get(id)
            .map_or_else(|| id.to_owned(), |who| who.name.clone()),
    })
}

/// Tells those the cell told until now as well as those it tells from now on: nobody is
/// taken off the alerts in silence.
fn tell_changed(db: &ADb, cell: &Cell, before: Option<&Model>, after: &Model) {
    let mut told = after.clone();
    if let Some(before) = before {
        told.alert_channel_id = told
            .alert_channel_id
            .or_else(|| before.alert_channel_id.clone());
        told.alert_user_ids = joined(&before.alert_user_ids, &after.alert_user_ids);
        told.alert_events = joined(&before.alert_events, &after.alert_events);
    }
    let actor = alerts::mention(cell.user_id());
    let alert = alerts::Alert {
        event: alerts::CONFIG_CHANGE,
        actor_id: cell.user_id(),
        text: alerts::text_of("alert_config_change", &[("actor", &actor)]),
        also_told: Vec::new(),
    };
    alerts::send(db, &told, alert);
}

fn joined(before: &Option<Vec<String>>, after: &Option<Vec<String>>) -> Option<Vec<String>> {
    let both = [listed(before), listed(after)].concat();
    Some(both)
}
