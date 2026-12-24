//! The offers and the prizes of a lottery, in words.
use super::answer::{Answer, Item, Offer, Price, Prize};
use pages_core::dashboard::shared::{
    people::assignable_roles::AssignableRoles,
    writing::translated_texts::{number, text, text_with},
};

pub struct Labels<'a> {
    pub items: &'a [Item],
    /// `🪙 KotboCoins`.
    pub currency: String,
    pub roles: &'a AssignableRoles,
}

impl<'a> Labels<'a> {
    pub fn of(answer: &'a Answer, roles: &'a AssignableRoles) -> Self {
        let currency = &answer.currency;
        Self {
            items: &answer.items,
            currency: format!("{} {}", currency.emoji, currency.name)
                .trim()
                .to_owned(),
            roles,
        }
    }

    pub fn coins(&self, coins: i64) -> String {
        self.coins_written(&number(coins))
    }

    /// The same, for an amount already written.
    pub fn coins_written(&self, coins: &str) -> String {
        text_with(
            "lot_coins_value",
            &[("coins", coins), ("currency", &self.currency)],
        )
    }

    pub fn item(&self, id: &str, quantity: i64) -> String {
        let item = self.items.iter().find(|item| item.id == id);
        text_with(
            "lot_item_quantity",
            &[
                ("quantity", &number(quantity)),
                (
                    "item",
                    &item.map_or_else(|| text("lot_item_deleted"), Item::label),
                ),
            ],
        )
    }

    pub fn prize(&self, prize: &Prize) -> String {
        match prize {
            Prize::Coins { coins } => self.coins(*coins),
            Prize::Item { item_id, quantity } => self.item(item_id, *quantity),
            Prize::Role { role_id } => format!("@{}", self.roles.name(role_id)),
            Prize::Custom { label } => label.clone(),
        }
    }

    pub fn offer(&self, offer: &Offer) -> String {
        let cost = match &offer.price {
            Price::Free => {
                let tickets = number(offer.tickets);
                return text_with("lot_offer_free_value", &[("tickets", &tickets)]);
            }
            Price::Coins { coins } => self.coins(*coins),
            Price::Item { item_id, quantity } => self.item(item_id, *quantity),
            Price::Custom { label } => label.clone(),
        };
        text_with(
            "lot_offer_value",
            &[("tickets", &number(offer.tickets)), ("cost", &cost)],
        )
    }
}

impl Item {
    pub fn label(&self) -> String {
        let emoji = self.emoji.as_deref().unwrap_or_default();
        format!("{emoji} {}", self.name).trim().to_owned()
    }
}
