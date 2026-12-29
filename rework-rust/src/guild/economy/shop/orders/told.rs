//! Who hears of a decision on an order: who paid, who receives the present,
//! and the channel where the server keeps its sales.
use runique::{prelude::*, utils::aliases::ADb};

use crate::in_words_of_bot;
use base_discord::{
    requests::messages::{self, Embed, Message},
    server_content::channels::to_write_in,
};
use base_scheduling::background::run_in_background;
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
const LONGEST_NOTICE: usize = 2_000;

/// What was decided on `order`.
pub(super) struct Told {
    pub guild_id: String,
    pub order: Order,
    /// Why it was refused, empty without a reason; `None` once delivered.
    pub reason: Option<String>,
}

impl Told {
    /// The answer doesn't wait for the messages.
    pub(super) fn in_background(self, engine: &AEngine) {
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
        if let Some(reason) = &self.reason {
            let mut message = words("shop_notify_refused_body");
            if !reason.is_empty() {
                let reason = cut_text(reason, LONGEST_REASON);
                message.push_str(&format!("\n> {reason}"));
            }
            let title = words("shop_notify_refused_title");
            self.notify(db, &order.buyer_id, &title, &message).await;
            return Ok(());
        }

        let (title, message) = (
            words("shop_notify_approved_title"),
            words("shop_notify_approved_body"),
        );
        self.notify(db, &order.buyer_id, &title, &message).await;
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
        self.keep_in_log(db, words("shop_log_title"), sale).await
    }

    async fn notify(&self, db: &ADb, user_id: &str, title: &str, message: &str) {
        let notice = Notice {
            guild_id: &self.guild_id,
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

    /// Posts the sale where the server keeps them, without notifying anyone.
    async fn keep_in_log(&self, db: &ADb, title: String, sale: String) -> Result<(), DbErr> {
        let (guild_id, data_id) = (&self.guild_id, &self.order.guild_id);
        let settings = shop_settings::Entity::find_by_id(data_id.as_str())
            .one(db)
            .await?;
        let Some(channel_id) = settings.and_then(|settings| settings.log_channel_id) else {
            return Ok(());
        };
        let message = Message::embed(Embed {
            title,
            description: Some(sale),
            color: BLURPLE,
            timestamp: iso_date(&self.order.created_at),
            ..Embed::default()
        });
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
            tracing::warn!(%error, %guild_id, channel_id, "vente non publiée dans son salon");
        }
        Ok(())
    }
}

/// `1 200 🪙 KotboCoins`: the price as the bot writes it.
async fn price_in_coins(db: &ADb, data_id: &str, price: i32) -> Result<String, DbErr> {
    let set = economy_config::Entity::find_by_id(data_id).one(db).await?;
    let (name, emoji) = set.map_or_else(
        || (USUAL_CURRENCY.to_string(), String::new()),
        |set| (set.currency_name, set.currency_emoji),
    );
    let price = grouped_number(i64::from(price), "fr");
    let parts = [price, emoji, name];
    let shown: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    Ok(shown.join(" "))
}
