//! What a member weighs on the server: level, reputation, money, invitations,
//! support, and the signals the staff should look at.
//!
//! Each part is read alone and gives its empty value when it fails: a sheet
//! without the balance is worth more than no sheet.
use std::future::Future;

use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::Condition;
use sea_query::{Expr, extension::postgres::PgExpr};

use super::{Servers, to_tenth};
use crate::{
    common::db::now,
    entities::{
        custom_form_submission as answer, giveaway,
        linked_account::{self, LinkedAccountStatus},
        member_invite as arrival, member_level as level, member_profile as profile,
        member_report as report,
        reputation_vote::{self as vote, ReputationVoteKind},
        rpg_profile as wallet,
        sanction::{self, SanctionStatus, SanctionType},
        suggestion,
        ticket::{self, TicketStatus},
        ticket_satisfaction as rating,
    },
};

/// The invitations read to count those who stayed.
const MOST_INVITED: u64 = 5_000;

/// How long a warning stays a recent one.
const RECENT_WARNS: TimeDelta = TimeDelta::days(30);

const WEEK: TimeDelta = TimeDelta::days(7);

const PENDING: &str = "PENDING";

pub async fn of(db: &ADb, servers: Servers<'_>, user_id: &str) -> Value {
    let Servers { own, data } = servers;
    let (identity, level, reputation, economy, invited, support, community, moderation, joins) = tokio::join!(
        tolerated("profil", None, identity(db, data, user_id)),
        tolerated("niveau", Value::Null, level(db, data, user_id)),
        tolerated(
            "réputation",
            json!({ "received": 0, "given": 0 }),
            reputation(db, data, user_id)
        ),
        tolerated("économie", Value::Null, economy(db, data, user_id)),
        tolerated("invitations", Vec::new(), invited(db, own, user_id)),
        tolerated(
            "support",
            json!({ "tickets": 0, "openTickets": 0, "averageRating": null, "ratings": 0 }),
            support(db, data, user_id)
        ),
        tolerated(
            "communauté",
            json!({ "suggestions": 0, "forms": 0, "giveawayWins": 0 }),
            community(db, data, user_id)
        ),
        tolerated(
            "modération",
            Moderation::default(),
            moderation(db, data, user_id)
        ),
        tolerated("arrivées", 0, joins(db, own, user_id)),
    );

    let left_within_week = invited
        .iter()
        .filter(|(joined, left)| left.is_some_and(|left| left - *joined < WEEK))
        .count();
    let still_here = invited.iter().filter(|(_, left)| left.is_none()).count();
    let signals = signals(&Seen {
        identity,
        moderation,
        joins,
        invited: invited.len(),
        invited_left_within_week: left_within_week,
    });
    json!({
        "level": level,
        "reputation": reputation,
        "economy": economy,
        "invites": {
            "total": invited.len(),
            "stillHere": still_here,
            "leftWithinWeek": left_within_week,
        },
        "support": support,
        "community": community,
        "joins": joins,
        "signals": signals,
    })
}

/// What `part` reads, `empty` when it can't be read.
async fn tolerated<T>(name: &str, empty: T, part: impl Future<Output = Result<T, DbErr>>) -> T {
    part.await.unwrap_or_else(|error| {
        tracing::warn!(%error, part = name, "partie de la fiche membre illisible");
        empty
    })
}

/// When the account was created, when it joined, and whether it is suspected
/// to be a second account.
type Identity = Option<(Option<NaiveDateTime>, Option<NaiveDateTime>, bool)>;

async fn identity(db: &ADb, data_id: &str, user_id: &str) -> Result<Identity, DbErr> {
    profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::AccountCreatedAt,
            profile::Column::GuildJoinedAt,
            profile::Column::IsSuspectedDc,
        ])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.eq(user_id))
        .into_tuple()
        .one(db)
        .await
}

