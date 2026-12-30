//! `GET /analytics/servers/{server_id}/insights`: what those who wear the tag
//! of a server do here, against everyone else, and what the moderation knows
//! of them.
mod groups;
mod moderation;

use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::ExprTrait;
use sea_query::{Alias, Asterisk, Func, JoinType, Query as Statement};

use super::{check_is_worn, described::is_of_bot};
use crate::{Asked, activity::counters::rows, enter_to_read, kept_or_read, to_keep};
use base_database::db::now;
use base_web::response::Failure;
use entities_sanctions::sanction;
use entities_servers::member_profile as profile;
use groups::{ActiveDay, Group, Groups, TopHolder};
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};
use moderation::ShownModeration;

const KEPT_SECONDS: u64 = 120;
const MOST_HOLDERS: u64 = 5000;
const DAYS: i64 = 30;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownInsights {
    pub holders: Group,
    pub others: Group,
    pub activity_by_day: Vec<ActiveDay>,
    pub top_holders: Vec<TopHolder>,
    pub movement: Movement,
    pub overlap: Overlap,
    pub moderation: ShownModeration,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Movement {
    pub joined30d: usize,
    pub left30d: usize,
    pub left_total: usize,
}

/// The members of both servers, only counted, and only where the bot is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    pub bot_present: bool,
    pub shared: Option<i64>,
    pub share: Option<f64>,
}

/// `GET /analytics/servers/{server_id}/insights`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, server_id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut Asked::new()).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    check_is_worn(db, &data_id, &server_id).await?;
    let cache_key = format!("guild:{guild_id}:analytics:server-insights:{server_id}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let wearers = |there: bool| {
            let date = if there {
                profile::Column::GuildJoinedAt
            } else {
                profile::Column::GuildLeftAt
            };
            let left = profile::Column::GuildLeftAt;
            search!(profile::Entity =>
                GuildId eq data_id.as_str(), PrimaryGuildId eq server_id.as_str(), IsBot eq false)
            .into_select()
            .filter(if there {
                left.is_null()
            } else {
                left.is_not_null()
            })
            .select_only()
            .columns([profile::Column::UserId, date])
            .limit(MOST_HOLDERS)
            .into_tuple::<(String, Option<NaiveDateTime>)>()
            .all(db)
        };
        let total = search!(profile::Entity =>
            GuildId eq data_id.as_str(), GuildLeftAt isnull, IsBot eq false)
        .count(db);
        let (present, left, total) = tokio::try_join!(wearers(true), wearers(false), total)?;
        let total = i64::try_from(total).unwrap_or(i64::MAX);

        let a_month_ago = now() - TimeDelta::days(DAYS);
        let lately = |of: &[(String, Option<NaiveDateTime>)]| {
            of.iter()
                .filter(|(_, date)| date.is_some_and(|date| date >= a_month_ago))
                .count()
        };
        let movement = Movement {
            joined30d: lately(&present),
            left30d: lately(&left),
            left_total: left.len(),
        };
        let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
        let holders: Vec<String> = present.into_iter().map(|(id, _)| id).collect();
        let mut ever = holders.clone();
        ever.extend(left.into_iter().map(|(id, _)| id));

        let overlap = async {
            let bot_present = is_of_bot(&server_id).await;
            let shared = if bot_present {
                Some(members_of_both(db, &data_id, &server_id).await?)
            } else {
                None
            };
            Ok::<_, DbErr>(Overlap {
                bot_present,
                shared,
                share: shared
                    .filter(|_| total > 0)
                    .map(|shared| shared as f64 / total as f64),
            })
        };
        let (groups, overlap, moderation) = tokio::try_join!(
            Groups::of(db, guild_id, &sanction_data_id, &holders, total),
            overlap,
            moderation::known_of(db, (&data_id, &sanction_data_id), &server_id, &ever),
        )?;
        to_keep(&ShownInsights {
            holders: groups.holders,
            others: groups.others,
            activity_by_day: groups.by_day,
            top_holders: groups.top,
            movement,
            overlap,
            moderation,
        })
    })
    .await
}

async fn members_of_both(db: &ADb, data_id: &str, other_id: &str) -> Result<i64, DbErr> {
    let other_id = data_server(db, other_id).await;
    let (here, there) = (Alias::new("here"), Alias::new("there"));
    let of = |table: &Alias, column: profile::Column| Expr::col((table.clone(), column));
    let both = Statement::select()
        .expr(Func::count(Expr::col(Asterisk)))
        .from_as(profile::Entity, here.clone())
        .join_as(
            JoinType::InnerJoin,
            profile::Entity,
            there.clone(),
            of(&there, profile::Column::UserId).eq(of(&here, profile::Column::UserId)),
        )
        .and_where(of(&here, profile::Column::GuildId).eq(data_id))
        .and_where(of(&here, profile::Column::GuildLeftAt).is_null())
        .and_where(of(&here, profile::Column::IsBot).eq(false))
        .and_where(of(&there, profile::Column::GuildId).eq(other_id))
        .and_where(of(&there, profile::Column::GuildLeftAt).is_null())
        .to_owned();
    let counted: Vec<i64> = rows(db, &both).await?;
    Ok(counted.first().copied().unwrap_or(0))
}
