//! What a member weighs on the server: level, reputation, money, invitations,
//! support, and the signals the staff should look at.
//!
//! Each part is read alone and gives its empty value when it fails: a sheet
//! without the balance is worth more than no sheet.
mod key_dates;
mod moderation_record;
mod ranks;
mod signals;

use std::future::Future;

use chrono::TimeDelta;
use chrono_tz::Tz;
use runique::{prelude::*, utils::aliases::ADb};

use super::{Servers, to_tenth};
use entities_community_life::{giveaway, suggestion};
use entities_measures::member_invite as arrival;
use entities_progression::{reputation_vote as vote, reputation_vote::ReputationVoteKind};
use entities_questionnaires::custom_form_submission as answer;
use entities_servers::member_profile as profile;
use entities_support::{
    ticket::{self, TicketStatus},
    ticket_satisfaction as rating,
};
use key_dates::KeyDate;
use moderation_record::{Moderation, joins, moderation};
use sea_orm::Condition;
use sea_query::{Asterisk, Expr, Func, extension::postgres::PgExpr};
use signals::{Seen, Signal, signals};

pub(crate) use moderation_record::{RECENT_WARNS, STILL_IN_FORCE};

/// The invitations read to count those who stayed.
const MOST_INVITED: u64 = 5_000;

const WEEK: TimeDelta = TimeDelta::days(7);

const PENDING: &str = "PENDING";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    level: Option<ranks::Level>,
    reputation: Reputation,
    economy: Option<ranks::Money>,
    invites: Invites,
    support: Support,
    community: Community,
    joins: u64,
    signals: Vec<Signal>,
    key_dates: Vec<KeyDate>,
}

/// The points received, and how many votes were given.
#[derive(Default, Serialize)]
struct Reputation {
    received: i64,
    given: u64,
}

/// The members they invited.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Invites {
    total: usize,
    still_here: usize,
    left_within_week: usize,
}

/// Their tickets, and how they rated the answers.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Support {
    tickets: i64,
    open_tickets: i64,
    average_rating: Option<f64>,
    ratings: i64,
}

/// What they took part in.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    suggestions: u64,
    forms: u64,
    giveaway_wins: u64,
}

pub async fn summary_of_member(db: &ADb, servers: Servers<'_>, user_id: &str, zone: Tz) -> Summary {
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
        tolerated("niveau", None, ranks::level(db, data, user_id)),
        tolerated(
            "réputation",
            Reputation::default(),
            reputation(db, data, user_id)
        ),
        tolerated("économie", None, ranks::economy(db, data, user_id)),
        tolerated("invitations", Vec::new(), invited(db, own, user_id)),
        tolerated("support", Support::default(), support(db, data, user_id)),
        tolerated(
            "communauté",
            Community::default(),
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
    Summary {
        level,
        reputation,
        economy,
        invites: Invites {
            total: invited.len(),
            still_here,
            left_within_week,
        },
        support,
        community,
        joins,
        signals,
        key_dates,
    }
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

async fn reputation(db: &ADb, data_id: &str, user_id: &str) -> Result<Reputation, DbErr> {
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
    Ok(Reputation {
        received: received.flatten().unwrap_or(0),
        given,
    })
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

async fn support(db: &ADb, data_id: &str, user_id: &str) -> Result<Support, DbErr> {
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let still_open = Condition::all()
        .add(ticket::Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]));
    let opened = ticket::Entity::find()
        .select_only()
        .column_as(ticket::Column::Id.count(), "tickets")
        .expr_as(count(still_open), "still_open")
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(ticket::Column::UserId.eq(user_id))
        .into_tuple::<(i64, i64)>()
        .one(db);
    let ratings = rating::Entity::find()
        .select_only()
        .column_as(rating::Column::Rating.sum(), "stars")
        .column_as(rating::Column::Id.count(), "ratings")
        .filter(rating::Column::GuildId.eq(data_id))
        .filter(rating::Column::UserId.eq(user_id))
        .into_tuple::<(Option<i64>, i64)>()
        .one(db);
    let (opened, ratings) = tokio::try_join!(opened, ratings)?;
    let (tickets, open_tickets) = opened.unwrap_or_default();
    let (stars, ratings) = ratings.unwrap_or_default();
    let average_rating = stars
        .filter(|_| ratings > 0)
        .map(|stars| to_tenth(stars as f64 / ratings as f64));
    Ok(Support {
        tickets,
        open_tickets,
        average_rating,
        ratings,
    })
}

async fn community(db: &ADb, data_id: &str, user_id: &str) -> Result<Community, DbErr> {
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
    let (suggestions, forms, giveaway_wins) = tokio::try_join!(suggestions, forms, wins)?;
    Ok(Community {
        suggestions,
        forms,
        giveaway_wins,
    })
}

/// The giveaways `user_id` is among the winners of.
pub fn won_by(user_id: &str) -> Expr {
    Expr::col(giveaway::Column::Winners).contains(vec![user_id.to_string()])
}
