//! `/widget`: the card a member of the staff pins to their Discord profile.
//! Reading who has one, and renewing one's own token. Pushing the card to
//! Discord stays with the bot.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::now,
        security::crypto::{hex, random_bytes},
        web::response::Failure,
        writing::format::iso_date,
    },
};
use entities_settings::widget_subscription::{ActiveModel, Column, Entity, Model};
use guild_core::access::{InGuild, Own};

/// `wgt_` and 24 random bytes in hexadecimal.
fn new_token() -> Result<String, Failure> {
    let random = random_bytes::<24>().ok_or_else(|| {
        let why = t("api.widget_token_unavailable");
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
    })?;
    Ok(format!("wgt_{}", hex(&random)))
}

/// A subscription without its token: the token is a secret of its owner.
fn subscription_as_json(subscription: &Model) -> Value {
    json!({
        "id": subscription.id,
        "guildId": subscription.guild_id,
        "userId": subscription.user_id,
        "enabled": subscription.enabled,
        "createdAt": iso_date(&subscription.created_at),
        "updatedAt": iso_date(&subscription.updated_at),
    })
}

/// Writes a new token on the subscription `id`.
async fn renew(db: &ADb, id: &str) -> Result<String, Failure> {
    let token = new_token()?;
    Entity::update_many()
        .set(ActiveModel {
            token: Set(Some(token.clone())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(token)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionsAnswer {
    pub subscriptions: Vec<Value>,
    pub my_subscription: Value,
}

/// `GET /widget`: the subscriptions of the server, the latest first, and the
/// reader's own with its token. One made before tokens existed gets its
/// token now.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let subscriptions = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(Column::CreatedAt)
        .all(db)
        .await?;

    let mine = subscriptions
        .iter()
        .find(|subscription| subscription.user_id == member.session.user_id);
    let mine = match mine {
        Some(mine) => {
            let token = match &mine.token {
                Some(token) => token.clone(),
                None => renew(db, &mine.id).await?,
            };
            let mut mine = subscription_as_json(mine);
            mine["token"] = token.into();
            mine
        }
        None => Value::Null,
    };
    let subscriptions: Vec<_> = subscriptions.iter().map(subscription_as_json).collect();
    Ok(Json(SubscriptionsAnswer {
        subscriptions,
        my_subscription: mine,
    })
    .into_response())
}

#[derive(Serialize)]
pub struct SuccessAnswer {
    pub success: bool,
    pub token: String,
}

/// `POST /widget/rotate-token`: the former token stops working at once.
pub async fn renew_token(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let Some(id) = Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::UserId.eq(member.session.user_id.as_str()))
        .into_tuple::<String>()
        .one(db)
        .await?
    else {
        let why = t("api.widget_not_subscribed");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let token = renew(db, &id).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(SuccessAnswer {
        success: true,
        token,
    })
    .into_response())
}
