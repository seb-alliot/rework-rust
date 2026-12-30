//! A server's plan set by hand, its link with Stripe forgotten, its free
//! trial given back.
use runique::prelude::serde_json::json;
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{log, name_of, server_in, unknown};
use base_bot::told::after_write::{PLAN, tell_bot};
use base_database::db::create_or_change;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::{GuildInPath, JsonBody},
    response::Failure,
};
use base_writing::sent_values::text;
use bot_administrators::Admin;
use entities_kotbo_admin::billing_trial as trial;
use entities_servers::guild;
use guild_core::{modules::plan::PLANS, save};
use guild_staff_server::inherited_plan;

/// `PUT /api/admin/guilds/{guild_id}/plan`: `{ plan, reason? }`. A server the
/// database doesn't know yet may get a plan before its first visit.
pub async fn set_plan(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, why);
    let db = &engine.db;
    let guild_id = path
        .guild_id
        .ok_or_else(|| refused(&t("api.server_id_invalid")))?;
    // An unknown plan isn't taken for the free one: a slip must not close a
    // customer's modules.
    let asked = body.get("plan").and_then(|plan| plan.as_str());
    let asked = asked.unwrap_or_default().to_uppercase();
    let plan = PLANS.into_iter().find(|plan| *plan == asked);
    let plan = plan.ok_or_else(|| refused(&tf("api.plan_unknown", &[&PLANS.join(", ")])))?;
    let reason = match text(body.get("reason")) {
        "" => "geste administrateur",
        reason => reason,
    };

    let row = guild::ActiveModel {
        id: Set(guild_id.clone()),
        plan: Set(plan.to_string()),
        ..Default::default()
    };
    create_or_change(db, row, &[guild::Column::Id]).await?;
    forget_server_at_once(&engine, &guild_id).await;
    tell_bot(&guild_id, PLAN);
    if let Err(error) = inherited_plan::follow_all(&engine, &guild_id).await {
        tracing::error!(%error, guild_id, "serveurs staff de l'offre illisibles");
    }

    let name = name_of(db, &guild_id).await;
    let summary = format!("Offre de {name} posée à {plan} ({reason})");
    let metadata = json!({ "plan": plan, "reason": reason });
    log(
        db,
        &admin,
        "guild.plan.set",
        &guild_id,
        summary,
        Some(metadata),
    )
    .await;
    Ok(Json(json!({
        "ok": true,
        "plan": plan,
        "message": tf("api.plan_set", &[plan]),
    }))
    .into_response())
}

/// `POST /api/admin/guilds/{guild_id}/billing/detach`. Nothing is cancelled at
/// Stripe: a subscription goes on there until it is ended there.
pub async fn detach(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = server_in(path)?;
    type Link = (Option<String>, Option<String>);
    let link: Option<Link> = guild::Entity::find_by_id(guild_id.as_str())
        .select_only()
        .columns([
            guild::Column::StripeSubscriptionId,
            guild::Column::StripeCustomerId,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let (subscription_id, customer_id) = link.ok_or_else(unknown)?;

    let changes = guild::ActiveModel {
        stripe_customer_id: Set(None),
        stripe_subscription_id: Set(None),
        stripe_subscription_status: Set(None),
        stripe_price_id: Set(None),
        stripe_cancel_at_period_end: Set(false),
        stripe_current_period_end: Set(None),
        ..Default::default()
    };
    save(db, &guild_id, changes).await?;
    forget_server_at_once(&engine, &guild_id).await;

    let name = name_of(db, &guild_id).await;
    let summary = format!("Facturation Stripe détachée de {name}");
    let metadata = json!({
        "previousSubscriptionId": subscription_id,
        "previousCustomerId": customer_id,
    });
    let action = "guild.billing.detach";
    log(db, &admin, action, &guild_id, summary, Some(metadata)).await;
    let message = if subscription_id.is_some_and(|id| !id.is_empty()) {
        t("api.stripe_detached_still_billed")
    } else {
        t("api.stripe_detached")
    };
    Ok(Json(json!({ "ok": true, "message": message })).into_response())
}

/// `POST /api/admin/guilds/{guild_id}/billing/trial-reset`. The same row keeps
/// the trial from the server and from the account that opened it: both get it
/// back.
pub async fn reset_trial(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let never = || Failure::refused(StatusCode::NOT_FOUND, &t("api.trial_never_opened"));
    let db = &engine.db;
    let guild_id = path.guild_id.ok_or_else(never)?;
    let removed = trial::Entity::delete_many()
        .filter(trial::Column::GuildId.eq(&guild_id))
        .exec_with_returning(db)
        .await?;
    let trial = removed.into_iter().next().ok_or_else(never)?;

    let name = name_of(db, &guild_id).await;
    let summary = format!("Essai gratuit rendu à {name}");
    let was_used = trial.subscription_id.is_some_and(|id| !id.is_empty());
    let metadata = json!({ "discordUserId": trial.discord_user_id, "consumed": was_used });
    let action = "guild.billing.trial_reset";
    log(db, &admin, action, &guild_id, summary, Some(metadata)).await;
    let message = tf("api.trial_given_back", &[&trial.discord_user_id]);
    Ok(Json(json!({ "ok": true, "message": message })).into_response())
}
