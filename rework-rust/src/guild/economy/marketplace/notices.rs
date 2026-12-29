//! What the market writes in private to the members it concerns, once all is done: what
//! was given back stays so, whether Discord takes the message or not.
use runique::prelude::*;
use runique::{translation::Lang, utils::aliases::ADb};

use crate::in_words_of_bot;
use base_discord::{
    requests::messages::{self, Message},
    server_content::server,
};
use base_writing::sent_values::cut_text;
use entities_games::{economy_config, rpg_item, rpg_profile};
use entities_settings::marketplace_listing::Model;
use guild_core::language;

/// Discord refuses a longer message.
const LONGEST: usize = 2_000;

pub(crate) enum News {
    /// To the bidder, whose coins are back.
    BidLost,
    /// To the seller, with why.
    Removed(Option<String>),
}

pub(crate) struct Notice {
    pub listing: Model,
    /// The name of an item that is gone, which can't be read any more.
    pub item_name: Option<String>,
    pub news: News,
}

/// What every message of the server shares.
struct Market {
    data_id: String,
    lang: Lang,
    server: String,
    emoji: String,
}

/// Tells them, without having the answer wait.
pub(crate) fn tell(db: &ADb, guild_id: &str, data_id: &str, notices: Vec<Notice>) {
    if notices.is_empty() {
        return;
    }
    let (db, guild_id, data_id) = (db.clone(), guild_id.to_string(), data_id.to_string());
    tokio::spawn(async move {
        let market = match Market::of(&db, &guild_id, data_id).await {
            Ok(Some(market)) => market,
            Ok(None) => return,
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
    /// `None` when the server wants no private message.
    async fn of(db: &ADb, guild_id: &str, data_id: String) -> Result<Option<Self>, DbErr> {
        let settings = economy_config::Entity::find_by_id(data_id.as_str())
            .select_only()
            .columns([
                economy_config::Column::MarketDmEnabled,
                economy_config::Column::CurrencyEmoji,
            ])
            .into_tuple::<(bool, String)>()
            .one(db)
            .await?;
        let (is_on, emoji) = settings.unwrap_or((true, String::new()));
        if !is_on {
            return Ok(None);
        }
        let known = server::server(guild_id).await.ok();
        let known = known.as_deref().and_then(Option::as_ref);
        Ok(Some(Self {
            lang: language::spoken_on(db, guild_id).await,
            server: known.map_or(guild_id, |server| &server.name).to_string(),
            data_id,
            emoji,
        }))
    }

    async fn tell(&self, db: &ADb, notice: Notice) -> Result<(), DbErr> {
        let listing = &notice.listing;
        let user_id = match &notice.news {
            News::BidLost => listing.bidder_id.as_deref().unwrap_or_default(),
            News::Removed(_) => listing.seller_id.as_str(),
        };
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
        let item = shown_item(db, listing, notice.item_name).await?;
        let text = match &notice.news {
            News::BidLost => {
                let amount = listing.current_bid.unwrap_or(0).to_string();
                let values = [
                    ("item", item.as_str()),
                    ("amount", amount.as_str()),
                    ("emoji", self.emoji.as_str()),
                ];
                self.say("mkt_dm_bid_lost", &values)
            }
            News::Removed(Some(reason)) => {
                let values = [("item", item.as_str()), ("reason", reason.as_str())];
                self.say("mkt_dm_removed_reason", &values)
            }
            News::Removed(None) => self.say("mkt_dm_removed", &[("item", &item)]),
        };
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
            tracing::debug!(%refusal, listing = %listing.id, "membre du marché non prévenu");
        }
        Ok(())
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
