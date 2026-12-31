//! `GET /ranked`: the page of the ranking as a whole. Its settings, its ladder and its
//! roles, how far these are given, some figures, the first members and the events.
use runique::{prelude::*, sea_orm::Condition};
use sea_query::{Asterisk, Func};

use super::{
    Doing,
    change_settings::{ListedRole, ShownSettings, listed_roles, settings_as_json},
    enter,
    events::{self, ShownEvent},
    ladder::{self, Tier, USUAL_LADDER},
    leaderboard::{Named, PICTURE, RankedLine, best, flames, named},
    tier_roles::catch_up::{self, CatchUpStatus},
};
use base_database::{db::now, ranked_settings};
use base_discord_people::identities;
use base_web::response::Failure;
use entities_progression::{
    ranked_config,
    ranked_member::{Column, Entity},
};
use guild_core::{access::Own, network::data_server_of};

const MEMBERS_SHOWN: u64 = 25;
const STREAKS_SHOWN: u64 = 10;
const EVENTS_SHOWN: u64 = 15;
/// One day of activity isn't a streak yet.
const SHORTEST_STREAK: i32 = 2;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewAnswer<'a> {
    pub config: ShownSettings,
    pub ladder: &'a [Tier],
    pub default_ladder: &'a [Tier],
    pub default_ladder_curve: UsualCurve,
    pub tier_roles: Vec<ListedRole>,
    pub tier_role_sync: CatchUpStatus,
    pub stats: Stats<'a>,
    pub leaderboard: Vec<Named<'a, RankedLine<'a>>>,
    pub streaks: Vec<Named<'a, StreakLine<'a>>>,
    pub events: Vec<ShownEvent<'a>>,
}

/// What draws the ladder of a server that never changed it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsualCurve {
    pub tier_count: i32,
    pub base_rp: i32,
    pub exponent: f64,
    pub divisions: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats<'a> {
    pub ranked_members: i64,
    pub active_streaks: i64,
    pub total_rp: i64,
    pub average_rp: i64,
    pub best_streak: i32,
    pub top: Option<TopMember<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopMember<'a> {
    pub user_id: &'a str,
    pub rp: i32,
    pub tier: &'a Tier,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreakLine<'a> {
    pub rank: i64,
    pub user_id: &'a str,
    pub streak_days: i32,
    pub best_streak: i32,
    pub flames: u8,
    pub last_active_date: Option<&'a str>,
}

/// The settings of a server that never opened the ranking: what its line would hold.
pub fn usual_settings(data_id: &str) -> ranked_config::Model {
    ranked_config::Model {
        guild_id: data_id.to_string(),
        enabled: false,
        rp_per_xp: 0.35,
        reaction_rp: 2,
        reaction_daily_cap: 15,
        daily_rp_cap: 0,
        streak_enabled: true,
        streak_bonus_per_day: 0.05,
        streak_max_bonus: 0.5,
        streak_grace_days: 1,
        streak_weekly_freezes: 1,
        streak_max_freezes: 2,
        decay_enabled: false,
        decay_grace_days: 3,
        decay_rp_per_day: 25,
        decay_percent_per_day: 0.0,
        decay_floor_tier_key: None,
        ladder: None,
        ladder_tier_count: 19,
        ladder_base_rp: 250,
        ladder_exponent: 1.35,
        ladder_divisions: 3,
        tier_roles_enabled: false,
        tier_roles_exclusive: true,
        announce_channel_id: None,
        announce_promotions: true,
        announce_demotions: false,
        announce_promotion_message: None,
        announce_demotion_message: None,
        global_leaderboard: true,
        created_at: now(),
        updated_at: now(),
    }
}

/// The figures as the database counts them, in the order of the fields of `Figures`:
/// without any member, there is no sum and no longest streak.
type Counted = (i64, i64, i64, Option<i64>, Option<i32>);

/// The figures of all the members of the server.
#[derive(Default)]
pub struct Figures {
    members: i64,
    pub ranked: i64,
    pub in_streak: i64,
    points: i64,
    best_streak: i32,
}

