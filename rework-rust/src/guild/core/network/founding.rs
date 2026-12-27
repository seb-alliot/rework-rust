//! `POST /api/dashboard/guilds/{guild_id}/billing/network`: founds the
//! network a server leads, or renames it. For the server's administrators.
//!
//! Reading the network shows names Discord gives, and a server joining or
//! leaving changes at once whose data the bot uses: those stay with the bot.
use runique::prelude::serde_json::Value;
use runique::{axum::body::Bytes, prelude::*, translation::t};
use sea_orm::TransactionTrait;

use crate::{
    access::Own,
    modules::plan::{FREE, opened_plan},
};
use base_database::db::read_column;
use base_web::response::Failure;
use base_writing::{
    format::IsoDate,
    sent_values::{cut_text, text},
};
use entities_servers::guild;
use entities_support::{guild_network as network, guild_network_member as joined};

const PRIMARY: &str = "PRIMARY";
/// The name kept for a network founded without one.
const USUAL_NAME: &str = "Réseau multi-serveurs";
const LONGEST_NAME: usize = 80;

/// The line of a network, as the bot's own answer writes it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Network {
    id: String,
    name: String,
    owner_user_id: String,
    plan_key: String,
    max_guilds: i32,
    billing_status: String,
    stripe_subscription_id: Option<String>,
    notes: Option<String>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

#[derive(Serialize)]
struct Saved {
    network: Network,
}

impl From<network::Model> for Saved {
    fn from(network: network::Model) -> Self {
        Self {
            network: Network {
                id: network.id,
                name: network.name,
                owner_user_id: network.owner_user_id,
                plan_key: network.plan_key,
                max_guilds: network.max_guilds,
                billing_status: network.billing_status,
                stripe_subscription_id: network.stripe_subscription_id,
                notes: network.notes,
                created_at: IsoDate(network.created_at),
                updated_at: IsoDate(network.updated_at),
            },
        }
    }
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

    let already: Option<(String, String)> = joined::Entity::find()
        .select_only()
        .columns([joined::Column::Role, joined::Column::NetworkId])
        .filter(joined::Column::GuildId.eq(guild_id))
        .into_tuple()
        .one(db)
        .await?;
    if let Some((role, network_id)) = already {
        // A server that joined shares the network's data without changing it.
        if role != PRIMARY {
            let why = t("api.network_primary_only");
            return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
        }
        let renamed = network::ActiveModel {
            id: Set(network_id),
            name: Set(name.to_string()),
            ..Default::default()
        }
        .update(db)
        .await?;
        return Ok(Json(Saved::from(renamed)).into_response());
    }

    let owner = (guild::Column::Id, guild_id);
    let plan = read_column::<guild::Entity, String>(db, guild::Column::Plan, owner).await?;
    if plan.is_none_or(|plan| opened_plan(&plan) == FREE) {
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
    Ok((StatusCode::CREATED, Json(Saved::from(founded))).into_response())
}
