//! What the achievements count about a member, on every server at once.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::level_curve::{Curve, USUAL};
use crate::{
    common::db::now,
    entities::{
        billing_consent as consent, billing_gift as gift, billing_invoice as invoice,
        billing_trial as trial, guild, level_config, member_level,
        rank_card_supporter as supporter, referral_code, reputation_vote,
        rpg_quest_progress as quest_progress, rpg_quest_team_progress as team_progress,
        starboard_entry,
    },
    guild::network::data_server,
    user::access::is_bot_admin,
};

/// Every measure read from the database, by the name the catalogue gives it.
pub const MEASURES: [&str; 9] = [
    "staff",
    "supporterMonths",
    "giftsOffered",
    "maxLevel",
    "firstPlaces",
    "reputation",
    "starboard",
    "questsClaimed",
    "referrals",
];

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const MONTH_MS: i64 = 30 * DAY_MS;
/// A payment being retried isn't counted: the month wasn't paid.
const PAYING: &str = "active";
/// Being first means something among that many members with XP.
const FEWEST_MEMBERS: u64 = 10;
/// The servers looked at for a first place, those with the most XP first.
const MOST_RANKINGS: u64 = 25;
const MOST_LEVELS: u64 = 200;
/// A regular player has one contribution by team quest and by window.
const CONTRIBUTIONS_AT_ONCE: u64 = 200;

pub async fn read(db: &ADb, measure: &str, user_id: &str) -> Result<f64, DbErr> {
    Ok(match measure {
        "staff" => f64::from(u8::from(is_bot_admin(db, user_id).await?)),
        "supporterMonths" => supporter_months(db, user_id).await? as f64,
        "giftsOffered" => gifts_offered(db, user_id).await? as f64,
        "maxLevel" => highest_level(db, user_id).await?,
        "firstPlaces" => first_places(db, user_id).await?,
        "reputation" => reputation(db, user_id).await? as f64,
        "starboard" => starboard(db, user_id).await? as f64,
        "questsClaimed" => quests_done(db, user_id).await? as f64,
        "referrals" => paid_referrals(db, user_id).await? as f64,
        _ => 0.0,
    })
}

/// The months a member has paid for a server without a break.
async fn supporter_months(db: &ADb, user_id: &str) -> Result<i64, DbErr> {
    let known = supporter::Entity::find_by_id(user_id.to_string())
        .one(db)
        .await?;
    let known = match known {
        Some(known) => Some(known),
        None => first_seen_paying(db, user_id).await?,
    };
    let Some(paying) = known else {
        return Ok(0);
    };
    let end = Ord::min(now(), paying.covered_until);
    let paid = (end - paying.streak_started_at).num_milliseconds();
    Ok(Ord::max(0, paid.div_euclid(MONTH_MS)))
}

