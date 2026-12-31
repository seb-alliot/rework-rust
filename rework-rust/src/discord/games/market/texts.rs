//! What several screens of the market write the same way.
use runique::{
    prelude::{serde_json::Value, *},
    tokio::task::JoinSet,
};

use base_discord::server_content::server;
use discord_game_screens::{GameText, Seat};
use discord_rpg::bag_screens::item_texts::{enchantment_names, named};
use entities_games::{rpg_item::Model as Item, rpg_profile as player};
use entities_settings::marketplace_listing::{ListingType, Model as Listing};
use guild_progression::players::Playing;

/// Discord takes no longer title nor label in a form.
const LONGEST_LABEL: usize = 45;

/// `⚔️ Épée **+2**`.
pub fn piece_name(item: Option<&Item>, upgrade: i32) -> String {
    item.map_or_else(
        || "📦 ?".to_string(),
        |item| named(item, upgrade, |level| format!(" **+{level}**")),
    )
}

/// Several enchantments on one line, empty without any.
pub fn enchantments(written: &[Value]) -> String {
    enchantment_names(written, " · ")
}

/// `<t:…:R>`: how long ago, or in how long.
pub fn relative(date: NaiveDateTime) -> String {
    format!("<t:{}:R>", date.and_utc().timestamp())
}

/// The lines that say something.
pub fn lines(mut written: Vec<String>) -> String {
    written.retain(|line| !line.is_empty());
    written.join("\n")
}

/// The shown name of the sellers, their mention for one who can't be found.
pub async fn seller_names(seat: &Seat<'_>, user_ids: HashSet<&str>) -> HashMap<String, String> {
    let mut asked = JoinSet::new();
    for user_id in user_ids {
        let (guild_id, user_id) = (seat.guild_id().to_string(), user_id.to_string());
        asked.spawn(async move {
            let member = server::member(&guild_id, &user_id).await.ok();
            let member = member.as_deref().and_then(Option::as_ref);
            let name = member.map(|member| member.shown_name().to_string());
            let name = name.unwrap_or_else(|| format!("<@{user_id}>"));
            (user_id, name)
        });
    }
    asked.join_all().await.into_iter().collect()
}

/// What the player has, and whether they take the private messages of the market; `None`
/// for who never played.
pub async fn purse(seat: &Seat<'_>) -> Result<Option<(i32, bool)>, DbErr> {
    search!(player::Entity => GuildId eq seat.data_id(), UserId eq seat.user_id())
        .into_select()
        .select_only()
        .columns([player::Column::Balance, player::Column::MarketDmEnabled])
        .into_tuple()
        .one(seat.db())
        .await
}

pub trait MarketTexts {
    /// A text and what it holds, written for it.
    fn said_values<const N: usize>(&self, text: &str, values: [(&str, String); N]) -> String;

    /// A text that holds an amount, called `name` in it, in the coins of the server.
    fn said_coins(&self, text: &str, name: &str, amount: i32) -> String;

    /// For the title or a label of a form.
    fn said_label(&self, text: &str, values: &[(&str, &str)]) -> String;

    /// The price asked, or the bid under way.
    fn price_of(&self, listing: &Listing) -> String;
}

impl MarketTexts for Seat<'_> {
    fn said_values<const N: usize>(&self, text: &str, values: [(&str, String); N]) -> String {
        let values = values.each_ref().map(|(name, said)| (*name, said.as_str()));
        self.said_with(text, &values)
    }

    fn said_coins(&self, text: &str, name: &str, amount: i32) -> String {
        let emoji = self.settings().currency_emoji.as_str();
        self.said_with(text, &[(name, &amount.to_string()), ("emoji", emoji)])
    }

    fn said_label(&self, text: &str, values: &[(&str, &str)]) -> String {
        self.said_with(text, values).shortened(LONGEST_LABEL)
    }

    fn price_of(&self, listing: &Listing) -> String {
        let price = listing.price;
        if listing.kind == ListingType::Auction {
            return match listing.current_bid.filter(|bid| *bid > 0) {
                Some(bid) => self.said_coins("mkt_price_auction_bid", "bid", bid),
                None => self.said_coins("mkt_price_auction_start", "price", price),
            };
        }
        if listing.quantity <= 1 {
            return self.said_coins("mkt_price_fixed", "price", price);
        }
        let each = (f64::from(price) / f64::from(listing.quantity)).round();
        let values = [
            ("price", price.to_string()),
            ("unit", each.to_string()),
            ("emoji", self.settings().currency_emoji.clone()),
        ];
        self.said_values("mkt_price_fixed_lot", values)
    }
}
