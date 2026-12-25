//! `PUT /api/shop-admin/{guild_id}/settings`: whether the shop is open,
//! where its orders go, and the look of its page on the web.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use crate::formulaires::ShopSettings;
use base::common::{
    database::db::now,
    web::{request::JsonBody, response::Failure},
    writing::format::iso_date,
};
use entities_games::{
    shop_settings as settings,
    shop_settings::{ActiveModel, Entity},
};
use guild_core::access::Own;

pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let changes = ActiveModel {
        guild_id: Set(data_id.clone()),
        ..ShopSettings::read(&body)
    };

    // The line is written the first time the settings are saved. Two requests
    // may write it at once: the second one changes nothing.
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    let saved = changes.update(db).await?;
    Ok(Json(json!({ "settings": settings_as_json(&saved) })).into_response())
}

pub(super) fn settings_as_json(settings: &settings::Model) -> Value {
    json!({
        "guildId": settings.guild_id,
        "enabled": settings.enabled,
        "approvalChannelId": settings.approval_channel_id,
        "logChannelId": settings.log_channel_id,
        "graceDays": settings.grace_days,
        "webShopEnabled": settings.web_shop_enabled,
        "webShopTitle": settings.web_shop_title,
        "webShopDescription": settings.web_shop_description,
        "webShopAccentColor": settings.web_shop_accent_color,
        "webShopBannerUrl": settings.web_shop_banner_url,
        "webShopCustomCss": settings.web_shop_custom_css,
        "createdAt": iso_date(&settings.created_at),
        "updatedAt": iso_date(&settings.updated_at),
    })
}
