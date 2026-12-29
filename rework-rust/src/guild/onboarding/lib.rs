//! `/api/dashboard/guilds/{guild_id}/onboarding`: the setup of a server, kept to
//! resume it on another device, and its end.
pub mod acquisition;
pub mod formulaires;
pub mod landing_funnel;
mod routes;
mod screens;

pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::translation::t;
use runique::{prelude::*, utils::aliases::ADb};

use self::acquisition::Step;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{now, read_column};
use base_settings::SETTINGS;
use base_web::{
    request::JsonBody,
    response::{Failure, json_error},
};
use entities_servers::guild;
use guild_core::{access::InGuild, modules::plan, not_found, save};

/// The setup only keeps a handful of answers.
const MAX_LENGTH: usize = 16_384;

/// What ending the setup reads of a server: its plan, its subscription, its kind
/// of access, its activation code, then the setup kept.
type Known = (
    String,
    Option<String>,
    String,
    Option<String>,
    Option<Value>,
);

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let Some(state) = saved_setup(&engine, &member.guild_id).await? else {
        return Ok(not_found());
    };
    acquisition::record_first_opening(&engine.db, &member.guild_id);
    Ok(Json(json!({ "state": state })).into_response())
}

pub async fn save_setup(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(mut body): JsonBody,
) -> Result<Response, Failure> {
    let state = match body.get_mut("state").map(Value::take) {
        // Starting the setup again.
        Some(Value::Null) => None,
        Some(state @ Value::Object(_)) => Some(state),
        _ => {
            return Ok(json_error(
                StatusCode::BAD_REQUEST,
                &t("api.onboarding_not_object"),
            ));
        }
    };
    if state
        .as_ref()
        .is_some_and(|state| state.to_string().encode_utf16().count() > MAX_LENGTH)
    {
        return Ok(json_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            &t("api.onboarding_too_large"),
        ));
    }

    let transaction = engine.db.begin().await?;
    // Held until it is written again: the steps are told by what it was.
    let previous: Option<Option<Value>> = guild::Entity::find_by_id(member.guild_id.as_str())
        .select_only()
        .column(guild::Column::OnboardingState)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple()
        .one(&transaction)
        .await?;
    let Some(previous) = previous else {
        return Ok(not_found());
    };
    let steps = state
        .as_ref()
        .map_or_else(Vec::new, |state| screens::reached(previous.as_ref(), state));
    let changes = guild::ActiveModel {
        onboarding_state: Set(state),
        ..Default::default()
    };
    save(&transaction, &member.guild_id, changes).await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    if !steps.is_empty() {
        acquisition::reached(&engine.db, &member.guild_id, steps);
    }
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /onboarding/complete`: ends the setup without a payment, on the plan the
/// server has. Asking again changes nothing: the first end is the one kept.
pub async fn complete(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let deferred = body.get("deferred") == Some(&Value::Bool(true));
    let guild_id = member.guild_id.as_str();
    let transaction = engine.db.begin().await?;
    let known: Option<Known> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::Plan,
            guild::Column::StripeSubscriptionId,
            guild::Column::AccessType,
            guild::Column::ActivationCode,
            guild::Column::OnboardingState,
        ])
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple()
        .one(&transaction)
        .await?;
    let Some((plan, subscription, access_type, code, state)) = known else {
        return Ok(not_found());
    };

    let reason = if deferred {
        "différé depuis welcome"
    } else if plan::is_served_by(
        &plan,
        subscription.as_deref(),
        &access_type,
        code.as_deref(),
    ) {
        "dernier écran, rien à payer"
    } else {
        "dernier écran, offre gratuite"
    };
    let mut state = match state {
        Some(Value::Object(state)) => state,
        _ => serde_json::Map::new(),
    };
    if deferred {
        state.insert("deferred".to_string(), true.into());
        let changes = guild::ActiveModel {
            onboarding_state: Set(Some(state.clone().into())),
            ..Default::default()
        };
        save(&transaction, guild_id, changes).await?;
    }
    let closed = SETTINGS.onboarding && close(&transaction, guild_id).await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, guild_id).await;
    if closed {
        let completed = Step::completed(reason, &state.into());
        acquisition::reached(&engine.db, guild_id, vec![completed]);
    }
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Whether the server ends its setup with nothing to pay; `false` for an unknown one.
pub async fn is_free_to_end(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let known: Option<(String, Option<String>, String, Option<String>)> =
        guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([
                guild::Column::Plan,
                guild::Column::StripeSubscriptionId,
                guild::Column::AccessType,
                guild::Column::ActivationCode,
            ])
            .into_tuple()
            .one(db)
            .await?;
    Ok(
        known.is_some_and(|(plan, subscription, access_type, code)| {
            plan::is_served_by(
                &plan,
                subscription.as_deref(),
                &access_type,
                code.as_deref(),
            )
        }),
    )
}

/// What an administrator of the bot gets when they end a server's setup.
pub enum Skipped {
    UnknownServer,
    AlreadyDone,
    Done,
}

/// Takes a server out of the setup, on the plan it has.
pub async fn skip(engine: &AEngine, guild_id: &str) -> Result<Skipped, DbErr> {
    let Some(state) = saved_setup(engine, guild_id).await? else {
        return Ok(Skipped::UnknownServer);
    };
    if !close(&engine.db, guild_id).await? {
        return Ok(Skipped::AlreadyDone);
    }
    forget_server_at_once(engine, guild_id).await;
    let completed = Step::completed("admin_skip", &state.unwrap_or_default());
    acquisition::reached(&engine.db, guild_id, vec![completed]);
    Ok(Skipped::Done)
}

/// Records that a server got Kotbo as a gift, for a while.
pub fn gift_redeemed(db: &ADb, guild_id: &str, plan: &'static str, months: u32, reason: String) {
    let redeemed = Step::GiftRedeemed {
        plan,
        months,
        reason,
    };
    acquisition::reached(db, guild_id, vec![redeemed]);
}

/// Marks the setup as done, within the action that ends it; `false` when it already was.
pub async fn close<C: ConnectionTrait>(db: &C, guild_id: &str) -> Result<bool, DbErr> {
    let now = now();
    let closed = guild::Entity::update_many()
        .set(guild::ActiveModel {
            onboarding_completed_at: Set(Some(now)),
            updated_at: Set(now),
            ..Default::default()
        })
        .filter(guild::Column::Id.eq(guild_id))
        .filter(guild::Column::OnboardingCompletedAt.is_null())
        .exec(db)
        .await?;
    Ok(closed.rows_affected > 0)
}

/// The setup kept for the server, empty or not; `None` for an unknown server.
async fn saved_setup(engine: &AEngine, guild_id: &str) -> Result<Option<Option<Value>>, DbErr> {
    read_column::<guild::Entity, Option<Value>>(
        &engine.db,
        guild::Column::OnboardingState,
        (guild::Column::Id, guild_id),
    )
    .await
}
