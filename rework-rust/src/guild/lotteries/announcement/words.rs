//! How the messages of a lottery call its offers and its prizes, in the language of the
//! server.
use runique::prelude::*;
use runique::sea_orm::Condition;
use runique::translation::Lang;

use crate::stored::{self, Offer, Prize, Terms};
use base_writing::format::grouped_number;
use entities_games::{economy_config, lottery_winner as winner, rpg_item as item};
use guild_core::network::data_server_of;

const USUAL_CURRENCY: &str = "KotboCoins";

pub(crate) struct Words {
    pub lang: Lang,
    /// The items named, by identifier; one removed since isn't there.
    items: HashMap<String, String>,
    currency: String,
}

/// What `offers` and `prizes` name of the items of the game.
fn item_ids<'a>(offers: &[Offer<'a>], prizes: &[Prize<'a>]) -> HashSet<&'a str> {
    let asked = offers.iter().filter_map(|offer| match offer.terms {
        Terms::Item { item_id, .. } => Some(item_id),
        _ => None,
    });
    let given = prizes.iter().filter_map(|prize| match prize {
        Prize::Item { item_id, .. } => Some(*item_id),
        _ => None,
    });
    asked.chain(given).collect()
}

async fn item_names(
    db: &ADb,
    data_id: &str,
    ids: HashSet<&str>,
) -> Result<HashMap<String, String>, DbErr> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let of_server = Condition::any()
        .add(item::Column::GuildId.is_null())
        .add(item::Column::GuildId.eq(data_id));
    let items: Vec<(String, String, String)> = item::Entity::find()
        .select_only()
        .columns([item::Column::Id, item::Column::Emoji, item::Column::Name])
        .filter(item::Column::Id.is_in(ids))
        .filter(of_server)
        .into_tuple()
        .all(db)
        .await?;
    let named = items
        .into_iter()
        .map(|(id, emoji, name)| (id, format!("{emoji} {name}").trim().to_string()));
    Ok(named.collect())
}

async fn currency(db: &ADb, data_id: &str) -> Result<String, DbErr> {
    let set: Option<(String, String)> = economy_config::Entity::find_by_id(data_id)
        .select_only()
        .columns([
            economy_config::Column::CurrencyEmoji,
            economy_config::Column::CurrencyName,
        ])
        .into_tuple()
        .one(db)
        .await?;
    Ok(set.map_or_else(
        || USUAL_CURRENCY.to_string(),
        |(emoji, name)| format!("{emoji} {name}").trim().to_string(),
    ))
}

impl Words {
    /// `guild_id`: the server the lottery is kept under.
    pub async fn read(
        db: &ADb,
        guild_id: &str,
        lang: Lang,
        offers: &[Offer<'_>],
        prizes: &[Prize<'_>],
    ) -> Result<Self, DbErr> {
        let data_id = data_server_of(db, guild_id, economy_config::Entity).await;
        let items = item_names(db, &data_id, item_ids(offers, prizes));
        let (items, currency) = tokio::try_join!(items, currency(db, &data_id))?;
        Ok(Self {
            lang,
            items,
            currency,
        })
    }

    /// The text `name` of the lotteries, each `{key}` replaced by its value. What members
    /// or the staff wrote comes last: it is never read for keys.
    pub fn say(&self, name: &str, values: &[(&str, &str)]) -> String {
        say(self.lang, name, values)
    }

    pub fn number(&self, number: i64) -> String {
        grouped_number(number, self.lang.code())
    }

    fn coins(&self, amount: i64) -> String {
        let amount = self.number(amount);
        let values = [
            ("amount", amount.as_str()),
            ("currency", self.currency.as_str()),
        ];
        self.say("lottery_cost_coins", &values)
    }

    fn item(&self, item_id: &str, quantity: i64) -> String {
        let name = self.items.get(item_id).map_or(item_id, String::as_str);
        let quantity = self.number(quantity);
        self.say(
            "lottery_cost_item",
            &[("quantity", &quantity), ("item", name)],
        )
    }

    pub fn prize(&self, prize: &Prize<'_>) -> String {
        match prize {
            Prize::Coins { coins } => self.coins(*coins),
            Prize::Item { item_id, quantity } => self.item(item_id, *quantity),
            Prize::Role { role_id } => format!("<@&{role_id}>"),
            Prize::Custom { label } => self.say("lottery_prize_custom", &[("label", label)]),
        }
    }

    /// What an offer costs; `None` when it is free.
    pub fn cost(&self, terms: &Terms<'_>) -> Option<String> {
        match terms {
            Terms::Free { .. } => None,
            Terms::Coins { coins, .. } => Some(self.coins(*coins)),
            Terms::Item {
                item_id, quantity, ..
            } => Some(self.item(item_id, *quantity)),
            Terms::Custom { label, .. } => Some((*label).to_string()),
        }
    }

    /// What an offer sells, and for what.
    pub fn offer(&self, terms: &Terms<'_>) -> String {
        let tickets = self.number(terms.tickets().into());
        let Some(cost) = self.cost(terms) else {
            return self.say("lottery_offer_free", &[("tickets", &tickets)]);
        };
        if terms.tickets() == 1 {
            return self.say("lottery_offer_one", &[("cost", &cost)]);
        }
        self.say(
            "lottery_offer_many",
            &[("tickets", &tickets), ("cost", &cost)],
        )
    }

    /// The prize of a winner; `None` when it can't be read.
    pub fn won_by(&self, winner: &winner::Model) -> Option<String> {
        Some(self.prize(&stored::prize(&winner.prize)?))
    }

    /// The line of a winner in the results.
    pub fn result(&self, winner: &winner::Model) -> String {
        let prize = self.won_by(winner);
        let values = [
            ("rank", winner.rank.to_string()),
            ("user", format!("<@{}>", winner.user_id)),
            ("prize", prize.unwrap_or_else(|| "?".to_string())),
        ];
        self.say(
            "lottery_results_line",
            &values.each_ref().map(|(key, value)| (*key, value.as_str())),
        )
    }
}

/// [`Words::say`], for what names neither an offer nor a prize.
pub(crate) fn say(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    let text = lang.get(&format!("bot.{name}")).into_owned();
    values.iter().fold(text, |text, (key, value)| {
        text.replace(&format!("{{{key}}}"), value)
    })
}
