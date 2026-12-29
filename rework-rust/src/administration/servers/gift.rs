//! `POST /api/admin/guilds/{guild_id}/billing/gift`: a plan offered to a
//! server for a while. It isn't a subscription: nothing renews it, and the
//! server goes back to the free plan by itself.
use runique::chrono::{Local, Months, TimeDelta};
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{access, log, name_of, server_in, unknown};
use crate::activation_codes::PERMANENT;
use base_bot::told::after_write::{PLAN, tell_bot};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_web::{
    request::{GuildInPath, JsonBody},
    response::Failure,
};
use base_writing::{
    format::iso_date,
    sent_values::{number, text},
};
use bot_administrators::Admin;
use entities_kotbo_admin::billing_gift as gift;
use entities_servers::guild;
use guild_core::{
    modules::plan::{FREE, PLANS, plan_named, plan_title},
    save,
};
use guild_onboarding::gift_redeemed;
use guild_staff_server::inherited_plan;

/// How long a gift may last, in months.
const LENGTHS: [u32; 4] = [1, 3, 6, 12];

/// So many months from now, in minutes. They follow the calendar: three
/// months given on 31 January end on 30 April.
fn minutes_of(months: u32) -> i64 {
    let start = Local::now();
    let length = start
        .checked_add_months(Months::new(months))
        .map_or(TimeDelta::days(30 * i64::from(months)), |end| end - start);
    (length.num_milliseconds() + 30_000) / 60_000
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGift<'a> {
    pub id: &'a str,
    pub code: Option<&'a str>,
    pub plan: &'a str,
    pub plan_name: &'a str,
    pub months: i32,
    pub source: &'a str,
    pub amount_cents: Option<i32>,
    pub purchased_by_id: &'a str,
    pub target_guild_id: Option<&'a str>,
    pub paid_at: Option<String>,
    pub redeemed_by_guild_id: Option<&'a str>,
    pub redeemed_at: Option<String>,
    pub expires_at: Option<String>,
    pub note: Option<&'a str>,
    pub created_at: String,
}

fn gift_as_json(gift: &gift::Model) -> ShownGift<'_> {
    let plan = plan_named(&gift.plan);
    ShownGift {
        id: &gift.id,
        code: gift.code.as_deref(),
        plan,
        plan_name: plan_title(plan),
        months: gift.months,
        source: &gift.source,
        amount_cents: gift.amount_cents,
        purchased_by_id: &gift.purchased_by_id,
        target_guild_id: gift.target_guild_id.as_deref(),
        paid_at: gift.paid_at.as_ref().map(iso_date),
        redeemed_by_guild_id: gift.redeemed_by_guild_id.as_deref(),
        redeemed_at: gift.redeemed_at.as_ref().map(iso_date),
        expires_at: gift.expires_at.as_ref().map(iso_date),
        note: gift.note.as_deref(),
        created_at: iso_date(&gift.created_at),
    }
}

/// Opens the plan to the server and keeps the gift; `None` for a server the
/// database doesn't know. One already open for good on a paid plan gets no
/// end.
async fn grant(
    db: &ADb,
    guild_id: &str,
    (plan, months): (&'static str, u32),
    actor_id: &str,
    note: Option<String>,
) -> Result<Option<gift::Model>, DbErr> {
    let transaction = db.begin().await?;
    let current: Option<(String, String, Option<NaiveDateTime>)> =
        guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([
                guild::Column::Plan,
                guild::Column::AccessType,
                guild::Column::AccessExpiresAt,
            ])
            .lock_exclusive()
            .into_tuple()
            .one(&transaction)
            .await?;
    let Some((former_plan, access_type, ends_at)) = current else {
        return Ok(None);
    };
    // A free server is open for good too, but nobody paid for that.
    let stays_permanent = access_type == PERMANENT && plan_named(&former_plan) != FREE;
    let (access, expires_at) = if stays_permanent {
        (<guild::ActiveModel as Default>::default(), None)
    } else {
        let (access, end) = access::extended(ends_at, minutes_of(months), "SUBSCRIPTION");
        (access, Some(end))
    };
    let changes = guild::ActiveModel {
        plan: Set(plan.to_string()),
        ..access
    };
    save(&transaction, guild_id, changes).await?;

    let now = now();
    let kept = gift::ActiveModel {
        plan: Set(plan.to_string()),
        months: Set(i32::try_from(months).unwrap_or(i32::MAX)),
        purchased_by_id: Set(actor_id.to_string()),
        target_guild_id: Set(Some(guild_id.to_string())),
        source: Set("ADMIN".to_string()),
        // Nothing was paid, but the gift is honoured: it isn't one waiting for
        // its payment.
        paid_at: Set(Some(now)),
        redeemed_by_guild_id: Set(Some(guild_id.to_string())),
        redeemed_by_id: Set(Some(actor_id.to_string())),
        redeemed_at: Set(Some(now)),
        expires_at: Set(expires_at),
        note: Set(note),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    Ok(Some(kept))
}

/// `{ plan, months, note? }`.
pub async fn give(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let refused = |why: String| Failure::refused(StatusCode::BAD_REQUEST, &why);
    let db = &engine.db;
    let asked = body.get("plan").and_then(Value::as_str);
    let asked = asked.unwrap_or_default().to_uppercase();
    let mut paid = PLANS.into_iter().filter(|plan| *plan != FREE);
    let plan = paid.find(|plan| *plan == asked).ok_or_else(|| {
        let known = PLANS.into_iter().filter(|plan| *plan != FREE);
        let known = known.collect::<Vec<_>>().join(", ");
        refused(tf("api.plan_unknown", &[&known]))
    })?;
    let months = number(body.get("months"))
        .and_then(|sent| {
            LENGTHS
                .into_iter()
                .find(|length| f64::from(*length) == sent)
        })
        .ok_or_else(|| refused(t("api.gift_length_invalid").into_owned()))?;
    let note = Some(text(body.get("note"))).filter(|note| !note.is_empty());
    let guild_id = server_in(path)?;
    let actor_id = admin.session.user_id.as_str();

    let given = grant(
        db,
        &guild_id,
        (plan, months),
        actor_id,
        note.map(str::to_string),
    );
    let gift = given.await?.ok_or_else(unknown)?;

    let reason = format!("geste commercial de {actor_id}");
    gift_redeemed(db, &guild_id, plan, months, reason);
    forget_server_at_once(&engine, &guild_id).await;
    tell_bot(&guild_id, PLAN);
    if let Err(error) = inherited_plan::follow_all(&engine, &guild_id).await {
        tracing::error!(%error, guild_id, "serveurs staff du cadeau illisibles");
    }

    let title = plan_title(plan);
    let name = name_of(db, &guild_id).await;
    let summary = format!("{title} offert à {name} pour {months} mois");
    let metadata = json!({
        "plan": plan,
        "months": months,
        "giftId": gift.id,
        "note": gift.note,
    });
    let action = "guild.billing.gift";
    log(db, &admin, action, &guild_id, summary, Some(metadata)).await;
    let message = if gift.expires_at.is_none() {
        tf("api.gift_without_end", &[title])
    } else {
        tf("api.gift_given", &[title, &months.to_string()])
    };
    let answer = json!({ "ok": true, "gift": gift_as_json(&gift), "message": message });
    Ok(Json(answer).into_response())
}