/// Writes down since when a member pays, for a subscription older than this
/// count. On each server the last consent dates the running subscription;
/// across servers the oldest of those wins, so that a new paid server doesn't
/// start a long-time payer over.
async fn first_seen_paying(db: &ADb, user_id: &str) -> Result<Option<supporter::Model>, DbErr> {
    let paid: Vec<(String, Option<NaiveDateTime>)> = guild::Entity::find()
        .select_only()
        .columns([guild::Column::Id, guild::Column::StripeCurrentPeriodEnd])
        .filter(guild::Column::BillingOwnerId.eq(user_id))
        .filter(guild::Column::StripeSubscriptionStatus.eq(PAYING))
        .filter(guild::Column::StripeCurrentPeriodEnd.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let Some(covered_until) = paid.iter().filter_map(|(_, end)| *end).max() else {
        return Ok(None);
    };
    let consents: Vec<(Option<String>, NaiveDateTime)> = consent::Entity::find()
        .select_only()
        .columns([consent::Column::GuildId, consent::Column::CreatedAt])
        .filter(consent::Column::DiscordUserId.eq(user_id))
        .filter(consent::Column::Kind.eq("SUBSCRIPTION"))
        .filter(consent::Column::GuildId.is_in(paid.iter().map(|(id, _)| id.as_str())))
        .order_by_desc(consent::Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
    let mut last_by_server: HashMap<String, NaiveDateTime> = HashMap::new();
    for (guild_id, given_at) in consents {
        if let Some(guild_id) = guild_id {
            last_by_server.entry(guild_id).or_insert(given_at);
        }
    }
    let started_at = last_by_server.values().min().copied().unwrap_or_else(now);

    // Two reads at once write the same line: the first one stays.
    supporter::Entity::insert_many([supporter::ActiveModel {
        user_id: Set(user_id.to_string()),
        streak_started_at: Set(started_at),
        covered_until: Set(covered_until),
        updated_at: Set(now()),
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    supporter::Entity::find_by_id(user_id.to_string())
        .one(db)
        .await
}

/// The gifts a member paid for, without those the Kotbo team hands out.
async fn gifts_offered(db: &ADb, user_id: &str) -> Result<u64, DbErr> {
    gift::Entity::find()
        .filter(gift::Column::PurchasedById.eq(user_id))
        .filter(gift::Column::PaidAt.is_not_null())
        .filter(gift::Column::Source.ne("ADMIN"))
        .count(db)
        .await
}

/// The member's XP on each server where they have some, the most first.
async fn xp_by_server(db: &ADb, user_id: &str, most: u64) -> Result<Vec<(String, i32)>, DbErr> {
    member_level::Entity::find()
        .select_only()
        .columns([member_level::Column::GuildId, member_level::Column::Xp])
        .filter(member_level::Column::UserId.eq(user_id))
        .filter(member_level::Column::Xp.gt(0))
        .order_by_desc(member_level::Column::Xp)
        .limit(most)
        .into_tuple()
        .all(db)
        .await
}

/// The highest level the member reached, by the curve of each server. The
/// settings are only read: a server that never set the levels gets no line.
async fn highest_level(db: &ADb, user_id: &str) -> Result<f64, DbErr> {
    let levels = xp_by_server(db, user_id, MOST_LEVELS).await?;
    if levels.is_empty() {
        return Ok(0.0);
    }
    let settings = level_config::Entity::find()
        .filter(level_config::Column::GuildId.is_in(levels.iter().map(|(id, _)| id.as_str())))
        .all(db)
        .await?;
    let curves: HashMap<&str, Curve> = settings
        .iter()
        .map(|settings| (settings.guild_id.as_str(), Curve::of(settings)))
        .collect();
    let highest = levels
        .iter()
        .map(|(guild_id, xp)| {
            let curve = curves.get(guild_id.as_str()).unwrap_or(&USUAL);
            curve.level_from(f64::from(*xp))
        })
        .fold(0.0, f64::max);
    Ok(highest)
}

/// 1 when the member is alone at the top of a server's ranking. A tie doesn't
/// make a first, and members without XP don't make a ranking.
async fn first_places(db: &ADb, user_id: &str) -> Result<f64, DbErr> {
    for (guild_id, xp) in xp_by_server(db, user_id, MOST_RANKINGS).await? {
        // The levels of a server in a network are kept on the one whose data it uses.
        let data_id = data_server(db, &guild_id).await;
        let ranking = || {
            member_level::Entity::find().filter(member_level::Column::GuildId.eq(data_id.as_str()))
        };
        let rivals = ranking()
            .filter(member_level::Column::UserId.ne(user_id))
            .filter(member_level::Column::Xp.gte(xp))
            .count(db)
            .await?;
        if rivals > 0 {
            continue;
        }
        let members = ranking()
            .filter(member_level::Column::Xp.gt(0))
            .count(db)
            .await?;
        if members >= FEWEST_MEMBERS {
            return Ok(1.0);
        }
    }
    Ok(0.0)
}

async fn reputation(db: &ADb, user_id: &str) -> Result<i64, DbErr> {
    let received: Option<Option<i64>> = reputation_vote::Entity::find()
        .select_only()
        .column_as(reputation_vote::Column::Value.sum(), "received")
        .filter(reputation_vote::Column::ReceiverId.eq(user_id))
        .into_tuple()
        .one(db)
        .await?;
    Ok(Ord::max(0, received.flatten().unwrap_or(0)))
}

/// The member's messages posted on a starboard.
async fn starboard(db: &ADb, user_id: &str) -> Result<u64, DbErr> {
    starboard_entry::Entity::find()
        .filter(starboard_entry::Column::AuthorId.eq(user_id))
        .filter(starboard_entry::Column::PostedAt.is_not_null())
        .count(db)
        .await
}

/// The quests the member saw through. One of their own counts each time it
/// paid; a team's counts for each member who gave to it, once the team is paid.
async fn quests_done(db: &ADb, user_id: &str) -> Result<i64, DbErr> {
    let own: Option<Option<i64>> = quest_progress::Entity::find()
        .select_only()
        .column_as(quest_progress::Column::Completions.sum(), "done")
        .filter(quest_progress::Column::UserId.eq(user_id))
        .filter(quest_progress::Column::TeamKey.eq(""))
        .into_tuple()
        .one(db)
        .await?;
    let mut done = own.flatten().unwrap_or(0);

    let mut after: Option<String> = None;
    loop {
        let mut given = quest_progress::Entity::find()
            .select_only()
            .columns([
                quest_progress::Column::Id,
                quest_progress::Column::QuestId,
                quest_progress::Column::TeamKey,
                quest_progress::Column::WindowKey,
            ])
            .filter(quest_progress::Column::UserId.eq(user_id))
            .filter(quest_progress::Column::TeamKey.ne(""))
            .filter(quest_progress::Column::Current.gt(0));
        if let Some(after) = &after {
            given = given.filter(quest_progress::Column::Id.gt(after.as_str()));
        }
        let given: Vec<(String, String, String, String)> = given
            .order_by_asc(quest_progress::Column::Id)
            .limit(CONTRIBUTIONS_AT_ONCE)
            .into_tuple()
            .all(db)
            .await?;
        let Some((last, ..)) = given.last() else {
            break;
        };
        after = Some(last.clone());
        let is_last_page = (given.len() as u64) < CONTRIBUTIONS_AT_ONCE;

        let mut of_teams = Condition::any();
        for (_, quest_id, team_key, window_key) in &given {
            of_teams = of_teams.add(
                Condition::all()
                    .add(team_progress::Column::QuestId.eq(quest_id.as_str()))
                    .add(team_progress::Column::TeamKey.eq(team_key.as_str()))
                    .add(team_progress::Column::WindowKey.eq(window_key.as_str())),
            );
        }
        let paid = team_progress::Entity::find()
            .filter(team_progress::Column::RewardedAt.is_not_null())
            .filter(of_teams)
            .count(db)
            .await?;
        done += paid as i64;
        if is_last_page {
            break;
        }
    }
    Ok(done)
}

/// The subscriptions started with the member's code that were paid at least once.
async fn paid_referrals(db: &ADb, user_id: &str) -> Result<usize, DbErr> {
    let code: Option<String> = referral_code::Entity::find()
        .select_only()
        .column(referral_code::Column::Code)
        .filter(referral_code::Column::DiscordUserId.eq(user_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some(code) = code else {
        return Ok(0);
    };
    let started: Vec<Option<String>> = trial::Entity::find()
        .select_only()
        .column(trial::Column::SubscriptionId)
        .filter(trial::Column::ReferralCode.eq(code))
        .filter(trial::Column::SubscriptionId.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let started: Vec<String> = started.into_iter().flatten().collect();
    if started.is_empty() {
        return Ok(0);
    }
    let paid: Vec<Option<String>> = invoice::Entity::find()
        .select_only()
        .column(invoice::Column::SubscriptionId)
        .distinct()
        .filter(invoice::Column::SubscriptionId.is_in(started))
        .filter(invoice::Column::Status.eq("paid"))
        .filter(invoice::Column::AmountPaidCents.gt(0))
        .into_tuple()
        .all(db)
        .await?;
    Ok(paid.len())
}