impl Figures {
    pub async fn read(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let counted = |which: Condition| Func::count(Expr::col(Asterisk)).filter(which);
        let counts: Option<Counted> = Entity::find()
            .select_only()
            .expr_as(Func::count(Expr::col(Asterisk)), "members")
            .expr_as(counted(Condition::all().add(Column::Rp.gt(0))), "ranked")
            .expr_as(
                counted(Condition::all().add(Column::StreakDays.gte(SHORTEST_STREAK))),
                "in_streak",
            )
            .column_as(Column::Rp.sum(), "points")
            .column_as(Column::BestStreak.max(), "best_streak")
            .filter(Column::GuildId.eq(data_id))
            .into_tuple()
            .one(db)
            .await?;
        let Some((members, ranked, in_streak, points, best_streak)) = counts else {
            return Ok(Self::default());
        };
        Ok(Self {
            members,
            ranked,
            in_streak,
            points: points.unwrap_or(0),
            best_streak: best_streak.unwrap_or(0),
        })
    }

    fn average(&self) -> i64 {
        if self.members == 0 {
            return 0;
        }
        (self.points as f64 / self.members as f64 + 0.5).floor() as i64
    }
}

/// Who, the days of their streak, their longest one and the day they were last active.
pub type Streak = (String, i32, i32, Option<String>);

/// The ten members with the longest streaks.
pub async fn longest_streaks(db: &ADb, data_id: &str) -> Result<Vec<Streak>, DbErr> {
    search!(Entity => GuildId eq data_id, StreakDays gt 0, desc StreakDays, desc BestStreak)
        .into_select()
        .select_only()
        .columns([
            Column::UserId,
            Column::StreakDays,
            Column::BestStreak,
            Column::LastActiveDate,
        ])
        .limit(STREAKS_SHOWN)
        .into_tuple()
        .all(db)
        .await
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server_of(db, guild_id, Entity).await;
    let data_id = data_id.as_str();

    let (settings, tier_roles, figures, best, streaks, events) = tokio::try_join!(
        ranked_settings::settings(db, data_id),
        listed_roles(db, guild_id),
        Figures::read(db, data_id),
        best(db, data_id, 0, MEMBERS_SHOWN),
        longest_streaks(db, data_id),
        events::latest(db, data_id, EVENTS_SHOWN),
    )?;
    let user_ids: Vec<&str> = best
        .user_ids()
        .chain(streaks.iter().map(|(user_id, ..)| user_id.as_str()))
        .collect();
    // Without the names when they can't be read.
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await;
    let known = known.unwrap_or_default();

    let leaderboard = best.lines(&known);
    let top = leaderboard.first().map(|first| TopMember {
        user_id: first.line.user_id,
        rp: first.line.rp,
        tier: first.line.tier,
    });
    let streaks = streaks
        .iter()
        .zip(1..)
        .map(|((user_id, days, longest, last_active), rank)| {
            let line = StreakLine {
                rank,
                user_id,
                streak_days: *days,
                best_streak: *longest,
                flames: flames(*days),
                last_active_date: last_active.as_deref(),
            };
            named(line, user_id, &known)
        })
        .collect();
    let tiers = ladder::in_force(settings.as_ref());
    let settings = settings.unwrap_or_else(|| usual_settings(data_id));
    Ok(Json(OverviewAnswer {
        config: settings_as_json(settings),
        ladder: &tiers,
        default_ladder: &USUAL_LADDER,
        default_ladder_curve: UsualCurve {
            tier_count: 19,
            base_rp: 250,
            exponent: 1.35,
            divisions: 3,
        },
        tier_roles,
        tier_role_sync: catch_up::status(guild_id),
        stats: Stats {
            ranked_members: figures.ranked,
            active_streaks: figures.in_streak,
            total_rp: figures.points,
            average_rp: figures.average(),
            best_streak: figures.best_streak,
            top,
        },
        leaderboard,
        streaks,
        events: events.iter().map(events::event_as_json).collect(),
    })
    .into_response())
}
