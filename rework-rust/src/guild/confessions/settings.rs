//! The settings of the confessions, held by the row of the server.
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use entities_servers::guild;

/// As the page and the bot name them, and in the columns the older games gave them.
#[derive(Clone, PartialEq, Serialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
pub struct Settings {
    #[sea_orm(from_col = "fun_confession_channel_id")]
    pub channel_id: Option<String>,
    #[sea_orm(from_col = "fun_confession_log_channel_id")]
    pub log_channel_id: Option<String>,
    #[sea_orm(from_col = "fun_confession_cooldown_seconds")]
    pub cooldown_seconds: i32,
    #[sea_orm(from_col = "confession_reply_cooldown_seconds")]
    pub reply_cooldown_seconds: i32,
    #[sea_orm(from_col = "confession_show_author")]
    pub show_author: bool,
    #[sea_orm(from_col = "confession_review_enabled")]
    pub review_enabled: bool,
}

impl Settings {
    /// Reads them; `None` for a server the database doesn't know.
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }

    /// The columns they are written in.
    pub fn columns(&self) -> guild::ActiveModel {
        guild::ActiveModel {
            fun_confession_channel_id: Set(self.channel_id.clone()),
            fun_confession_log_channel_id: Set(self.log_channel_id.clone()),
            fun_confession_cooldown_seconds: Set(self.cooldown_seconds),
            confession_reply_cooldown_seconds: Set(self.reply_cooldown_seconds),
            confession_show_author: Set(self.show_author),
            confession_review_enabled: Set(self.review_enabled),
            ..Default::default()
        }
    }
}
