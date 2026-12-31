//! What the market writes in private to the members it concerns, once all is done: what
//! was given back stays so, whether Discord takes the message or not.
use runique::{aliases::ADb, prelude::*, translation::Lang};

use super::settings::MarketSettings;
use crate::in_words_of_bot;
use base_discord::{
    requests::messages::{self, Message},
    server_content::server,
};
use base_writing::sent_values::cut_text;
use entities_games::{economy_config, rpg_item, rpg_profile};
use entities_settings::marketplace_listing::{ListingType, Model};
use guild_core::language;

/// Discord refuses a longer message.
const LONGEST: usize = 2_000;

pub enum News {
    /// To the channel of the market.
    Listed,
    /// To the seller, and to the channel when it is a big one.
    Sold {
        buyer_id: String,
        price: i32,
        tax: i32,
    },
    /// To the bidder of the listing: somebody offered more.
    Outbid,
    /// To the bidder, whose coins are back.
    BidLost,
    /// To the bidder.
    Won,
    /// To the seller: nobody bought it.
    Expired,
    /// To the seller, with why.
    Removed(Option<String>),
}

pub struct Notice {
    pub listing: Model,
    /// The name of an item that is gone, which can't be read any more.
    pub item_name: Option<String>,
    pub news: News,
}

impl Notice {
    pub fn of(listing: Model, news: News) -> Self {
        Self {
            listing,
            item_name: None,
            news,
        }
    }
}

/// What every message of the server shares.
struct Market {
    guild_id: String,
    data_id: String,
    lang: Lang,
    server: String,
    emoji: String,
    /// `None` for a server that never opened its settings.
    rules: Option<MarketSettings>,
}

/// Tells them, without having what was done wait.
pub fn tell(db: &ADb, guild_id: &str, data_id: &str, notices: Vec<Notice>) {
    if notices.is_empty() {
        return;
    }
    let (db, guild_id, data_id) = (db.clone(), guild_id.to_string(), data_id.to_string());
    tokio::spawn(async move {
        let market = match Market::of(&db, &guild_id, data_id).await {
            Ok(market) => market,
            Err(error) => {
                tracing::warn!(%error, guild_id, "membres du marché non prévenus");
                return;
            }
        };
        for notice in notices {
            if let Err(error) = market.tell(&db, notice).await {
                tracing::warn!(%error, guild_id, "membre du marché non prévenu");
            }
        }
    });
}

impl Market {
    async fn of(db: &ADb, guild_id: &str, data_id: String) -> Result<Self, DbErr> {
        let settings = economy_config::Entity::find_by_id(data_id.as_str())
            .one(db)
            .await?;
        let emoji = settings
            .as_ref()
            .map(|settings| settings.currency_emoji.clone());
        let known = server::server(guild_id).await.ok();
        let known = known.as_deref().and_then(Option::as_ref);
        Ok(Self {
            lang: language::spoken_on(db, guild_id).await,
            server: known.map_or(guild_id, |server| &server.name).to_string(),
            guild_id: guild_id.to_string(),
            data_id,
            emoji: emoji.unwrap_or_default(),
            rules: settings.map(MarketSettings::from),
        })
    }

    async fn tell(&self, db: &ADb, notice: Notice) -> Result<(), DbErr> {
        let Notice {
            listing,
            item_name,
            news,
        } = notice;
        let item = shown_item(db, &listing, item_name).await?;
        let item = item.as_str();
        let seller = listing.seller_id.as_str();
        let bidder = listing.bidder_id.as_deref().unwrap_or_default();
        let bid = listing.current_bid.unwrap_or(0);
        match news {
            News::Listed => {
                self.announce_listing(&listing, item).await;
                Ok(())
            }
            News::Sold {
                buyer_id,
                price,
                tax,
            } => {
                let text = self.say_amount("mkt_dm_sold", item, price - tax);
                self.write_to(db, seller, text).await?;
                self.announce_big_sale(item, seller, &buyer_id, price).await;
                Ok(())
            }
            News::Outbid => {
                let text = self.say_amount("mkt_dm_outbid", item, bid);
                self.write_to(db, bidder, text).await
            }
            News::BidLost => {
                let text = self.say_amount("mkt_dm_bid_lost", item, bid);
                self.write_to(db, bidder, text).await
            }
            News::Won => {
                let text = self.say_amount("mkt_dm_won", item, bid);
                self.write_to(db, bidder, text).await
            }
            News::Expired => {
                let text = self.say("mkt_dm_expired", &[("item", item)]);
                self.write_to(db, seller, text).await
            }
            News::Removed(Some(reason)) => {
                let values = [("item", item), ("reason", reason.as_str())];
                let text = self.say("mkt_dm_removed_reason", &values);
                self.write_to(db, seller, text).await
            }
            News::Removed(None) => {
                let text = self.say("mkt_dm_removed", &[("item", item)]);
                self.write_to(db, seller, text).await
            }
        }
    }

