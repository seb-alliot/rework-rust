//! `PUT /api/shop-admin/{guild_id}/settings`: whether the shop is open,
//! where its orders go, and the look of its page on the web.
use runique::prelude::Serialize;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::enter;
use crate::{answer_of, formulaires::ShopSettings};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use entities_games::shop_settings::{ActiveModel, Entity, Model};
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
    let transaction = db.begin().await?;
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(&transaction)
    .await?;
    let saved = changes.update(&transaction).await?;
    transaction.commit().await?;
    Ok(answer_of("settings", ShownShopSettings::of(&saved)))
}

/// The settings of a shop. One nobody has set up yet has no dates.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownShopSettings<'a> {
    pub guild_id: &'a str,
    pub enabled: bool,
    pub approval_channel_id: Option<&'a str>,
    pub log_channel_id: Option<&'a str>,
    pub grace_days: i32,
    pub web_shop_enabled: bool,
    pub web_shop_title: Option<&'a str>,
    pub web_shop_description: Option<&'a str>,
    pub web_shop_accent_color: Option<&'a str>,
    pub web_shop_banner_url: Option<&'a str>,
    pub web_shop_custom_css: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

impl<'a> ShownShopSettings<'a> {
    pub(super) fn of(settings: &'a Model) -> Self {
        Self {
            guild_id: &settings.guild_id,
            enabled: settings.enabled,
            approval_channel_id: settings.approval_channel_id.as_deref(),
            log_channel_id: settings.log_channel_id.as_deref(),
            grace_days: settings.grace_days,
            web_shop_enabled: settings.web_shop_enabled,
            web_shop_title: settings.web_shop_title.as_deref(),
            web_shop_description: settings.web_shop_description.as_deref(),
            web_shop_accent_color: settings.web_shop_accent_color.as_deref(),
            web_shop_banner_url: settings.web_shop_banner_url.as_deref(),
            web_shop_custom_css: settings.web_shop_custom_css.as_deref(),
            created_at: Some(iso_date(&settings.created_at)),
            updated_at: Some(iso_date(&settings.updated_at)),
        }
    }

    /// Those of a shop nobody has set up yet.
    pub(super) fn usual(data_id: &'a str) -> Self {
        Self {
            guild_id: data_id,
            enabled: true,
            approval_channel_id: None,
            log_channel_id: None,
            grace_days: 3,
            web_shop_enabled: false,
            web_shop_title: None,
            web_shop_description: None,
            web_shop_accent_color: None,
            web_shop_banner_url: None,
            web_shop_custom_css: None,
            created_at: None,
            updated_at: None,
        }
    }
}
