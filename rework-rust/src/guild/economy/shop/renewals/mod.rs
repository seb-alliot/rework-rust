//! What comes due in the shop: the subscriptions to charge, and the roles bought for a
//! time (`shopService.ts`, `processShopRenewals`).
mod expired_roles;
pub mod homes;
mod subscriptions;

use runique::prelude::*;

use super::{ECONOMY, is_open, orders::told::WritesToMembers};
use crate::in_words_of_bot;
use base_bot::told::after_write::tell_site;
use base_database::db::now;
use base_discord::{DiscordError, members::roles, rights::reach::home_of_role};
use base_web::response::Failure;
use entities_games::{
    economy_config,
    shop_role_grant::{self as grant, Model as Grant},
    shop_settings,
    shop_subscription::{self as subscription, Model as Subscription, ShopSubscriptionStatus},
};
use guild_core::{language::spoken_on, network::data_server_of};
use guild_progression::{game_settings, is_running};
use homes::homes_of;

pub(super) use subscriptions::RENEWAL;
pub use subscriptions::set_ending;

const USUAL_GRACE_DAYS: i32 = 3;

/// The servers under which something is due.
pub async fn servers_due(db: &ADb) -> Result<HashSet<String>, DbErr> {
    let now = now();
    let charged = search!(subscription::Entity =>
        Status ne ShopSubscriptionStatus::Ended, NextChargeAt lte now)
    .into_select()
    .select_only()
    .column(subscription::Column::GuildId)
    .distinct()
    .into_tuple::<String>()
    .all(db);
    let expired = search!(grant::Entity => RemovedAt isnull, ExpiresAt lte now)
        .into_select()
        .select_only()
        .column(grant::Column::GuildId)
        .distinct()
        .into_tuple::<String>()
        .all(db);
    let (charged, expired) = tokio::try_join!(charged, expired)?;
    Ok(charged.into_iter().chain(expired).collect())
}

/// Charges and ends what is due under `guild_id`. What fails is logged, and tried again
/// the next time.
pub async fn settle(engine: &AEngine, guild_id: &str) -> Result<(), DbErr> {
    let db = &engine.db;
    let shop = ServerShop::of(engine, guild_id).await?;
    let now = now();
    let charged = search!(subscription::Entity =>
        GuildId eq guild_id, Status ne ShopSubscriptionStatus::Ended, NextChargeAt lte now,
        asc NextChargeAt)
    .all(db)
    .await?;
    for due in &charged {
        if let Err(error) = shop.renew(due).await {
            let subscription_id = due.id.as_str();
            tracing::warn!(
                ?error,
                guild_id,
                subscription_id,
                "échéance d'abonnement en échec"
            );
        }
    }
    let expired = search!(grant::Entity =>
        GuildId eq guild_id, RemovedAt isnull, ExpiresAt lte now, asc ExpiresAt)
    .all(db)
    .await?;
    for due in &expired {
        if let Err(error) = shop.expire(due).await {
            let grant_id = due.id.as_str();
            tracing::warn!(
                ?error,
                guild_id,
                grant_id,
                "rôle acheté pour un temps non repris"
            );
        }
    }
    Ok(())
}

/// The shop some rows were written under, and the servers that use it.
struct ServerShop<'a> {
    engine: &'a AEngine,
    currency: economy_config::Model,
    servers: Vec<String>,
    grace_days: i32,
    /// Nobody is charged while the shop or its module is off.
    is_open: bool,
}

/// What comes due for a member, whose role is on one server of the network.
struct Holder<'a> {
    guild_id: &'a str,
    user_id: &'a str,
    role_id: &'a str,
}

impl WritesToMembers for Holder<'_> {
    fn guild_id(&self) -> &str {
        self.guild_id
    }
}

impl<'a> ServerShop<'a> {
    async fn of(engine: &'a AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let db = &engine.db;
        let data_id = data_server_of(db, guild_id, shop_settings::Entity).await;
        let settings = shop_settings::Entity::find_by_id(data_id.as_str())
            .one(db)
            .await?;
        Ok(Self {
            engine,
            currency: game_settings::of_server(db, &data_id).await?,
            servers: homes_of(db, guild_id, &data_id).await?,
            is_open: is_open(settings.as_ref()) && is_running(db, &data_id, ECONOMY).await?,
            grace_days: settings.map_or(USUAL_GRACE_DAYS, |settings| settings.grace_days),
        })
    }

    /// Where the role is, or was: once gone, the first server speaks for it.
    async fn holder<'b>(
        &'b self,
        user_id: &'b str,
        role_id: &'b str,
    ) -> Result<Holder<'b>, DiscordError> {
        let home = home_of_role(&self.servers, role_id).await?;
        let first = self.servers.first().map_or("", String::as_str);
        Ok(Holder {
            guild_id: home.unwrap_or(first),
            user_id,
            role_id,
        })
    }

    /// Takes the role back. What Discord refuses for good is only logged; out of reach, it
    /// is asked again the next time.
    async fn take_role(&self, holder: &Holder<'_>, reason: &str) -> Result<(), DiscordError> {
        let Holder {
            guild_id,
            user_id,
            role_id,
        } = *holder;
        let lang = spoken_on(&self.engine.db, guild_id).await;
        let reason = in_words_of_bot(&lang, reason, &[]);
        match roles::take(guild_id, user_id, role_id, &reason).await {
            // The member or the role is gone.
            Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
            Err(error @ DiscordError::Refused(_)) => {
                tracing::warn!(%error, guild_id, user_id, role_id, "rôle de la boutique non retiré");
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// Writes to the member, and has the website show their purchases again.
    async fn tell(&self, holder: &Holder<'_>, title: &str, body: &str, values: &[(&str, &str)]) {
        let db = &self.engine.db;
        let lang = spoken_on(db, holder.guild_id).await;
        let title = in_words_of_bot(&lang, title, &[]);
        let body = in_words_of_bot(&lang, body, values);
        refresh_site(holder.guild_id, holder.user_id);
        holder.notify(db, holder.user_id, &title, &body).await;
    }
}

fn refresh_site(guild_id: &str, user_id: &str) {
    tell_site(guild_id, "module:shop");
    tell_site(guild_id, format!("user:{user_id}"));
}
