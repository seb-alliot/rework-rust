//! The settings of the confessions, held by the row of the server.
use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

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

    /// [`Settings::read`], as a new server has them for one the database doesn't know.
    pub async fn read_or_usual(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        const USUAL_WAIT: i32 = 60;

        Ok(Self::read(db, guild_id).await?.unwrap_or(Self {
            channel_id: None,
            log_channel_id: None,
            cooldown_seconds: USUAL_WAIT,
            reply_cooldown_seconds: USUAL_WAIT,
            show_author: false,
            review_enabled: false,
        }))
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
