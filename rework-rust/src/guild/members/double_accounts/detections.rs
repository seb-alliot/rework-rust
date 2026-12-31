//! What the staff decides about a member suspected of being another one's second
//! account, from the page of the double accounts; `/detections/{user_id}/restore`
//! takes a dismissal back.

use runique::{
    prelude::*,
    sea_orm::{ConnectionTrait, TransactionTrait},
};

use super::{
    Doing, MemberInPath,
    decisions::{self, Decision, Server},
    enter,
    pairing::{self, Linking, Pair},
};
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::{Failure, succeeded};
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
    if other.is_empty() {
        return Err(Failure::wrong("api.detection_alt_missing"));
    }
    if !is_discord_id(user_id) || !is_discord_id(other) {
        return Err(Failure::wrong("api.member_id_invalid"));
    }

    let lang = language::spoken_on(db, &member.guild_id).await;
    let usual_reason = lang.get("defaults.detection_reason");
    let decided = Decided {
        accounts: &[user_id, other],
        by: &member.session.user_id,
        keeps_score: true,
    };
    let reason = reason.unwrap_or(&usual_reason);
    confirm(engine, &member.guild_id, decided, reason).await?;
    Ok(())
}

/// The detection was wrong. Whoever calls it has gone through
/// [`check_detection_decision`].
pub async fn dismiss(engine: &AEngine, member: &InGuild, user_id: &str) -> Result<(), Failure> {
    let decided = Decided {
        accounts: &[user_id],
        by: &member.session.user_id,
        keeps_score: true,
    };
    clear(engine, &member.guild_id, decided).await?;
    Ok(())
}

/// The accounts of a detection, and who of the staff decided about it.
#[derive(Clone, Copy)]
pub struct Decided<'a> {
    pub accounts: &'a [&'a str],
    pub by: &'a str,
    /// Whether their profile keeps what the detection weighed.
    pub keeps_score: bool,
}

/// Links the two accounts, which nobody suspects anymore.
pub async fn confirm(
    engine: &AEngine,
    guild_id: &str,
    decided: Decided<'_>,
    reason: &str,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let linked_by = Some(decided.by);
    let pair = match decided.accounts {
        [account, other] => Pair::of(account, other),
        _ => None,
    };
    let transaction = db.begin().await?;
    if let Some(pair) = &pair {
        let linking = Linking {
            pair,
            kind: LinkedAccountType::Automatic,
            reason,
            metadata: None,
        };
        pairing::write_link(&transaction, linked_by, &data_id, linking).await?;
    }
    settle(&transaction, &data_id, decided).await?;
    transaction.commit().await?;

    if let Some(pair) = &pair {
        let server = Server {
            own: guild_id,
            data: &data_id,
        };
        pairing::tell_linked(db, server, linked_by, pair).await;
    }
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}

/// Nobody suspects the accounts anymore, and the bot learns it was wrong.
pub async fn clear(engine: &AEngine, guild_id: &str, decided: Decided<'_>) -> Result<(), DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let server = Server {
        own: guild_id,
        data: &data_id,
    };
    settle(&**db, &data_id, decided).await?;
    let Decided { accounts, by, .. } = decided;
    decisions::label_samples(db, server, accounts, Decision::Dismissed, by).await;
    forget_server_at_once(engine, guild_id).await;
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

    let suspected = profile::ActiveModel {
        is_suspected_dc: Set(true),
        ..Default::default()
    };
    mark(&**db, &data_id, &[user_id.as_str()], suspected).await?;
    decisions::dismissal_undone(db, server, &user_id).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(succeeded())
}

async fn settle<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    decided: Decided<'_>,
) -> Result<(), DbErr> {
    let mut settled = profile::ActiveModel {
        is_suspected_dc: Set(false),
        ..Default::default()
    };
    if !decided.keeps_score {
        settled.dc_score = Set(None);
    }
    mark(db, data_id, decided.accounts, settled).await
}

/// Writes `marks` on the profile of each of `accounts`.
async fn mark<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    accounts: &[&str],
    mut marks: profile::ActiveModel,
) -> Result<(), DbErr> {
    marks.updated_at = Set(now());
    profile::Entity::update_many()
        .set(marks)
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(accounts.iter().copied()))
        .exec(db)
        .await?;
    Ok(())
}
