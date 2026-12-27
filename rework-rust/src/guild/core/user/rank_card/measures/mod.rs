//! What the achievements count about a member, on every server at once.
mod progress;

use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::QueryTrait;
use sea_query::Func;

use crate::user::access::is_bot_admin;
use base_database::db::now;
use entities_kotbo_admin::{
    billing_consent as consent, billing_gift as gift, billing_trial as trial, referral_code,
};
use entities_measures::billing_invoice as invoice;
use entities_progression::{rank_card_supporter as supporter, reputation_vote, starboard_entry};
use entities_servers::guild;
use progress::{first_places, highest_level, quests_done};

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

async fn read(db: &ADb, measure: &str, user_id: &str) -> Result<f64, DbErr> {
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

/// The measures `is_needed` asks for, read together, in the order of [`MEASURES`];
/// `None` for the others.
pub async fn read_together(
    db: &ADb,
    user_id: &str,
    is_needed: impl Fn(&'static str) -> bool,
) -> [(&'static str, Option<Result<f64, DbErr>>); 9] {
    let [
        staff,
        supporter,
        gifts,
        level,
        first_places,
        reputation,
        starboard,
        quests,
        referrals,
    ] = MEASURES.map(|measure| {
        let is_needed = is_needed(measure);
        async move {
            let reached = if is_needed {
                Some(read(db, measure, user_id).await)
            } else {
                None
            };
            (measure, reached)
        }
    });
    tokio::join!(
        staff,
        supporter,
        gifts,
        level,
        first_places,
        reputation,
        starboard,
        quests,
        referrals,
    )
    .into()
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

/// The subscriptions started with the member's code that were paid at least once.
async fn paid_referrals(db: &ADb, user_id: &str) -> Result<i64, DbErr> {
    let own_code = referral_code::Entity::find()
        .select_only()
        .column(referral_code::Column::Code)
        .filter(referral_code::Column::DiscordUserId.eq(user_id))
        .into_query();
    let started = trial::Entity::find()
        .select_only()
        .column(trial::Column::SubscriptionId)
        .filter(trial::Column::ReferralCode.in_subquery(own_code))
        .filter(trial::Column::SubscriptionId.is_not_null())
        .into_query();
    let paid: Option<i64> = invoice::Entity::find()
        .select_only()
        .expr_as(
            Func::count_distinct(Expr::col(invoice::Column::SubscriptionId)),
            "paid",
        )
        .filter(invoice::Column::SubscriptionId.in_subquery(started))
        .filter(invoice::Column::Status.eq("paid"))
        .filter(invoice::Column::AmountPaidCents.gt(0))
        .into_tuple()
        .one(db)
        .await?;
    Ok(paid.unwrap_or(0))
}
