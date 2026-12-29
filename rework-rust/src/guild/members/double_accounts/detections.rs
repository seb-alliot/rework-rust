//! What the staff decides about a member suspected of being another one's second
//! account, from the page of the double accounts; `/detections/{user_id}/restore`
//! takes a dismissal back.
use runique::prelude::serde_json::json;
use runique::sea_orm::{ConnectionTrait, TransactionTrait};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Doing, MemberInPath,
    decisions::{self, Decision, Server},
    enter,
    pairing::{self, Linking, Pair},
    refused,
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_sanctions::linked_account::LinkedAccountType;
use entities_servers::member_profile as profile;
use guild_core::{
    access::{InGuild, Own},
    language,
    network::data_server,
};

/// Refuses those who may not decide about a detection.
pub async fn check_detection_decision(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// The detection was right: `user_id` and `other` are one member's, and neither is
/// suspected anymore. Whoever calls it has gone through
/// [`check_detection_decision`].
pub async fn link(
    engine: &AEngine,
    member: &InGuild,
    user_id: &str,
    other: &str,
    reason: Option<&str>,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    if other.is_empty() {
        return Err(refused("api.detection_alt_missing"));
    }
    if !is_discord_id(user_id) || !is_discord_id(other) {
        return Err(refused("api.member_id_invalid"));
    }

    let pair = Pair::of(user_id, other);
    let lang = language::spoken_on(db, &member.guild_id).await;
    let usual_reason = lang.get("defaults.detection_reason");
    let linked_by = Some(member.session.user_id.as_str());
    let transaction = db.begin().await?;
    if let Some(pair) = &pair {
        let linking = Linking {
            pair,
            kind: LinkedAccountType::Automatic,
            reason: reason.unwrap_or(&usual_reason),
            metadata: None,
        };
        pairing::write_link(&transaction, linked_by, &data_id, linking).await?;
    }
    suspect(&transaction, &data_id, &[user_id, other], false).await?;
    transaction.commit().await?;

    if let Some(pair) = &pair {
        let server = Server {
            own: &member.guild_id,
            data: &data_id,
        };
        pairing::tell_linked(db, server, linked_by, pair).await;
    }
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

/// The detection was wrong. Whoever calls it has gone through
/// [`check_detection_decision`].
pub async fn dismiss(engine: &AEngine, member: &InGuild, user_id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let server = Server {
        own: &member.guild_id,
        data: &data_id,
    };

    suspect(db, &data_id, &[user_id], false).await?;
    let moderator_id = &member.session.user_id;
    decisions::label_samples(db, server, &[user_id], Decision::Dismissed, moderator_id).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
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
    Ok(Json(json!({ "success": true })).into_response())
}

/// Marks `accounts` as suspected of being second accounts, or clears them.
async fn suspect<C: ConnectionTrait>(
    db: &C,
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
