//! `GET /reputation`: the settings, the figures and the leaderboard.
use chrono::{NaiveDateTime, TimeDelta};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Asterisk, Func};

use super::{PICTURE, REPUTATION, start_of};
use crate::{
    cache::server_language,
    common::{db::now, format::iso_date, request::non_empty, response::Failure},
    discord::{bot_rights, identities, server},
    entities::{
        reputation_config as config, reputation_tier as tier,
        reputation_vote::{self as vote, ReputationVoteKind},
    },
    guild::{access::InGuild, features::sections::Sections, language, network::data_server},
};

const LEADERS: u64 = 20;
const RECENT_DAYS: i64 = 7;

#[derive(Deserialize)]
pub struct Asked {
    /// `week`, `month`, or anything else since ever.
    #[serde(default, deserialize_with = "non_empty")]
    period: Option<String>,
}

pub(super) fn settings(saved: Option<&config::Model>, tiers: &[(i32, String)]) -> Value {
    // The tiers belong to the settings: without them there is none.
    let Some(saved) = saved else {
        return json!({
            "dailyLimit": 3,
            "reactionEnabled": false,
            "reactionEmojis": [],
            "xpPerRep": 0,
            "coinsPerRep": 0,
            "announceChannelId": null,
            "minAccountAgeDays": 0,
            "minMemberDays": 0,
            "sameMemberCooldownDays": 1,
            "excludedRoleIds": [],
            "excludedChannelIds": [],
            "tiers": [],
        });
    };
    let tiers: Vec<Value> = tiers
        .iter()
        .map(|(threshold, role_id)| json!({ "threshold": threshold, "roleId": role_id }))
        .collect();
    json!({
        "dailyLimit": saved.daily_limit,
        "reactionEnabled": saved.reaction_enabled,
        "reactionEmojis": saved.reaction_emojis.as_deref().unwrap_or_default(),
        "xpPerRep": saved.xp_per_rep,
        "coinsPerRep": saved.coins_per_rep,
        "announceChannelId": saved.announce_channel_id,
        "minAccountAgeDays": saved.min_account_age_days,
        "minMemberDays": saved.min_member_days,
        "sameMemberCooldownDays": saved.same_member_cooldown_days,
        "excludedRoleIds": saved.excluded_role_ids.as_deref().unwrap_or_default(),
        "excludedChannelIds": saved.excluded_channel_ids.as_deref().unwrap_or_default(),
        "tiers": tiers,
    })
}

/// The figures of the thanks: all of them, those of the week, who gave them,
/// the last one, and who gave some over the period.
type Figures = (i64, i64, i64, Option<NaiveDateTime>, i64);

/// The bot asks for each figure in its own reading, here one gives them all.
/// The points the staff gives or takes don't count.
async fn figures(db: &ADb, data_id: &str, since: Option<NaiveDateTime>) -> Result<Figures, DbErr> {
    let after = |date: NaiveDateTime| Condition::all().add(vote::Column::CreatedAt.gte(date));
    let week = now() - TimeDelta::days(RECENT_DAYS);
    let givers = || Func::count_distinct(Expr::col(vote::Column::GiverId));
    let givers_of_period = match since {
        Some(since) => givers().filter(after(since)),
        None => givers(),
    };
    let counted: Option<Figures> = vote::Entity::find()
        .select_only()
        .expr_as(Func::count(Expr::col(Asterisk)), "total")
        .expr_as(
            Func::count(Expr::col(Asterisk)).filter(after(week)),
            "this_week",
        )
        .expr_as(givers().filter(after(week)), "givers_this_week")
        .column_as(vote::Column::CreatedAt.max(), "last")
        .expr_as(givers_of_period, "givers")
        .filter(vote::Column::GuildId.eq(data_id))
        .filter(vote::Column::Kind.eq(ReputationVoteKind::Vote))
        .into_tuple()
        .one(db)
        .await?;
    Ok(counted.unwrap_or_default())
}

/// The members with the most points over the period.
async fn leaders(
    db: &ADb,
    data_id: &str,
    since: Option<NaiveDateTime>,
) -> Result<Vec<(String, Option<i64>)>, DbErr> {
    let mut received = vote::Entity::find()
        .select_only()
        .column(vote::Column::ReceiverId)
        .column_as(vote::Column::Value.sum(), "received")
        .filter(vote::Column::GuildId.eq(data_id));
    if let Some(since) = since {
        received = received.filter(vote::Column::CreatedAt.gte(since));
    }
    received
        .group_by(vote::Column::ReceiverId)
        .order_by_desc(vote::Column::Value.sum())
        .limit(LEADERS)
        .into_tuple()
        .all(db)
        .await
}

/// The words of the announcement of a tier, `{user}`, `{role}` and
/// `{threshold}` left to fill.
fn announcement(lang: Lang) -> Value {
    json!({
        "locale": lang.code(),
        "title": lang.get("bot.b2_rep_tier_title"),
        "body": lang.get("bot.b2_rep_tier_body"),
    })
}

/// `GET /reputation?period=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, REPUTATION).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let since = start_of(asked.period.as_deref());

    let tiers = tier::Entity::find()
        .select_only()
        .columns([tier::Column::Threshold, tier::Column::RoleId])
        .filter(tier::Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(tier::Column::Threshold)
        .into_tuple::<(i32, String)>()
        .all(db);
    let (saved, tiers, figures, leaders) = tokio::try_join!(
        config::Entity::find_by_id(data_id.clone()).one(db),
        tiers,
        figures(db, &data_id, since),
        leaders(db, &data_id, since),
    )?;
    let user_ids: Vec<&str> = leaders.iter().map(|(id, _)| id.as_str()).collect();
    let chosen = server_language::chosen(&engine, guild_id).await;
    let (known, asked, bot, lang) = tokio::join!(
        identities::of_members(db, guild_id, &user_ids, PICTURE),
        server::server(guild_id),
        bot_rights::on_server(guild_id),
        language::spoken(guild_id, chosen.as_deref()),
    );
    let known = known?;
    let asked = asked.ok();
    let server = asked.as_deref().and_then(Option::as_ref);

    let out_of_reach: Vec<&str> = match (server, &bot) {
        (Some(server), Some(bot)) => tiers
            .iter()
            .map(|(_, role_id)| role_id.as_str())
            .filter(|role_id| !bot.can_give(server, role_id))
            .collect(),
        _ => Vec::new(),
    };
    let entries: Vec<Value> = leaders
        .iter()
        .enumerate()
        .map(|(at, (user_id, received))| {
            let (name, picture) = identities::shown_of(&known, user_id);
            json!({
                "userId": user_id,
                "totalRep": received.unwrap_or(0),
                "rank": at + 1,
                "displayName": name,
                "avatarUrl": picture,
            })
        })
        .collect();
    let (total, this_week, givers_this_week, last, givers) = figures;
    Ok(Json(json!({
        "config": settings(saved.as_ref(), &tiers),
        "leaderboard": { "entries": entries, "totalVoters": givers },
        "stats": {
            "totalVotes": total,
            "votesLast7Days": this_week,
            "activeGivers7Days": givers_this_week,
            "lastVoteAt": last.as_ref().map(iso_date),
        },
        "announcement": announcement(lang),
        "unmanageableTierRoleIds": out_of_reach,
    }))
    .into_response())
}
