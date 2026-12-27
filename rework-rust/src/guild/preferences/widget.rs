//! `/widget`: the card a member of the staff pins to their Discord profile.
//! Reading who has one, and renewing one's own token. Pushing the card to
//! Discord stays with the bot.
use std::borrow::Cow;

use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_security::crypto::{hex, random_bytes};
use base_web::response::Failure;
use base_writing::format::IsoDate;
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
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSubscription<'a> {
    id: &'a str,
    guild_id: &'a str,
    user_id: &'a str,
    enabled: bool,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownSubscription<'a> {
    fn from(subscription: &'a Model) -> Self {
        Self {
            id: &subscription.id,
            guild_id: &subscription.guild_id,
            user_id: &subscription.user_id,
            enabled: subscription.enabled,
            created_at: IsoDate(subscription.created_at),
            updated_at: IsoDate(subscription.updated_at),
        }
    }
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
pub struct SubscriptionsAnswer<'a> {
    pub subscriptions: Vec<ShownSubscription<'a>>,
    pub my_subscription: Option<OwnSubscription<'a>>,
}

#[derive(Serialize)]
pub struct OwnSubscription<'a> {
    #[serde(flatten)]
    subscription: ShownSubscription<'a>,
    token: Cow<'a, str>,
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
                Some(token) => Cow::Borrowed(token.as_str()),
                None => Cow::Owned(renew(db, &mine.id).await?),
            };
            let subscription = mine.into();
            Some(OwnSubscription {
                subscription,
                token,
            })
        }
        None => None,
    };
    let subscriptions = subscriptions.iter().map(ShownSubscription::from).collect();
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