async fn level(db: &ADb, data_id: &str, user_id: &str) -> Result<Value, DbErr> {
    let reached: Option<(i32, i32)> = level::Entity::find()
        .select_only()
        .columns([level::Column::Level, level::Column::Xp])
        .filter(level::Column::GuildId.eq(data_id))
        .filter(level::Column::UserId.eq(user_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some((reached, xp)) = reached else {
        return Ok(Value::Null);
    };
    let ahead = level::Entity::find()
        .filter(level::Column::GuildId.eq(data_id))
        .filter(level::Column::Xp.gt(xp))
        .count(db)
        .await?;
    Ok(json!({ "level": reached, "xp": xp, "rank": ahead + 1 }))
}

async fn reputation(db: &ADb, data_id: &str, user_id: &str) -> Result<Value, DbErr> {
    let received = vote::Entity::find()
        .select_only()
        .column_as(vote::Column::Value.sum(), "received")
        .filter(vote::Column::GuildId.eq(data_id))
        .filter(vote::Column::ReceiverId.eq(user_id))
        .into_tuple::<Option<i64>>()
        .one(db);
    // An adjustment is written by the staff: only the votes were given.
    let given = vote::Entity::find()
        .filter(vote::Column::GuildId.eq(data_id))
        .filter(vote::Column::GiverId.eq(user_id))
        .filter(vote::Column::Kind.eq(ReputationVoteKind::Vote))
        .count(db);
    let (received, given) = tokio::try_join!(received, given)?;
    Ok(json!({ "received": received.flatten().unwrap_or(0), "given": given }))
}

async fn economy(db: &ADb, data_id: &str, user_id: &str) -> Result<Value, DbErr> {
    let balance: Option<i32> = wallet::Entity::find()
        .select_only()
        .column(wallet::Column::Balance)
        .filter(wallet::Column::GuildId.eq(data_id))
        .filter(wallet::Column::UserId.eq(user_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some(balance) = balance else {
        return Ok(Value::Null);
    };
    let ahead = wallet::Entity::find()
        .filter(wallet::Column::GuildId.eq(data_id))
        .filter(wallet::Column::Balance.gt(balance))
        .count(db)
        .await?;
    Ok(json!({ "balance": balance, "rank": ahead + 1 }))
}

/// When each member they invited joined, and left.
type Invited = Vec<(NaiveDateTime, Option<NaiveDateTime>)>;

async fn invited(db: &ADb, guild_id: &str, user_id: &str) -> Result<Invited, DbErr> {
    arrival::Entity::find()
        .select_only()
        .columns([arrival::Column::JoinedAt, arrival::Column::LeftAt])
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::InviterId.eq(user_id))
        .limit(MOST_INVITED)
        .into_tuple()
        .all(db)
        .await
}

async fn support(db: &ADb, data_id: &str, user_id: &str) -> Result<Value, DbErr> {
    let opened = || {
        ticket::Entity::find()
            .filter(ticket::Column::GuildId.eq(data_id))
            .filter(ticket::Column::UserId.eq(user_id))
    };
    let still_open = opened()
        .filter(ticket::Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
        .count(db);
    let ratings = rating::Entity::find()
        .select_only()
        .column_as(rating::Column::Rating.sum(), "stars")
        .column_as(rating::Column::Id.count(), "ratings")
        .filter(rating::Column::GuildId.eq(data_id))
        .filter(rating::Column::UserId.eq(user_id))
        .into_tuple::<(Option<i64>, i64)>()
        .one(db);
    let (tickets, still_open, ratings) = tokio::try_join!(opened().count(db), still_open, ratings)?;
    let (stars, ratings) = ratings.unwrap_or_default();
    let average = stars
        .filter(|_| ratings > 0)
        .map(|stars| to_tenth(stars as f64 / ratings as f64));
    Ok(json!({
        "tickets": tickets,
        "openTickets": still_open,
        "averageRating": average,
        "ratings": ratings,
    }))
}

async fn community(db: &ADb, data_id: &str, user_id: &str) -> Result<Value, DbErr> {
    let suggestions = suggestion::Entity::find()
        .filter(suggestion::Column::GuildId.eq(data_id))
        .filter(suggestion::Column::UserId.eq(user_id))
        .count(db);
    let forms = answer::Entity::find()
        .filter(answer::Column::GuildId.eq(data_id))
        .filter(answer::Column::UserId.eq(user_id))
        .count(db);
    let wins = giveaway::Entity::find()
        .filter(giveaway::Column::GuildId.eq(data_id))
        .filter(won_by(user_id))
        .count(db);
    let (suggestions, forms, wins) = tokio::try_join!(suggestions, forms, wins)?;
    Ok(json!({ "suggestions": suggestions, "forms": forms, "giveawayWins": wins }))
}

/// The giveaways `user_id` is among the winners of.
pub fn won_by(user_id: &str) -> Expr {
    Expr::col(giveaway::Column::Winners).contains(vec![user_id.to_string()])
}

#[derive(Clone, Copy, Default)]
struct Moderation {
    active_sanctions: u64,
    recent_warns: u64,
    pending_reports: u64,
    linked_accounts: u64,
}

async fn moderation(db: &ADb, data_id: &str, user_id: &str) -> Result<Moderation, DbErr> {
    let in_force = || {
        sanction::Entity::find()
            .filter(sanction::Column::GuildId.eq(data_id))
            .filter(sanction::Column::TargetUserId.eq(user_id))
            .filter(sanction::Column::ArchivedAt.is_null())
    };
    let active_sanctions = in_force()
        .filter(sanction::Column::Status.eq(SanctionStatus::Active))
        .filter(sanction::Column::Kind.is_in([
            SanctionType::Timeout,
            SanctionType::TempBan,
            SanctionType::Ban,
        ]))
        .count(db);
    let recent_warns = in_force()
        .filter(sanction::Column::Kind.eq(SanctionType::Warn))
        .filter(sanction::Column::CreatedAt.gte(now() - RECENT_WARNS))
        .count(db);
    let pending_reports = report::Entity::find()
        .filter(report::Column::GuildId.eq(data_id))
        .filter(report::Column::TargetId.eq(user_id))
        .filter(report::Column::Status.eq(PENDING))
        .count(db);
    let linked_accounts = linked_account::Entity::find()
        .filter(linked_account::Column::GuildId.eq(data_id))
        .filter(linked_account::Column::Status.eq(LinkedAccountStatus::Validated))
        .filter(
            Condition::any()
                .add(linked_account::Column::User1Id.eq(user_id))
                .add(linked_account::Column::User2Id.eq(user_id)),
        )
        .count(db);
    let (active_sanctions, recent_warns, pending_reports, linked_accounts) = tokio::try_join!(
        active_sanctions,
        recent_warns,
        pending_reports,
        linked_accounts
    )?;
    Ok(Moderation {
        active_sanctions,
        recent_warns,
        pending_reports,
        linked_accounts,
    })
}

/// How many times they joined the server.
async fn joins(db: &ADb, guild_id: &str, user_id: &str) -> Result<u64, DbErr> {
    arrival::Entity::find()
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::UserId.eq(user_id))
        .count(db)
        .await
}

/// What the signals are drawn from.
struct Seen {
    identity: Identity,
    moderation: Moderation,
    joins: u64,
    invited: usize,
    invited_left_within_week: usize,
}

/// A warning for two of them or more within the month.
const WARNS_NOTICED: u64 = 2;

/// An account this young when it joined is told to the staff.
const VERY_YOUNG_DAYS: i64 = 7;
const YOUNG_DAYS: i64 = 30;

const JOINS_NOTICED: u64 = 3;

/// Below that many invited members, those who left say nothing.
const INVITED_NOTICED: usize = 5;

/// What deserves attention, the most serious first. Each signal reads alone:
/// the dashboard translates it from `key` and `count`, `label` is for the
/// other readers of the route.
fn signals(seen: &Seen) -> Vec<Value> {
    let Moderation {
        active_sanctions,
        recent_warns,
        pending_reports,
        linked_accounts,
    } = seen.moderation;
    let mut signals = Vec::new();
    if active_sanctions > 0 {
        signals.push(counted("active_sanction", "danger", active_sanctions));
    }
    if seen.identity.is_some_and(|(.., is_suspected)| is_suspected) {
        signals.push(json!({
            "key": "suspected_alt",
            "label": t("api.member_signal_suspected_alt"),
            "tone": "danger",
        }));
    }
    if pending_reports > 0 {
        signals.push(counted("reports", "warning", pending_reports));
    }
    if recent_warns >= WARNS_NOTICED {
        signals.push(counted("warns", "warning", recent_warns));
    }
    if let Some((Some(created), Some(joined), _)) = seen.identity {
        let age = joined - created;
        if age < TimeDelta::days(VERY_YOUNG_DAYS) {
            signals.push(counted("young_account", "warning", VERY_YOUNG_DAYS as u64));
        } else if age < TimeDelta::days(YOUNG_DAYS) {
            signals.push(counted("young_account", "info", YOUNG_DAYS as u64));
        }
    }
    if linked_accounts > 0 {
        signals.push(counted("linked", "info", linked_accounts));
    }
    if seen.joins >= JOINS_NOTICED {
        signals.push(counted("rejoins", "info", seen.joins));
    }
    if seen.invited >= INVITED_NOTICED && seen.invited_left_within_week * 2 >= seen.invited {
        signals.push(json!({
            "key": "invite_churn",
            "label": t("api.member_signal_invite_churn"),
            "tone": "warning",
        }));
    }
    signals
}

/// A signal whose text tells a number.
fn counted(key: &str, tone: &str, count: u64) -> Value {
    json!({
        "key": key,
        "label": tf(&format!("api.member_signal_{key}"), &[count]),
        "tone": tone,
        "count": count,
    })
}
