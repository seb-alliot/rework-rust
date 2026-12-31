//! The busiest channels and members of the period, the members of each role,
//! and the commands used.
use runique::{
    prelude::*,
    sea_orm::{DerivePartialModel, QueryTrait},
};
use sea_query::{Asterisk, Func, Order};

use super::{super::name_or_unknown, Reading};
use crate::reading::periods::key;
use base_discord::server_content::server::Server;
use base_writing::format::IsoDate;
use entities_measures::{
    channel_daily_stat as channel, dashboard_command_usage as command, member_daily_stat as stat,
};
use entities_servers::member_profile as profile;

const CHANNELS_SHOWN: u64 = 15;
const MEMBERS_SHOWN: u64 = 100;
const ROLES_READ: u64 = 100;
const ROLES_SHOWN: usize = 20;
/// A role Discord no longer names.
const GREY: u32 = 0x99_AA_B5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rankings {
    pub top_channels: Vec<TalkedIn>,
    pub top_voice_channels: Vec<SpokenIn>,
    pub top_message_members: Vec<Writer>,
    pub top_voice_members: Vec<Speaker>,
    pub role_distribution: Vec<RoleShare>,
    pub command_usage: Vec<CommandUse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TalkedIn {
    pub channel_id: String,
    pub channel_name: String,
    pub messages_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpokenIn {
    pub channel_id: String,
    pub channel_name: String,
    pub voice_minutes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Writer {
    pub user_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub message_count: i64,
    pub last_message_at: Option<IsoDate>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Speaker {
    pub user_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub voice_time_seconds: i64,
    pub voice_session_count: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleShare {
    pub role_id: String,
    pub role_name: String,
    pub color: String,
    pub count: i64,
}

#[derive(Serialize)]
pub struct CommandUse {
    pub name: String,
    pub count: i64,
}

pub(super) async fn read(of: Reading<'_>, server: Option<&Server>) -> Result<Rankings, DbErr> {
    let (talked, spoken, writers, speakers, roles, commands) = tokio::try_join!(
        channels(of, channel::Column::MessagesCount),
        channels(of, channel::Column::VoiceMinutes),
        members(of, stat::Column::MessagesCount),
        members(of, stat::Column::VoiceMinutes),
        roles(of),
        commands(of),
    )?;
    let ids: HashSet<&str> = writers
        .iter()
        .chain(&speakers)
        .map(|(id, _)| id.as_str())
        .collect();
    let known = known(of, &ids).await?;
    let name_of = |id: &str, usual: &str| {
        let channel = server.and_then(|server| server.channel(id));
        channel.map_or_else(
            || format!("{usual}-{}", tail(id)),
            |channel| channel.name.clone(),
        )
    };
    // Who has no profile isn't known to be a person.
    let of_known = |ranking: Vec<(String, i64)>| {
        ranking
            .into_iter()
            .filter_map(|(id, count)| Some((known.get(&id)?, id, count)))
            .collect::<Vec<_>>()
    };
    Ok(Rankings {
        top_channels: talked
            .into_iter()
            .map(|(channel_id, messages_count)| TalkedIn {
                channel_name: name_of(&channel_id, "canal"),
                channel_id,
                messages_count,
            })
            .collect(),
        top_voice_channels: spoken
            .into_iter()
            .map(|(channel_id, voice_minutes)| SpokenIn {
                channel_name: name_of(&channel_id, "vocal"),
                channel_id,
                voice_minutes,
            })
            .collect(),
        top_message_members: of_known(writers)
            .into_iter()
            .map(|(known, user_id, message_count)| Writer {
                user_id,
                name: known.name(),
                avatar_url: known.avatar_url.clone(),
                message_count,
                last_message_at: known.last_message_at.map(IsoDate),
            })
            .collect(),
        top_voice_members: of_known(speakers)
            .into_iter()
            .map(|(known, user_id, minutes)| Speaker {
                user_id,
                name: known.name(),
                avatar_url: known.avatar_url.clone(),
                voice_time_seconds: minutes * 60,
                voice_session_count: known.voice_session_count,
            })
            .collect(),
        role_distribution: roles
            .into_iter()
            // Everybody's role has the identifier of the server.
            .filter(|(id, _)| id != of.guild_id)
            .take(ROLES_SHOWN)
            .map(|(role_id, count)| {
                let role =
                    server.and_then(|server| server.roles.iter().find(|role| role.id == role_id));
                RoleShare {
                    role_name: role.map_or_else(
                        || format!("Rôle {}", tail(&role_id)),
                        |role| role.name.clone(),
                    ),
                    color: format!("#{:06x}", role.map_or(GREY, |role| role.color)),
                    role_id,
                    count,
                }
            })
            .collect(),
        command_usage: commands
            .into_iter()
            .map(|(name, count)| CommandUse { name, count })
            .collect(),
    })
}

/// The last digits of an identifier, to tell apart what has no name left.
fn tail(id: &str) -> &str {
    id.len()
        .checked_sub(4)
        .and_then(|start| id.get(start..))
        .unwrap_or(id)
}

async fn channels(of: Reading<'_>, measure: channel::Column) -> Result<Vec<(String, i64)>, DbErr> {
    search!(channel::Entity => GuildId eq of.guild_id,
        DateKey gte key(of.period.start.date()), DateKey lte key(of.period.end.date()))
    .filter(measure.gt(0))
    .into_select()
    .select_only()
    .column(channel::Column::ChannelId)
    .expr_as(measure.sum(), "measured")
    .group_by(channel::Column::ChannelId)
    .order_by_desc(Expr::col("measured"))
    .limit(CHANNELS_SHOWN)
    .into_tuple()
    .all(of.db)
    .await
}

/// Without the bots.
async fn members(of: Reading<'_>, measure: stat::Column) -> Result<Vec<(String, i64)>, DbErr> {
    let bots = profile::Entity::find()
        .select_only()
        .column(profile::Column::UserId)
        .filter(profile::Column::GuildId.eq(of.data_id))
        .filter(profile::Column::IsBot.eq(true))
        .into_query();
    search!(stat::Entity => GuildId eq of.guild_id,
        DateKey gte key(of.period.start.date()), DateKey lte key(of.period.end.date()))
    .filter(measure.gt(0))
    .filter(stat::Column::UserId.not_in_subquery(bots))
    .into_select()
    .select_only()
    .column(stat::Column::UserId)
    .expr_as(measure.sum(), "measured")
    .group_by(stat::Column::UserId)
    .order_by_desc(Expr::col("measured"))
    .limit(MEMBERS_SHOWN)
    .into_tuple()
    .all(of.db)
    .await
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "profile::Entity")]
struct Known {
    user_id: String,
    display_name: Option<String>,
    global_name: Option<String>,
    username: Option<String>,
    avatar_url: Option<String>,
    last_message_at: Option<NaiveDateTime>,
    voice_session_count: i32,
}

impl Known {
    fn name(&self) -> String {
        let names = [&self.display_name, &self.global_name, &self.username];
        let name = names.into_iter().flatten().next();
        name_or_unknown(name.map(String::as_str)).into_owned()
    }
}

async fn known(of: Reading<'_>, ids: &HashSet<&str>) -> Result<HashMap<String, Known>, DbErr> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let profiles: Vec<Known> = search!(profile::Entity =>
        GuildId eq of.data_id, UserId in (ids))
    .into_select()
    .into_partial_model()
    .all(of.db)
    .await?;
    Ok(profiles
        .into_iter()
        .map(|known| (known.user_id.clone(), known))
        .collect())
}

/// How many members there hold each role, the most held first.
async fn roles(of: Reading<'_>) -> Result<Vec<(String, i64)>, DbErr> {
    let held = Func::cust("unnest").arg(Expr::col(profile::Column::RolesSnapshot));
    search!(profile::Entity => GuildId eq of.data_id, IsBot eq false, GuildLeftAt isnull)
        .into_select()
        .select_only()
        .expr_as(held, "role")
        .expr_as(Func::count(Expr::col(Asterisk)), "holders")
        .group_by(Expr::col("role"))
        .order_by(Expr::col("holders"), Order::Desc)
        .limit(ROLES_READ)
        .into_tuple()
        .all(of.db)
        .await
}

async fn commands(of: Reading<'_>) -> Result<Vec<(String, i64)>, DbErr> {
    search!(command::Entity => GuildId eq of.guild_id,
        LastUsedAt gte of.period.start, LastUsedAt lte of.period.end)
    .into_select()
    .select_only()
    .column(command::Column::CommandName)
    .expr_as(command::Column::Count.sum(), "uses")
    .group_by(command::Column::CommandName)
    .order_by_desc(Expr::col("uses"))
    .into_tuple()
    .all(of.db)
    .await
}
