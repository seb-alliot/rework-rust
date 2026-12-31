//! The roles bought for a time, once it is over.
use runique::prelude::*;

use super::{Failure, Grant, ServerShop, ShopSubscriptionStatus, grant, subscription};
use crate::in_words_of_bot;
use base_database::db::now;
use base_discord::{members::roles, server_content::server};
use guild_core::language::spoken_on;

impl ServerShop<'_> {
    pub(super) async fn expire(&self, due: &Grant) -> Result<(), Failure> {
        let db = &self.engine.db;
        let (user_id, role_id) = (due.user_id.as_str(), due.role_id.as_str());
        let holder = self.holder(user_id, role_id).await?;
        let server = server::server(holder.guild_id).await?;
        let role = (*server).as_ref().and_then(|server| {
            let mut roles = server.roles.iter();
            roles.find(|role| role.id == role_id)
        });
        let role_name = role.map_or(role_id, |role| role.name.as_str());
        // The same role may come from a running subscription too: it then stays.
        let subscribed = search!(subscription::Entity =>
            GuildId in (self.servers), UserId eq user_id, RoleId eq role_id,
            Status ne ShopSubscriptionStatus::Ended)
        .count(db)
        .await?;
        if subscribed == 0 {
            self.take_role(&holder, "x9_shop_reason_duration_over")
                .await?;
        }
        let ended = grant::Entity::update_many()
            .set(grant::ActiveModel {
                removed_at: Set(Some(now())),
                ..Default::default()
            })
            .filter(grant::Column::Id.eq(due.id.as_str()))
            .filter(grant::Column::RemovedAt.is_null())
            .filter(grant::Column::ExpiresAt.eq(due.expires_at))
            .exec(db)
            .await?;
        if ended.rows_affected == 0 {
            // Bought again meanwhile: it lasts longer, and is given back.
            if subscribed == 0 {
                let lang = spoken_on(db, holder.guild_id).await;
                let reason = in_words_of_bot(&lang, "x9_shop_reason_offer", &[("name", role_name)]);
                roles::give(holder.guild_id, user_id, role_id, &reason).await?;
            }
            return Ok(());
        }

        let (title, body) = (
            "shop_notify_role_expired_title",
            "shop_notify_role_expired_body",
        );
        self.tell(&holder, title, body, &[("role", role_name)])
            .await;
        Ok(())
    }
}
