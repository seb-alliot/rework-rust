//! The modules picked in the plan. None is ever turned off: the staff didn't ask for that.
use runique::{prelude::*, translation::tf};

use super::Laying;
use crate::plan::PLAN;
use base_database::db::create_or_change;
use base_web::response::Failure;
use entities_channels::channel_health_config::{ActiveModel, Column, Entity};
use guild_automod::recommended;
use guild_core::modules::switch::prepare;

impl Laying<'_> {
    pub(super) async fn turn_modules_on(&mut self) -> Result<(), Failure> {
        for item in PLAN.iter() {
            let Some(module_id) = item.module_id.filter(|_| self.has(item.key)) else {
                continue;
            };
            // Two of them do nothing by the switch alone.
            match module_id {
                "automod" => {
                    let warning = recommended::arm(self.engine, self.guild_id()).await?;
                    let warning = warning.map(|why| tf("api.server_template_warn_automod", &[why]));
                    self.laid.warnings.extend(warning);
                }
                "channel_health" => self.watch_channels().await?,
                _ => {}
            }
            self.turn_on(module_id).await?;
        }
        Ok(())
    }

    /// The one its plan doesn't open yet is written on for the day it does.
    pub(super) async fn turn_on(&mut self, module_id: &'static str) -> Result<(), Failure> {
        let changed = prepare(self.engine, self.guild_id(), module_id).await?;
        if changed.prepared_only {
            self.laid.prepared_modules.push(module_id);
        } else {
            self.laid.modules.push(module_id);
        }
        Ok(())
    }

    /// Without a channel to tell it in, what they need would be worked out for nobody.
    async fn watch_channels(&self) -> Result<(), Failure> {
        let db = &self.engine.db;
        let row = ActiveModel {
            guild_id: Set(self.guild_id().to_string()),
            enabled: Set(true),
            ..Default::default()
        };
        create_or_change(db, row, &[Column::GuildId]).await?;
        if let Some(channel_id) = &self.settings.log_channel_id {
            Entity::update_many()
                .col_expr(Column::AlertChannelId, Expr::value(channel_id.as_str()))
                .filter(Column::GuildId.eq(self.guild_id()))
                .filter(Column::AlertChannelId.is_null())
                .exec(db)
                .await?;
        }
        Ok(())
    }
}
