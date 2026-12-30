//! `POST /campaigns/audience-preview`: how many members a campaign reaches, before it is
//! saved. An aim that keeps nobody, or the whole server, is seen before it is sent.
use std::collections::HashSet;

use runique::chrono::TimeDelta;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    enter,
    sent_fields::{ids, limit},
};
use base_database::db::now;
use base_discord::server_content::server::{self, Member};
use base_web::{request::JsonBody, response::Failure};
use entities_progression::member_level;
use entities_servers::member_profile;
use guild_core::{access::InGuild, network::data_server_of};

/// The members named in the answer.
const SHOWN: usize = 8;
/// Nobody was on Discord before that: counting further would leave the calendar.
const MOST_DAYS: i32 = 36_500;

/// What a member must fulfil, all of it.
struct Aim {
    roles: Vec<String>,
    excluded_roles: Vec<String>,
    least_level: Option<i32>,
    least_days_here: Option<i32>,
    days_silent: Option<i32>,
}

impl Aim {
    fn sent(body: &Value) -> Self {
        let days = |name: &str| limit(&body[name]).map(|days| days.min(MOST_DAYS));
        Self {
            roles: ids(&body["audienceRoleIds"]),
            excluded_roles: ids(&body["audienceExcludeRoleIds"]),
            least_level: limit(&body["audienceMinLevel"]),
            least_days_here: days("audienceMinTenureDays"),
            days_silent: days("audienceInactiveDays"),
        }
    }

    /// What Discord says of `member` is enough for this part. A campaign is for people:
    /// never a bot.
    fn keeps(&self, member: &Member) -> bool {
        let has_one = |roles: &[String]| roles.iter().any(|role| member.has_role(role));
        !member.user.bot
            && (self.roles.is_empty() || has_one(&self.roles))
            && !has_one(&self.excluded_roles)
            && self
                .least_days_here
                .is_none_or(|days| is_here_since(member, days))
    }
}

/// Unknown, the day a member joined proves nothing.
fn is_here_since(member: &Member, days: i32) -> bool {
    let joined = member.joined_at.as_deref();
    joined
        .and_then(|date| DateTime::parse_from_rfc3339(date).ok())
        .is_some_and(|joined| {
            joined.with_timezone(&Utc) <= Utc::now() - TimeDelta::days(days.into())
        })
}

/// The members of `data_id` at `level` or above.
async fn at_level(db: &ADb, data_id: &str, level: i32) -> Result<HashSet<String>, DbErr> {
    search!(member_level::Entity => GuildId eq data_id, Level gte level)
        .into_select()
        .select_only()
        .column(member_level::Column::UserId)
        .into_tuple::<String>()
        .all(db)
        .await
        .map(HashSet::from_iter)
}

/// The members of `data_id` who wrote in the last `days`. Never seen writing, a member is
/// silent: they are the ones to bring back.
async fn heard_lately(db: &ADb, data_id: &str, days: i32) -> Result<HashSet<String>, DbErr> {
    let since = now() - TimeDelta::days(days.into());
    search!(member_profile::Entity => GuildId eq data_id, LastMessageAt gt since)
        .into_select()
        .select_only()
        .column(member_profile::Column::UserId)
        .into_tuple::<String>()
        .all(db)
        .await
        .map(HashSet::from_iter)
}

pub async fn preview(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    if server::server(guild_id).await?.is_none() {
        let why = t("api.discord_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }

    let aim = Aim::sent(&sent);
    let members = server::all_members(guild_id).await?;
    let mut reached: Vec<&Member> = members.iter().filter(|member| aim.keeps(member)).collect();
    if let Some(level) = aim.least_level {
        let level_data_id = data_server_of(db, guild_id, member_level::Entity).await;
        let at_level = at_level(db, &level_data_id, level).await?;
        reached.retain(|member| at_level.contains(member.id()));
    }
    if let Some(days) = aim.days_silent {
        let heard = heard_lately(db, &data_id, days).await?;
        reached.retain(|member| !heard.contains(member.id()));
    }

    let sample: Vec<Value> = reached
        .iter()
        .take(SHOWN)
        .map(|member| json!({ "id": member.id(), "name": member.user.username }))
        .collect();
    Ok(Json(json!({ "count": reached.len(), "sample": sample })).into_response())
}
