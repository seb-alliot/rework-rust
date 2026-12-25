//! `GET /api/admin/analytics/risks`: the servers Kotbo may lose: a payment
//! failed, an end asked, a trial ending, or nobody using it anymore.
use chrono::TimeDelta;
use runique::prelude::serde_json::json;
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
    let trials = lifecycle::Entity::find()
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
        .into_tuple::<(String, String, i32, NaiveDateTime)>()
        .all(db);
    let in_use = activation::Entity::find()
        .select_only()
        .column(activation::Column::GuildId)
        .filter(activation::Column::GuildId.is_not_null())
        .filter(activation::Column::LastUsedAt.gte(now - TimeDelta::days(UNUSED_DAYS)))
        .into_query();
    let unused = lifecycle::Entity::find()
        .select_only()
        .columns([
            lifecycle::Column::GuildId,
            lifecycle::Column::Plan,
            lifecycle::Column::MrrCents,
        ])
        .filter(lifecycle::Column::Plan.ne(FREE))
        .filter(lifecycle::Column::ChurnedAt.is_null())
        .filter(lifecycle::Column::GuildId.not_in_subquery(in_use))
        .into_tuple::<(String, String, i32)>()
        .all(db);
    let (past_due, ending, trials, unused) = tokio::try_join!(past_due, ending, trials, unused)?;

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

    let past_due = past_due.iter().map(|(id, plan)| AtRisk {
        guild_id: id.clone(),
        name: names.get(id),
        plan: plan.clone(),
        mrr_cents: worth_of(id),
        reason: "Défaut de paiement Stripe",
        due_at: None,
    });
    let cancel_scheduled = ending.iter().map(|(id, plan, ends_at)| AtRisk {
        guild_id: id.clone(),
        name: names.get(id),
        plan: plan.clone(),
        mrr_cents: worth_of(id),
        reason: "Résiliation programmée au terme",
        due_at: ends_at.as_ref().map(iso_date),
    });
    let trial_expiring_soon = trials.iter().map(|(id, plan, cents, ends_at)| AtRisk {
        guild_id: id.clone(),
        name: names.get(id),
        plan: plan.clone(),
        mrr_cents: *cents,
        reason: "Essai gratuit arrivant à échéance sous 48h",
        due_at: Some(iso_date(ends_at)),
    });
    let paid_inactive = unused.iter().map(|(id, plan, cents)| AtRisk {
        guild_id: id.clone(),
        name: names.get(id),
        plan: plan.clone(),
        mrr_cents: *cents,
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
    let mut answer = json!(risks);
    answer["summary"] = json!({
        "totalAtRiskCount": paying.len() + only_trials.len(),
        "totalAtRiskMrrCents": cents,
        "pastDueCount": risks.past_due.len(),
        "cancelScheduledCount": risks.cancel_scheduled.len(),
        "trialExpiringCount": risks.trial_expiring_soon.len(),
        "paidInactiveCount": risks.paid_inactive.len(),
        "inactivePayingCount": risks.paid_inactive.len(),
        "decliningUsageCount": 0,
        "expiringTrials48hCount": risks.trial_expiring_soon.len(),
        "atRiskMrrCents": cents,
    });
    Ok(Json(answer).into_response())
}
