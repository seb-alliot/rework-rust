//! `GET /suggestions`: the settings, the figures and what waits for the staff.
mod answers;

pub use answers::{
    ListedCategory, OverviewAnswer, OverviewStats, ShownMessageLabelStatus, ShownMessageLabels,
};
use chrono::{NaiveDateTime, TimeDelta};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};
use sea_orm::{Condition, ExprTrait};
use sea_query::{Asterisk, Func};

use super::{ACCEPTED, DECIDED, PENDING, SUGGESTIONS, suggestions_as_json};
use base_cache::server_language;
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_community_life::{
    suggestion::{Column, Entity, Model},
    suggestion_config as config,
};
use entities_settings::dashboard_feature_config as feature;
use guild_core::{access::InGuild, features::sections::Sections, language, network::data_server};

const LONGEST_QUEUE: u64 = 200;
const STATS_DAYS: i64 = 30;
/// A suggestion waiting for longer is late.
const STALE_DAYS: i64 = 7;
const SECONDS_IN_HOUR: f64 = 3600.0;

fn settings(saved: Option<&config::Model>, channel_id: Option<String>) -> Value {
    let Some(saved) = saved else {
        return json!({
            "channelId": channel_id,
            "requireComment": true,
            "voteWhileApproved": false,
            "allowedRoleIds": [],
            "cooldownMinutes": 0,
            "minAccountAgeDays": 0,
            "minMemberDays": 0,
            "notifyAuthor": true,
            "createThread": false,
            "voteThreshold": null,
            "pinAtThreshold": false,
            "rewardXp": 0,
            "rewardCoins": 0,
            "categories": [],
            "showVoters": false,
        });
    };
    json!({
        "channelId": channel_id,
        "requireComment": saved.require_comment,
        "voteWhileApproved": saved.vote_while_approved,
        "allowedRoleIds": saved.allowed_role_ids.as_deref().unwrap_or_default(),
        "cooldownMinutes": saved.cooldown_minutes,
        "minAccountAgeDays": saved.min_account_age_days,
        "minMemberDays": saved.min_member_days,
        "notifyAuthor": saved.notify_author,
        "createThread": saved.create_thread,
        "voteThreshold": saved.vote_threshold,
        "pinAtThreshold": saved.pin_at_threshold,
        "rewardXp": saved.reward_xp,
        "rewardCoins": saved.reward_coins,
        "categories": saved.categories.as_deref().unwrap_or_default(),
        "showVoters": saved.show_voters,
    })
}

/// The channel of the suggestions, which `/suggestion-config` writes too.
async fn channel(db: &ADb, guild_id: &str) -> Result<Option<String>, DbErr> {
    let saved: Option<Option<String>> = feature::Entity::find()
        .select_only()
        .column(feature::Column::ChannelId)
        .filter(feature::Column::GuildId.eq(guild_id))
        .filter(feature::Column::FeatureKey.eq(SUGGESTIONS))
        .into_tuple()
        .one(db)
        .await?;
    Ok(saved.flatten())
}

/// Those waiting, the oldest first: it waits the most.
async fn queue(db: &ADb, data_id: &str) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(PENDING))
        .order_by_asc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .limit(LONGEST_QUEUE)
        .all(db)
        .await
}

/// How many are late, how many came lately, and when the last one did. The
/// bot asks for each in its own reading.
async fn arrivals(db: &ADb, data_id: &str) -> Result<(i64, i64, Option<NaiveDateTime>), DbErr> {
    let count = |which: Condition| Func::count(Expr::col(Asterisk)).filter(which);
    let late = Condition::all()
        .add(Column::Status.eq(PENDING))
        .add(Column::CreatedAt.lt(now() - TimeDelta::days(STALE_DAYS)));
    let recent = Condition::all().add(Column::CreatedAt.gte(now() - TimeDelta::days(STATS_DAYS)));
    let counted = Entity::find()
        .select_only()
        .expr_as(count(late), "late")
        .expr_as(count(recent), "recent")
        .expr_as(Func::max(Expr::col(Column::CreatedAt)), "last")
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    Ok(counted.unwrap_or_default())
}

/// The decisions taken lately: how many, the share in favor, and after how
/// many hours on average.
struct Decisions {
    taken: i64,
    acceptance: Option<f64>,
    hours: Option<f64>,
}

