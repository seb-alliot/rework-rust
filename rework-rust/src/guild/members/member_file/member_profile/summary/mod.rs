//! What a member weighs on the server: level, reputation, money, invitations,
//! support, and the signals the staff should look at.
//!
//! Each part is read alone and gives its empty value when it fails: a sheet
//! without the balance is worth more than no sheet.
mod key_dates;
mod moderation_record;
mod signals;

use std::future::Future;

use chrono::TimeDelta;
use chrono_tz::Tz;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
    utils::aliases::ADb,
};

use super::{Servers, to_tenth};
use entities_community_life::{giveaway, suggestion};
use entities_games::rpg_profile as wallet;
use entities_measures::member_invite as arrival;
use entities_progression::{
    member_level as level, reputation_vote as vote, reputation_vote::ReputationVoteKind,
};
use entities_questionnaires::custom_form_submission as answer;
use entities_servers::member_profile as profile;
use entities_support::{
    ticket::{self, TicketStatus},
    ticket_satisfaction as rating,
};
use moderation_record::{Moderation, joins, moderation};
use sea_query::{Expr, extension::postgres::PgExpr};
use signals::{Seen, signals};

pub(crate) use moderation_record::{RECENT_WARNS, STILL_IN_FORCE};

/// The invitations read to count those who stayed.
const MOST_INVITED: u64 = 5_000;

const WEEK: TimeDelta = TimeDelta::days(7);

const PENDING: &str = "PENDING";

pub async fn summary_of_member(db: &ADb, servers: Servers<'_>, user_id: &str, zone: Tz) -> Value {
    let Servers { own, data } = servers;
    let (
        identity,
        level,
        reputation,
        economy,
        invited,
        support,
        community,
        moderation,
        joins,
        birthday,
        sanction_end,
    ) = tokio::join!(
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
        tolerated("anniversaire", None, key_dates::birthday(db, data, user_id)),
        tolerated(
            "fin de sanction",
            None,
            key_dates::sanction_end(db, data, user_id)
        ),
    );

    let left_within_week = invited
        .iter()
        .filter(|(joined, left)| left.is_some_and(|left| left - *joined < WEEK))
        .count();
    let still_here = invited.iter().filter(|(_, left)| left.is_none()).count();
    // Who left no longer celebrates the day they joined.
    let joined = identity.and_then(|(_, joined, left, _)| joined.filter(|_| left.is_none()));
    let key_dates = key_dates::key_dates(zone, joined, birthday, sanction_end);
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
        "keyDates": key_dates,
    })
}

/// What `part` reads, `empty` when it can't be read.
async fn tolerated<T>(name: &str, empty: T, part: impl Future<Output = Result<T, DbErr>>) -> T {
    part.await.unwrap_or_else(|error| {
        tracing::warn!(%error, part = name, "partie de la fiche membre illisible");
        empty
    })
}

/// When the account was created, when it joined, when it left, and whether it is
/// suspected to be a second account.
type Identity = Option<(
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    bool,
)>;

async fn identity(db: &ADb, data_id: &str, user_id: &str) -> Result<Identity, DbErr> {
    profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::AccountCreatedAt,
            profile::Column::GuildJoinedAt,
            profile::Column::GuildLeftAt,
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

/// A signal whose text tells a number.
fn counted(key: &str, tone: &str, count: u64) -> Value {
    json!({
        "key": key,
        "label": tf(&format!("api.member_signal_{key}"), &[count]),
        "tone": tone,
        "count": count,
    })
}
