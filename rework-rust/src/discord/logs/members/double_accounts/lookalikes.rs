//! The members created, named, arrived or pictured like the newcomer.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Select};

use super::{Newcomer, Raised, about, first_about, strengthen};
use base_database::db::now;
use entities_servers::member_profile::{Column, Entity};
use guild_members::double_accounts::{
    evidence::{base_of, likeness},
    young_accounts::said_age,
};

const CREATED_CLOSE: TimeDelta = TimeDelta::minutes(15);
const JOINED_CLOSE: TimeDelta = TimeDelta::minutes(10);
/// The members whose name is compared.
const JOINED_SINCE: TimeDelta = TimeDelta::days(30);
const MOST_NAMES: u64 = 200;
const ALIKE: f64 = 0.75;
const SHORTEST_BASE: usize = 3;
const LONGEST_NUMBER: usize = 4;
/// Discord's identifiers tell when they were given, in milliseconds above 22 bits: here
/// five seconds.
const IN_A_ROW: u64 = 5 * 1000 * 4096;

pub(super) async fn look(newcomer: &Newcomer<'_>, raised: &mut Raised) -> Result<(), DbErr> {
    created_close(newcomer, raised).await?;
    named_alike(newcomer, raised).await?;
    joined_close(newcomer, raised).await?;
    pictured_alike(newcomer, raised).await?;
    let in_a_row = |other: &&String| {
        let ids = (newcomer.user_id.parse::<u64>(), other.parse::<u64>());
        matches!(ids, (Ok(own), Ok(other)) if own.abs_diff(other) < IN_A_ROW)
    };
    let in_a_row: Vec<String> = raised.alts.iter().filter(in_a_row).cloned().collect();
    for other in in_a_row {
        let label = format!("IDs Discord séquentiels avec <@{other}>");
        raised.add(about("sequential_ids", 40, &other, label));
    }
    Ok(())
}

/// The other members of the server.
fn others(newcomer: &Newcomer<'_>) -> Select<Entity> {
    Entity::find()
        .filter(Column::GuildId.eq(newcomer.data_id))
        .filter(Column::UserId.ne(newcomer.user_id))
}

/// Those whose date in `column` is within `margin` of `date`, and how far.
async fn close_to(
    newcomer: &Newcomer<'_>,
    column: Column,
    (date, margin): (NaiveDateTime, TimeDelta),
    most: u64,
) -> Result<Vec<(String, TimeDelta)>, DbErr> {
    let close: Vec<(String, NaiveDateTime)> = others(newcomer)
        .filter(column.between(date - margin, date + margin))
        .limit(most)
        .select_only()
        .columns([Column::UserId, column])
        .into_tuple()
        .all(newcomer.db)
        .await?;
    let apart = |(id, other): (String, NaiveDateTime)| (id, (other - date).abs());
    Ok(close.into_iter().map(apart).collect())
}

async fn created_close(newcomer: &Newcomer<'_>, raised: &mut Raised) -> Result<(), DbErr> {
    const MOST: u64 = 10;

    let around = (newcomer.created_at, CREATED_CLOSE);
    let close = close_to(newcomer, Column::AccountCreatedAt, around, MOST).await?;
    for (other, apart) in close {
        let is_at_once = apart < TimeDelta::minutes(1);
        let score = if is_at_once { 50 } else { 35 };
        let apart = said_age(apart);
        let label = format!("Compte créé à {apart} d'intervalle de <@{other}>");
        raised.add(about("creation_proximity", score, &other, label));
    }
    Ok(())
}

async fn named_alike(newcomer: &Newcomer<'_>, raised: &mut Raised) -> Result<(), DbErr> {
    let recent: Vec<(String, Option<String>)> = others(newcomer)
        .filter(Column::GuildJoinedAt.gte(now() - JOINED_SINCE))
        .order_by_desc(Column::GuildJoinedAt)
        .limit(MOST_NAMES)
        .select_only()
        .columns([Column::UserId, Column::Username])
        .into_tuple()
        .all(newcomer.db)
        .await?;
    let username = newcomer.user.username.as_str();
    let base = base_of(username);
    for (other, name) in recent {
        let Some(name) = name.filter(|name| !name.is_empty()) else {
            continue;
        };
        let alike = likeness(username, &name);
        if alike >= ALIKE {
            let percent = (alike * 100.0).round();
            let label = format!("Pseudo similaire à <@{other}> ({name}) - {percent}%");
            let score = (alike * 40.0).round() as i64;
            raised.add(about("username_similarity", score, &other, label));
        } else if base.chars().count() >= SHORTEST_BASE && base_of(&name) == base {
            let label = format!("Base de pseudo identique à <@{other}> (\"{base}\")");
            raised.add(about("username_similarity", 30, &other, label));
            let numbers = (last_number(username), last_number(&name));
            if let (Some(own), Some(theirs)) = numbers
                && own != theirs
                && let Some(signal) = first_about(raised, &other)
            {
                signal.score += 20;
                signal.label.push_str(" + suffixe numérique différent");
            }
        }
    }
    Ok(())
}

/// The digits a name ends with, the last four at the most.
fn last_number(name: &str) -> Option<&str> {
    let kept = name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let start = Ord::max(kept, name.len().saturating_sub(LONGEST_NUMBER));
    name.get(start..).filter(|number| !number.is_empty())
}

async fn joined_close(newcomer: &Newcomer<'_>, raised: &mut Raised) -> Result<(), DbErr> {
    const MOST: u64 = 5;

    let Some(joined_at) = newcomer.joined_at else {
        return Ok(());
    };
    let around = (joined_at, JOINED_CLOSE);
    let close = close_to(newcomer, Column::GuildJoinedAt, around, MOST).await?;
    for (other, apart) in close {
        if raised.names(&other) {
            strengthen(raised, &other, 15);
        } else {
            let apart = said_age(apart);
            let label = format!("Arrivée à {apart} d'intervalle de <@{other}>");
            raised.add(about("join_proximity", 15, &other, label));
        }
    }
    Ok(())
}

async fn pictured_alike(newcomer: &Newcomer<'_>, raised: &mut Raised) -> Result<(), DbErr> {
    const MOST: u64 = 5;

    let Some(picture) = newcomer.user.avatar.as_deref() else {
        return Ok(());
    };
    let alike: Vec<String> = others(newcomer)
        .filter(Column::AvatarUrl.contains(picture))
        .limit(MOST)
        .select_only()
        .column(Column::UserId)
        .into_tuple()
        .all(newcomer.db)
        .await?;
    for other in alike {
        let label = format!("Même avatar que <@{other}>");
        raised.add(about("shared_avatar", 25, &other, label));
    }
    Ok(())
}