impl Decisions {
    async fn of(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let waited = Expr::col(Column::RespondedAt).sub(Expr::col(Column::CreatedAt));
        let seconds = Func::cust("date_part").args([Expr::val("epoch"), waited]);
        let decided: Vec<(String, i64, Option<f64>)> = Entity::find()
            .select_only()
            .column(Column::Status)
            .expr_as(Func::count(Expr::col(Asterisk)), "decisions")
            .expr_as(Func::avg(Expr::from(seconds)), "seconds")
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::Status.is_in(DECIDED))
            .filter(Column::RespondedAt.gte(now() - TimeDelta::days(STATS_DAYS)))
            .group_by(Column::Status)
            .into_tuple()
            .all(db)
            .await?;
        let taken: i64 = decided.iter().map(|(_, count, _)| count).sum();
        let accepted: i64 = decided
            .iter()
            .filter(|(status, ..)| ACCEPTED.contains(&status.as_str()))
            .map(|(_, count, _)| count)
            .sum();
        let seconds: f64 = decided
            .iter()
            .map(|(_, count, average)| average.unwrap_or(0.0) * *count as f64)
            .sum();
        let shared = |total: f64| (taken > 0).then(|| total / taken as f64);
        Ok(Self {
            taken,
            acceptance: shared(accepted as f64),
            hours: shared(seconds).map(|seconds| seconds / SECONDS_IN_HOUR),
        })
    }
}

/// What a category gathered.
struct Gathered {
    category: Option<String>,
    total: i64,
    pending: i64,
    accepted: i64,
}

/// The categories, the fullest first; one of them is having none.
async fn categories(db: &ADb, data_id: &str) -> Result<Vec<Gathered>, DbErr> {
    let counted: Vec<(Option<String>, String, i64)> = Entity::find()
        .select_only()
        .columns([Column::Category, Column::Status])
        .expr_as(Func::count(Expr::col(Asterisk)), "suggestions")
        .filter(Column::GuildId.eq(data_id))
        .group_by(Column::Category)
        .group_by(Column::Status)
        .into_tuple()
        .all(db)
        .await?;
    let mut categories: Vec<Gathered> = Vec::new();
    for (category, status, count) in counted {
        let known = categories.iter().position(|one| one.category == category);
        let at = known.unwrap_or_else(|| {
            categories.push(Gathered {
                category,
                total: 0,
                pending: 0,
                accepted: 0,
            });
            categories.len() - 1
        });
        let gathered = &mut categories[at];
        gathered.total += count;
        if status == PENDING {
            gathered.pending += count;
        } else if ACCEPTED.contains(&status.as_str()) {
            gathered.accepted += count;
        }
    }
    categories.sort_by_key(|one| std::cmp::Reverse(one.total));
    Ok(categories)
}

/// The words of the message on Discord, `{up}`, `{down}` and `{id}` left to
/// fill.
fn message_labels(lang: Lang) -> ShownMessageLabels<'static> {
    let word = |key: &str| lang.get(&format!("bot.b5_suggestion_{key}")).into_owned();
    ShownMessageLabels {
        locale: lang.code(),
        title: word("msg_title"),
        status_field: word("msg_status"),
        votes_field: word("msg_votes"),
        final_votes_field: word("msg_final_votes"),
        votes_value: word("msg_votes_value"),
        response_field: word("msg_response"),
        no_response: word("msg_no_response"),
        category_field: word("msg_category"),
        vote_up: word("btn_up"),
        vote_down: word("btn_down"),
        footer: word("msg_footer"),
        status: ShownMessageLabelStatus {
            pending: word("status_pending"),
            approved: word("status_approved"),
            in_progress: word("status_in_progress"),
            rejected: word("status_rejected"),
            implemented: word("status_implemented"),
        },
    }
}

/// `GET /suggestions`. The settings are the server's own, even inside a
/// network.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, SUGGESTIONS).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let (saved, channel_id, queue, arrivals, decisions, categories) = tokio::try_join!(
        config::Entity::find_by_id(guild_id.to_string()).one(db),
        channel(db, guild_id),
        queue(db, &data_id),
        arrivals(db, &data_id),
        Decisions::of(db, &data_id),
        categories(db, &data_id),
    )?;
    let chosen = server_language::chosen(&engine, guild_id).await;
    let (waiting, lang) = tokio::join!(
        suggestions_as_json(db, guild_id, &queue),
        language::spoken(guild_id, chosen.as_deref()),
    );
    let waiting = waiting?;

    let (late, recent, last) = arrivals;
    // Every suggestion has a category or none: together they give the total.
    let pending: i64 = categories.iter().map(|one| one.pending).sum();
    let categories: Vec<_> = categories
        .iter()
        .map(|one| ListedCategory {
            category: one.category.as_deref(),
            total: one.total,
            pending: one.pending,
            accepted: one.accepted,
        })
        .collect();
    Ok(Json(OverviewAnswer {
        config: settings(saved.as_ref(), channel_id),
        stats: OverviewStats {
            pending,
            stale_pending: late,
            created_recent: recent,
            resolved_recent: decisions.taken,
            acceptance_rate: decisions.acceptance,
            avg_response_hours: decisions.hours,
            last_created_at: last.as_ref().map(iso_date),
        },
        queue_truncated: pending > waiting.len() as i64,
        queue: waiting,
        category_stats: categories,
        message_labels: message_labels(lang),
    })
    .into_response())
}
