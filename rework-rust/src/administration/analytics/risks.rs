//! `GET /api/admin/analytics/risks`: the servers Kotbo may lose: a payment
//! failed, an end asked, a trial ending, or nobody using it anymore.
use chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::QueryTrait;

use super::{Admin, Names};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_measures::{guild_lifecycle as lifecycle, module_activation_stat as activation};
use entities_servers::guild;
use guild_core::modules::plan::FREE;

const TRIAL_HOURS: i64 = 48;
const UNUSED_DAYS: i64 = 14;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AtRisk {
    pub guild_id: String,
    pub name: String,
    pub plan: String,
    pub mrr_cents: i32,
    pub reason: &'static str,
    #[serde(rename = "dueDateOrDetails", skip_serializing_if = "Option::is_none")]
    pub due_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Risks {
    pub past_due: Vec<AtRisk>,
    pub cancel_scheduled: Vec<AtRisk>,
    pub trial_expiring_soon: Vec<AtRisk>,
    pub paid_inactive: Vec<AtRisk>,
}

/// A server whose trial ends within hours, and one nobody uses: its id, its
/// plan and what it pays, then when the trial ends.
type Trial = (String, String, i32, NaiveDateTime);
type Unused = (String, String, i32);

async fn ending_trials(db: &ADb, now: NaiveDateTime) -> Result<Vec<Trial>, DbErr> {
    lifecycle::Entity::find()
        .select_only()
        .columns([
            lifecycle::Column::GuildId,
            lifecycle::Column::Plan,
            lifecycle::Column::MrrCents,
            lifecycle::Column::TrialEndsAt,
        ])
        .filter(lifecycle::Column::TrialEndsAt.between(now, now + TimeDelta::hours(TRIAL_HOURS)))
        .filter(lifecycle::Column::TrialConvertedAt.is_null())
        .filter(lifecycle::Column::ChurnedAt.is_null())
        .into_tuple()
        .all(db)
        .await
}

async fn unused_servers(db: &ADb, now: NaiveDateTime) -> Result<Vec<Unused>, DbErr> {
    let in_use = activation::Entity::find()
        .select_only()
        .column(activation::Column::GuildId)
        .filter(activation::Column::GuildId.is_not_null())
        .filter(activation::Column::LastUsedAt.gte(now - TimeDelta::days(UNUSED_DAYS)))
        .into_query();
    lifecycle::Entity::find()
        .select_only()
        .columns([
            lifecycle::Column::GuildId,
            lifecycle::Column::Plan,
            lifecycle::Column::MrrCents,
        ])
        .filter(lifecycle::Column::Plan.ne(FREE))
        .filter(lifecycle::Column::ChurnedAt.is_null())
        .filter(lifecycle::Column::GuildId.not_in_subquery(in_use))
        .into_tuple()
        .all(db)
        .await
}

pub(super) async fn find(db: &ADb) -> Result<Risks, DbErr> {
    let now = now();
    let past_due = guild::Entity::find()
        .select_only()
        .columns([guild::Column::Id, guild::Column::Plan])
        .filter(guild::Column::StripeSubscriptionStatus.is_in(["past_due", "unpaid"]))
        .into_tuple::<(String, String)>()
        .all(db);
    let ending = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::Id,
            guild::Column::Plan,
            guild::Column::StripeCurrentPeriodEnd,
        ])
        .filter(guild::Column::StripeCancelAtPeriodEnd.eq(true))
        .filter(guild::Column::Plan.ne(FREE))
        .into_tuple::<(String, String, Option<NaiveDateTime>)>()
        .all(db);
    let (past_due, ending, trials, unused) = tokio::try_join!(
        past_due,
        ending,
        ending_trials(db, now),
        unused_servers(db, now)
    )?;

    let billed: HashSet<&str> = past_due
        .iter()
        .map(|(id, _)| id.as_str())
        .chain(ending.iter().map(|(id, ..)| id.as_str()))
        .collect();
    let mut ids = billed.clone();
    ids.extend(trials.iter().map(|(id, ..)| id.as_str()));
    ids.extend(unused.iter().map(|(id, ..)| id.as_str()));
    let worth = lifecycle::Entity::find()
        .select_only()
        .columns([lifecycle::Column::GuildId, lifecycle::Column::MrrCents])
        .filter(lifecycle::Column::GuildId.is_in(billed.iter().copied()))
        .into_tuple::<(String, i32)>()
        .all(db);
    let (worth, names) = tokio::try_join!(worth, Names::of(db, &ids))?;
    let worth: HashMap<String, i32> = worth.into_iter().collect();
    let worth_of = |id: &str| worth.get(id).copied().unwrap_or(0);

    let past_due = past_due.into_iter().map(|(guild_id, plan)| AtRisk {
        name: names.get(&guild_id),
        mrr_cents: worth_of(&guild_id),
        guild_id,
        plan,
        reason: "Défaut de paiement Stripe",
        due_at: None,
    });
    let cancel_scheduled = ending.into_iter().map(|(guild_id, plan, ends_at)| AtRisk {
        name: names.get(&guild_id),
        mrr_cents: worth_of(&guild_id),
        guild_id,
        plan,
        reason: "Résiliation programmée au terme",
        due_at: ends_at.as_ref().map(iso_date),
    });
    let trial_expiring_soon = trials
        .into_iter()
        .map(|(guild_id, plan, mrr_cents, ends_at)| AtRisk {
            name: names.get(&guild_id),
            guild_id,
            plan,
            mrr_cents,
            reason: "Essai gratuit arrivant à échéance sous 48h",
            due_at: Some(iso_date(&ends_at)),
        });
    let paid_inactive = unused
        .into_iter()
        .map(|(guild_id, plan, mrr_cents)| AtRisk {
            name: names.get(&guild_id),
            guild_id,
            plan,
            mrr_cents,
            reason: "Aucune commande ni usage depuis 14 jours",
            due_at: None,
        });
    Ok(Risks {
        past_due: past_due.collect(),
        cancel_scheduled: cancel_scheduled.collect(),
        trial_expiring_soon: trial_expiring_soon.collect(),
        paid_inactive: paid_inactive.collect(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    total_at_risk_count: usize,
    total_at_risk_mrr_cents: i64,
    past_due_count: usize,
    cancel_scheduled_count: usize,
    trial_expiring_count: usize,
    paid_inactive_count: usize,
    inactive_paying_count: usize,
    declining_usage_count: usize,
    #[serde(rename = "expiringTrials48hCount")]
    expiring_trials_count: usize,
    at_risk_mrr_cents: i64,
}

#[derive(Serialize)]
struct RisksAnswer<'a> {
    #[serde(flatten)]
    risks: &'a Risks,
    summary: Summary,
}

pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let risks = find(&engine.db).await?;
    // A server may be at risk for several reasons: it is lost only once.
    let paying: HashMap<&str, i32> = [
        &risks.past_due,
        &risks.cancel_scheduled,
        &risks.paid_inactive,
    ]
    .into_iter()
    .flatten()
    .map(|server| (server.guild_id.as_str(), server.mrr_cents))
    .collect();
    let trials = risks.trial_expiring_soon.iter();
    let only_trials: HashSet<&str> = trials
        .map(|server| server.guild_id.as_str())
        .filter(|id| !paying.contains_key(id))
        .collect();
    let cents: i64 = paying.values().map(|cents| i64::from(*cents)).sum();
    let summary = Summary {
        total_at_risk_count: paying.len() + only_trials.len(),
        total_at_risk_mrr_cents: cents,
        past_due_count: risks.past_due.len(),
        cancel_scheduled_count: risks.cancel_scheduled.len(),
        trial_expiring_count: risks.trial_expiring_soon.len(),
        paid_inactive_count: risks.paid_inactive.len(),
        inactive_paying_count: risks.paid_inactive.len(),
        declining_usage_count: 0,
        expiring_trials_count: risks.trial_expiring_soon.len(),
        at_risk_mrr_cents: cents,
    };
    let risks = &risks;
    Ok(Json(RisksAnswer { risks, summary }).into_response())
}
