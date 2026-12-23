//! `/detections/{user_id}/link`, `/dismiss` and `/restore`: what the staff
//! decides about a member suspected of being another one's second account.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Doing, MemberInPath,
    decisions::{self, Decision, Server},
    enter,
    pairing::{self, Linking, Pair},
    refused,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::now, format::is_discord_id, request::JsonBody, response::Failure, sent_values::text,
    },
    entities::{linked_account::LinkedAccountType, member_profile as profile},
    guild::{access::Own, network::data_server},
};

const USUAL_REASON: &str = "Lié depuis le dashboard (détection).";

/// `POST /detections/{user_id}/link`: `{ altUserId, reason? }`. The detection
/// was right: both accounts are one member's, and neither is suspected anymore.
pub async fn link(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let other = text(body.get("altUserId"));
    let reason = match text(body.get("reason")) {
        "" => USUAL_REASON,
        given => given,
    };
    if other.is_empty() {
        return Err(refused("api.detection_alt_missing"));
    }
    if !is_discord_id(&user_id) || !is_discord_id(other) {
        return Err(refused("api.member_id_invalid"));
    }

    if let Some(pair) = Pair::of(&user_id, other) {
        let linking = Linking {
            pair: &pair,
            kind: LinkedAccountType::Automatic,
            reason,
            metadata: None,
        };
        pairing::link(db, &member, &data_id, linking).await?;
    }
    if let Err(error) = suspect(db, &data_id, &[user_id.as_str(), other], false).await {
        tracing::warn!(%error, "soupçon non levé après la liaison");
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(succeeded())
}

/// `POST /detections/{user_id}/dismiss`: the detection was wrong.
pub async fn dismiss(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let server = Server {
        own: &member.guild_id,
        data: &data_id,
    };

    suspect(db, &data_id, &[user_id.as_str()], false).await?;
    let moderator_id = &member.session.user_id;
    decisions::decided(
        db,
        server,
        &[user_id.as_str()],
        Decision::Dismissed,
        moderator_id,
    )
    .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(succeeded())
}

/// `POST /detections/{user_id}/restore`: the dismissal was a mistake.
pub async fn restore(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let server = Server {
        own: &member.guild_id,
        data: &data_id,
    };

    suspect(db, &data_id, &[user_id.as_str()], true).await?;
    decisions::dismissal_undone(db, server, &user_id).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(succeeded())
}

/// Marks `accounts` as suspected of being second accounts, or clears them.
async fn suspect(
    db: &ADb,
    data_id: &str,
    accounts: &[&str],
    is_suspected: bool,
) -> Result<(), DbErr> {
    profile::Entity::update_many()
        .col_expr(profile::Column::IsSuspectedDc, Expr::value(is_suspected))
        .col_expr(profile::Column::UpdatedAt, Expr::value(now()))
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(accounts.iter().copied()))
        .exec(db)
        .await?;
    Ok(())
}

fn succeeded() -> Response {
    let answer: Value = json!({ "success": true });
    Json(answer).into_response()
}
