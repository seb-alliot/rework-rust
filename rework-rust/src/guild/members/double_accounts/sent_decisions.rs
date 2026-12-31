//! What the API is sent about the links and the detections: `/linked-accounts/{id}`,
//! `/linked-groups` and `/detections/{user_id}/link` or `/dismiss`.
// Bot: members.ts, linkedSanctionService.ts (`setPrimaryAccount`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::TransactionTrait,
    translation::t,
};

use super::{
    Doing, MemberInPath, detections, enter,
    groups::{Group, groups},
    link_changes::{check_link_decision, check_link_removal, decide, remove},
};
use base_database::whole_row::whole_row;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, succeeded},
};
use base_writing::{format::is_discord_id, sent_values::text};
use entities_sanctions::{
    linked_account::LinkedAccountStatus,
    linked_account_primary::{ActiveModel, Column, Entity},
};
use guild_core::{
    access::{InGuild, Own},
    hold_server, journal,
    network::data_server,
};
use guild_moderation::applied_sanctions::linked_accounts::{accounts_of, catch_up};

/// `PATCH /linked-accounts/{id}`: `{ status }`, `VALIDATED` or `REJECTED`.
pub async fn decide_link(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, id)): Path<(String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    check_link_decision(&engine.db, &member).await?;
    let status = text(sent.get("status"));
    let is_confirmed = if status == LinkedAccountStatus::Validated.db_value() {
        true
    } else if status == LinkedAccountStatus::Rejected.db_value() {
        false
    } else if status.is_empty() {
        return Err(Failure::wrong("api.link_status_missing"));
    } else {
        return Err(Failure::wrong("api.link_status_invalid"));
    };
    let link = decide(&engine, &member, &id, is_confirmed).await?;
    Ok(Json(whole_row(&link)).into_response())
}

/// `DELETE /linked-accounts/{id}`
pub async fn remove_link(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    check_link_removal(&engine.db, &member).await?;
    remove(&engine, &member, &id).await?;
    Ok(done())
}

/// `GET /linked-groups`
pub async fn read_groups(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let groups = groups(&engine.db, &member).await?;
    let shown: Vec<Value> = groups.into_iter().map(shown_group).collect();
    Ok(Json(json!({ "groups": shown })).into_response())
}

fn shown_group(Group { accounts }: Group) -> Value {
    let main = accounts.iter().find(|account| account.is_primary);
    let main = main.map(|account| account.user_id.clone());
    let accounts: Vec<Value> = accounts
        .into_iter()
        .map(|account| {
            json!({
                "userId": account.user_id,
                "username": account.username,
                "avatarUrl": account.avatar_url,
            })
        })
        .collect();
    json!({ "primaryId": main, "accounts": accounts })
}

/// `PUT /linked-groups/primary`: `{ userId }`.
pub async fn send_main_account(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    choose_main_account(&engine, &member, text(sent.get("userId"))).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Makes `user_id` the main account of its group, then applies to the group what follows
/// from it.
pub async fn choose_main_account(
    engine: &AEngine,
    member: &InGuild,
    user_id: &str,
) -> Result<(), Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    check_link_decision(db, member).await?;
    if !is_discord_id(user_id) {
        return Err(Failure::wrong("api.main_account_missing"));
    }
    if !make_main(engine, guild_id, &member.session.user_id, user_id).await? {
        let why = t("api.main_account_alone");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let entry = journal::Entry {
        module: "Membres",
        action: "Compte principal",
        details: &format!("Compte principal du groupe : {user_id}"),
        kind: "Settings",
        channel_id: None,
    };
    journal::note_about(db, member, entry, format!("Compte: {user_id}")).await;
    Ok(())
}

/// [`choose_main_account`] without its checks; `false` for an account linked to no other.
pub async fn make_main(
    engine: &AEngine,
    guild_id: &str,
    chosen_by: &str,
    user_id: &str,
) -> Result<bool, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let transaction = db.begin().await?;
    // Two choices at once would leave the group with two main accounts.
    hold_server(&transaction, &data_id).await?;
    let accounts = accounts_of(&transaction, &data_id, user_id).await?;
    if accounts.len() < 2 {
        return Ok(false);
    }
    Entity::delete_many()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::UserId.is_in(accounts))
        .exec(&transaction)
        .await?;
    let chosen = ActiveModel {
        guild_id: Set(data_id.clone()),
        user_id: Set(user_id.to_string()),
        set_by_user_id: Set(Some(chosen_by.to_string())),
        ..Default::default()
    };
    chosen.insert(&transaction).await?;
    transaction.commit().await?;

    catch_up(db, guild_id, &data_id, &[user_id]).await;
    forget_server_at_once(engine, guild_id).await;
    Ok(true)
}

/// `POST /detections/{user_id}/link`: `{ altUserId, reason? }`.
pub async fn link_detected(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let reason = Some(text(sent.get("reason"))).filter(|reason| !reason.is_empty());
    let other = text(sent.get("altUserId"));
    detections::link(&engine, &member, &user_id, other, reason).await?;
    Ok(done())
}

/// `POST /detections/{user_id}/dismiss`
pub async fn dismiss_detected(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    detections::dismiss(&engine, &member, &user_id).await?;
    Ok(done())
}

fn done() -> Response {
    succeeded()
}
