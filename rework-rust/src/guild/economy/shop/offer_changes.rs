//! `POST /api/shop-admin/{guild_id}/offers` and
//! `PATCH /api/shop-admin/{guild_id}/offers/{offer_id}`.
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::{MOST_OFFERS, enter, offers::OfferInPath, refused};
use crate::{formulaires::ShopOffer, rewards::reward_checks::items_of};
use base::{
    common::{
        database::{db::short_id, whole_row::whole_row},
        web::{request::JsonBody, response::Failure},
        writing::format::merged,
    },
    discord::{rights::bot_rights, server_content::server},
};
use entities_games::{
    rpg_item as item,
    shop_offer::{ActiveModel, Column, Entity, Model},
};
use guild_core::access::Own;

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
/// Refuses a role the bot can't give, and an item the server doesn't have.
async fn check(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    offer: &ActiveModel,
) -> Result<(), Failure> {
    if let Some(Some(role_id)) = offer.role_id.try_as_ref() {
        // Discord out of reach refuses nothing.
        let known = server::server(guild_id).await.ok();
        let known = known.as_deref().and_then(Option::as_ref);
        if let Some(known) = known {
            let role = known.roles.iter().find(|role| role.id == *role_id);
            let role = role.filter(|role| role.id != guild_id);
            let rights = bot_rights::on_server(guild_id).await;
            let can_give = role
                .zip(rights)
                .is_some_and(|(role, rights)| rights.is_over(role));
            if !can_give {
                return Err(refused(WRONG, "role_unmanageable"));
            }
        }
    }
    if let Some(Some(item_id)) = offer.item_id.try_as_ref() {
        let found = item::Entity::find_by_id(item_id.as_str())
            .filter(items_of(data_id))
            .count(db)
            .await?;
        if found == 0 {
            return Err(refused(WRONG, "item_missing"));
        }
    }
    Ok(())
}

/// `POST /offers`: the new offer goes last.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let offer = ShopOffer::read(&body).map_err(|code| refused(WRONG, code))?;
    check(db, &member.guild_id, &data_id, &offer).await?;
    let offers = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .count(db)
        .await?;
    if offers >= MOST_OFFERS as u64 {
        return Err(refused(StatusCode::CONFLICT, "too_many_offers"));
    }
    let offer = ActiveModel {
        // The buttons of the shop on Discord carry it.
        id: Set(short_id()),
        guild_id: Set(data_id),
        sort_order: Set(offers as i32),
        ..offer
    };
    let saved = offer.insert(db).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": saved.id }))).into_response())
}

/// `PATCH /offers/{offer_id}`: what isn't sent stays as it was.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(OfferInPath { offer_id }): Path<OfferInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let before: Option<Model> = Entity::find_by_id(offer_id.as_str())
        .filter(Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?;
    let Some(before) = before else {
        return Err(refused(StatusCode::NOT_FOUND, "offer_missing"));
    };
    let offer = ShopOffer::read(&merged([whole_row(&before), body]));
    let offer = offer.map_err(|code| refused(WRONG, code))?;
    check(db, &member.guild_id, &data_id, &offer).await?;
    let offer = ActiveModel {
        id: Unchanged(offer_id),
        ..offer
    };
    offer.update(db).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
