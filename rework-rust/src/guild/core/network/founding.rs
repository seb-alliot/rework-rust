//! `POST /api/dashboard/guilds/{guild_id}/billing/network`: founds the
//! network a server leads, or renames it. For the server's administrators.
//!
//! Reading the network shows names Discord gives, and a server joining or
//! leaving changes at once whose data the bot uses: those stay with the bot.
use runique::prelude::serde_json::{Value, json};
use runique::{axum::body::Bytes, prelude::*, translation::t};
use sea_orm::TransactionTrait;

use crate::{
    access::Own,
    modules::plan::{FREE, plan_of},
};
use base::common::{
    web::{
        response::Failure,
        sent_values::{cut_text, text},
    },
    writing::format::iso_date,
};
use entities_servers::guild;
use entities_support::{guild_network as network, guild_network_member as joined};

const PRIMARY: &str = "PRIMARY";
/// The name kept for a network founded without one.
const USUAL_NAME: &str = "Réseau multi-serveurs";
const LONGEST_NAME: usize = 80;

/// The line of a network, as the bot's own answer writes it.
fn network_as_json(network: &network::Model) -> Value {
    json!({
        "id": network.id,
        "name": network.name,
        "ownerUserId": network.owner_user_id,
        "planKey": network.plan_key,
        "maxGuilds": network.max_guilds,
        "billingStatus": network.billing_status,
        "stripeSubscriptionId": network.stripe_subscription_id,
        "notes": network.notes,
        "createdAt": iso_date(&network.created_at),
        "updatedAt": iso_date(&network.updated_at),
    })
}

/// A body that isn't JSON counts as an empty one, as in the bot.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    body: Bytes,
) -> Result<Response, Failure> {
    // The network sits under the billing but is a setting: who pays has no say.
    if !member.access.can_manage_settings() {
        let why = t("api.network_admins_only");
        return Ok((StatusCode::FORBIDDEN, why).into_response());
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or_default();
    let name = Some(cut_text(text(body.get("name")), LONGEST_NAME))
        .filter(|name| !name.is_empty())
        .unwrap_or(USUAL_NAME);
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let user_id = member.session.user_id.as_str();

    let already = joined::Entity::find()
        .filter(joined::Column::GuildId.eq(guild_id))
        .one(db)
        .await?;
    if let Some(already) = already {
        // A server that joined shares the network's data without changing it.
        if already.role != PRIMARY {
            let why = t("api.network_primary_only");
            return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
        }
        let renamed = network::ActiveModel {
            id: Set(already.network_id),
            name: Set(name.to_string()),
            ..Default::default()
        }
        .update(db)
        .await?;
        return Ok(Json(json!({ "network": network_as_json(&renamed) })).into_response());
    }

    let server = guild::Entity::find_by_id(guild_id).one(db).await?;
    if server.is_none_or(|server| plan_of(&server) == FREE) {
        let why = t("api.network_needs_plan");
        return Err(Failure::refused(StatusCode::PAYMENT_REQUIRED, &why));
    }
    let transaction = db.begin().await?;
    let founded = network::ActiveModel {
        name: Set(name.to_string()),
        owner_user_id: Set(user_id.to_string()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    joined::ActiveModel {
        network_id: Set(founded.id.clone()),
        guild_id: Set(guild_id.to_string()),
        role: Set(PRIMARY.to_string()),
        added_by_id: Set(user_id.to_string()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    let answer = json!({ "network": network_as_json(&founded) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}
