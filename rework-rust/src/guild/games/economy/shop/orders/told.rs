//! Who hears of an order: who paid, who receives the present, the staff that decides on
//! it, and the channel where the server keeps its sales.
use runique::prelude::*;

use crate::in_words_of_bot;
use base_discord::{
    requests::messages::{self, Embed, Message},
    server_content::channels::to_write_in,
};
use base_scheduling::background::run_in_background;
use base_web::custom_domain::dashboard_url;
use base_writing::{
    format::{grouped_number, iso_date},
    sent_values::cut_text,
};
use entities_games::{economy_config, shop_order::Model as Order, shop_settings};
use guild_core::language::spoken_on;
use member_notifications::{
    kinds::{SHOP, Severity},
    sending::{Notice, Ways, send_or_log},
};

const USUAL_CURRENCY: &str = "KotboCoins";
const BLURPLE: u32 = 0x58_65_F2;
const LONGEST_REASON: usize = 300;
const LONGEST_NOTE: usize = 500;
const LONGEST_NOTICE: usize = 2_000;

/// What happened to an order.
pub enum News {
    /// Paid, and delivered at once.
    Sold,
    /// Paid, and waiting for the staff.
    ToApprove,
    Approved,
    /// With the reason of the staff, empty without one.
    Refused(String),
}

/// Who hears what happened to `order`.
pub struct Told {
    pub guild_id: String,
    pub order: Order,
    pub news: News,
}

/// What writes to the members of a server in the name of its shop.
pub trait WritesToMembers: Sync {
    fn guild_id(&self) -> &str;

    fn notify(
        &self,
        db: &ADb,
        user_id: &str,
        title: &str,
        message: &str,
    ) -> impl Future<Output = ()> + Send {
        async move {
            let notice = Notice {
                guild_id: self.guild_id(),
                user_id,
                kind: &SHOP,
                title,
                message: cut_text(message, LONGEST_NOTICE),
                severity: Severity::Info,
                link: None,
                actor_id: None,
                data: None,
            };
            send_or_log(db, notice, Ways::default()).await;
        }
    }
}

impl WritesToMembers for Told {
    fn guild_id(&self) -> &str {
        &self.guild_id
    }
}

/// The currency of a server, for the prices of its shop.
pub trait Currency {
    /// `1 200 🪙 KotboCoins`: an amount as the bot writes it.
    fn amount(&self, coins: i32) -> String;
}

impl Currency for economy_config::Model {
    fn amount(&self, coins: i32) -> String {
        written(coins, &self.currency_emoji, &self.currency_name)
    }
}

fn written(coins: i32, emoji: &str, name: &str) -> String {
    let coins = grouped_number(i64::from(coins), "fr");
    let parts = [coins.as_str(), emoji, name];
    let shown: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    shown.join(" ")
}

impl Told {
    /// The answer doesn't wait for the messages.
    pub fn in_background(self, engine: &AEngine) {
        let engine = engine.clone();
        run_in_background("annonce d'une commande", async move {
            self.tell(&engine.db).await
        });
    }

    async fn tell(&self, db: &ADb) -> Result<(), DbErr> {
        let lang = spoken_on(db, &self.guild_id).await;
        let order = &self.order;
        let price = price_in_coins(db, &order.guild_id, order.price).await?;
        let words = |text: &str| {
            let buyer = format!("<@{}>", order.buyer_id);
            let recipient = format!("<@{}>", order.recipient_id);
            let values = [
                ("buyer", buyer.as_str()),
                ("recipient", recipient.as_str()),
                ("price", price.as_str()),
                // Last: what a name holds isn't read as a place to fill.
                ("name", order.offer_name.as_str()),
            ];
            in_words_of_bot(&lang, text, &values)
        };
        if let News::ToApprove = self.news {
            let mut lines = vec![words("shop_pending_body")];
            if order.recipient_id != order.buyer_id {
                lines.push(words("shop_log_gift"));
            }
            if let Some(note) = &order.note {
                let note = cut_text(note, LONGEST_NOTE).replace('\n', "\n> ");
                lines.push(format!("> {note}"));
            }
            let url = format!("{}/economy/boutique", dashboard_url().trim_end_matches('/'));
            let link = [("url", url.as_str())];
            lines.push(in_words_of_bot(&lang, "shop_pending_link", &link));
            let embed = Embed {
                title: words("shop_pending_title"),
                description: Some(lines.join("\n")),
                color: BLURPLE,
                ..Embed::default()
            };
            let asked_in = |settings: shop_settings::Model| settings.approval_channel_id;
            return self.post(db, asked_in, embed).await;
        }
        if let News::Refused(reason) = &self.news {
            let mut message = words("shop_notify_refused_body");
            if !reason.is_empty() {
                let reason = cut_text(reason, LONGEST_REASON);
                message.push_str(&format!("\n> {reason}"));
            }
            let title = words("shop_notify_refused_title");
            self.notify(db, &order.buyer_id, &title, &message).await;
            return Ok(());
        }

        if let News::Approved = self.news {
            let (title, message) = (
                words("shop_notify_approved_title"),
                words("shop_notify_approved_body"),
            );
            self.notify(db, &order.buyer_id, &title, &message).await;
        }
        let is_present = order.recipient_id != order.buyer_id;
        if is_present {
            let (title, message) = (
                words("shop_notify_gift_title"),
                words("shop_notify_gift_body"),
            );
            self.notify(db, &order.recipient_id, &title, &message).await;
        }
        let mut sale = words("shop_log_body");
        if is_present {
            sale.push('\n');
            sale.push_str(&words("shop_log_gift"));
        }
        let embed = Embed {
            title: words("shop_log_title"),
            description: Some(sale),
            color: BLURPLE,
            timestamp: iso_date(&order.created_at),
            ..Embed::default()
        };
        let kept_in = |settings: shop_settings::Model| settings.log_channel_id;
        self.post(db, kept_in, embed).await
    }

    /// Posts in the channel the server chose for it, if any, without notifying anyone.
    async fn post(
        &self,
        db: &ADb,
        chosen: fn(shop_settings::Model) -> Option<String>,
        embed: Embed,
    ) -> Result<(), DbErr> {
        let (guild_id, data_id) = (&self.guild_id, &self.order.guild_id);
        let settings = shop_settings::Entity::find_by_id(data_id.as_str())
            .one(db)
            .await?;
        let Some(channel_id) = settings.and_then(chosen) else {
            return Ok(());
        };
        let message = Message::embed(embed);
        let posted = async {
            // The settings of a network are those of its main server.
            let is_open = to_write_in(guild_id, &channel_id).await?.is_some()
                || (data_id != guild_id && to_write_in(data_id, &channel_id).await?.is_some());
            if is_open {
                messages::post(&channel_id, &message).await?;
            }
            Ok::<_, base_discord::DiscordError>(())
        };
        if let Err(error) = posted.await {
            tracing::warn!(%error, %guild_id, channel_id, "commande de la boutique non publiée dans son salon");
        }
        Ok(())
    }
}

async fn price_in_coins(db: &ADb, data_id: &str, price: i32) -> Result<String, DbErr> {
    let set = economy_config::Entity::find_by_id(data_id).one(db).await?;
    Ok(set.map_or_else(
        || written(price, "", USUAL_CURRENCY),
        |currency| currency.amount(price),
    ))
}