    /// In private, unless the server or the member wants none.
    async fn write_to(&self, db: &ADb, user_id: &str, text: String) -> Result<(), DbErr> {
        if self
            .rules
            .as_ref()
            .is_some_and(|rules| !rules.market_dm_enabled)
        {
            return Ok(());
        }
        let accepts = search!(rpg_profile::Entity =>
            GuildId eq self.data_id.as_str(), UserId eq user_id)
        .into_select()
        .select_only()
        .column(rpg_profile::Column::MarketDmEnabled)
        .into_tuple::<bool>()
        .one(db)
        .await?;
        if accepts != Some(true) {
            return Ok(());
        }
        let from = [("server", self.server.as_str())];
        let footer = self.say("mkt_dm_footer", &from);
        let mut text = format!("{text}\n-# {footer}");
        if text.encode_utf16().count() > LONGEST {
            text = format!("{}...", cut_text(&text, LONGEST - 3));
        }
        let sent_from = self.say("y3_patch_sent_from", &from);
        // One who takes no private messages wanted it so.
        let told = messages::tell(user_id, Message::text(text), &sent_from).await;
        if let Err(refusal) = told {
            tracing::debug!(%refusal, guild_id = self.guild_id, "membre du marché non prévenu");
        }
        Ok(())
    }

    async fn announce_listing(&self, listing: &Model, item: &str) {
        let rules = self.rules.as_ref();
        if !rules.is_some_and(|rules| rules.market_announce_listings) {
            return;
        }
        let text = match listing.kind {
            ListingType::Auction => "mkt_announce_auction",
            ListingType::FixedPrice => "mkt_announce_listing",
        };
        let values = [
            ("item", item),
            ("price", &listing.price.to_string()),
            ("emoji", &self.emoji),
            ("seller", &format!("<@{}>", listing.seller_id)),
        ];
        self.announce(self.say(text, &values)).await;
    }

    async fn announce_big_sale(&self, item: &str, seller_id: &str, buyer_id: &str, price: i32) {
        let least = self.rules.as_ref().map(|rules| rules.market_big_sale_price);
        if !least.is_some_and(|least| least > 0 && price >= least) {
            return;
        }
        let values = [
            ("item", item),
            ("price", &price.to_string()),
            ("emoji", &self.emoji),
            ("seller", &format!("<@{seller_id}>")),
            ("buyer", &format!("<@{buyer_id}>")),
        ];
        self.announce(self.say("mkt_announce_big_sale", &values))
            .await;
    }

    /// In the channel of the market, when the server chose one.
    async fn announce(&self, text: String) {
        let rules = self.rules.as_ref();
        let channel = rules.and_then(|rules| rules.market_announce_channel_id.as_deref());
        let Some(channel_id) = channel else {
            return;
        };
        if let Err(error) = messages::post(channel_id, &Message::text(text)).await {
            tracing::warn!(%error, guild_id = self.guild_id, "annonce du marché non publiée");
        }
    }

    fn say_amount(&self, text: &str, item: &str, amount: i32) -> String {
        let values = [
            ("item", item),
            ("amount", &amount.to_string()),
            ("emoji", &self.emoji),
        ];
        self.say(text, &values)
    }

    fn say(&self, text: &str, values: &[(&str, &str)]) -> String {
        in_words_of_bot(&self.lang, text, values)
    }
}

/// `**⚔️ Sword +2** ×1`.
async fn shown_item(db: &ADb, listing: &Model, gone: Option<String>) -> Result<String, DbErr> {
    let name = match gone {
        Some(name) => name,
        None => {
            let known = rpg_item::Entity::find_by_id(listing.item_id.as_str())
                .select_only()
                .columns([rpg_item::Column::Emoji, rpg_item::Column::Name])
                .into_tuple::<(String, String)>()
                .one(db)
                .await?;
            match known {
                Some((emoji, name)) => format!("{emoji} {name}"),
                None => listing.item_id.clone(),
            }
        }
    };
    let forged = match listing.upgrade {
        0 => String::new(),
        upgrade => format!(" +{upgrade}"),
    };
    Ok(format!("**{name}{forged}** ×{}", listing.quantity))
}
