//! An offer, a code or an order in the lists.
use runique::prelude::*;

use super::{
    Reader,
    bot_answers::{Code, Currency, Item, Kind, Offer, Order, Role, Status},
    forms::{USUAL_PERIOD, switched},
};
use pages_core::dashboard::shared::writing::translated_texts::{
    day, day_and_time, number, text, text_with, without_custom_emoji,
};

#[derive(Serialize)]
pub(super) struct PendingRow {
    pub(super) id: String,
    title: String,
    people: String,
    note: Option<String>,
    /// Where it is decided: `{decide}/approve` and `{decide}/refuse`.
    decide: String,
    refund: String,
}

#[derive(Serialize)]
pub(super) struct OfferRow {
    pub(super) name: String,
    pub(super) category: Option<String>,
    summary: String,
    sales: String,
    is_role_out_of_reach: bool,
    is_on: bool,
    /// Turns it on or off.
    switch: String,
    delete: String,
    delete_question: String,
    edit: String,
    pub(super) id: String,
    up: String,
    down: String,
}

#[derive(Serialize)]
pub(super) struct CodeRow {
    pub(super) code: String,
    details: String,
    is_on: bool,
    switch: String,
    delete: String,
    delete_question: String,
    edit: String,
}

#[derive(Serialize)]
pub(super) struct OrderRow {
    title: String,
    list_price: Option<String>,
    details: String,
    status: String,
    tone: &'static str,
}

impl Reader<'_> {
    pub(super) fn price(&self, amount: i64) -> String {
        let Currency { name, emoji } = &self.answer.currency;
        let written = format!("{} {} {name}", number(amount), without_custom_emoji(emoji));
        written.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn role(&self, id: &Option<String>) -> Option<&Role> {
        let id = id.as_deref()?;
        self.answer.roles.iter().find(|role| role.id == id)
    }

    pub(super) fn role_name<'b>(&'b self, id: &'b Option<String>) -> &'b str {
        self.role(id)
            .map_or_else(|| id.as_deref().unwrap_or_default(), |role| &role.name)
    }

    fn summary(&self, offer: &Offer) -> String {
        let role = self.role_name(&offer.role_id);
        let count = number(offer.quantity);
        // What the server wrote goes last: it could hold a mark too.
        match (offer.kind, offer.duration_days) {
            (Kind::Role, None) => text_with("ste_shop_sum_role", &[("role", role)]),
            (Kind::Role, Some(days)) => text_with(
                "ste_shop_sum_role_timed",
                &[("days", &days.to_string()), ("role", role)],
            ),
            (Kind::Subscription, days) => text_with(
                "ste_shop_sum_subscription",
                &[
                    ("days", &days.unwrap_or(USUAL_PERIOD).to_string()),
                    ("role", role),
                ],
            ),
            (Kind::Item, _) => {
                let items = &self.answer.items;
                let item = items
                    .iter()
                    .find(|item| Some(&item.id) == offer.item_id.as_ref());
                let name = item.map_or_else(|| "?".to_owned(), Item::label);
                text_with("ste_shop_sum_item", &[("count", &count), ("item", &name)])
            }
            (Kind::Xp, _) => text_with("ste_shop_sum_xp", &[("count", &count)]),
            (Kind::Custom, _) => text("ste_shop_kind_custom"),
        }
    }

    pub(super) fn offer(&self, index: usize) -> OfferRow {
        let offers = &self.answer.offers;
        let offer = &offers[index];
        let mut price = self.price(offer.price);
        if offer.kind == Kind::Subscription {
            let days = offer.duration_days.unwrap_or(USUAL_PERIOD).to_string();
            price = format!(
                "{price} / {}",
                text_with("ste_shop_period", &[("days", &days)])
            );
        }
        let mut sales = vec![text_with(
            "ste_shop_sales_30d",
            &[
                ("count", &number(offer.sales.count)),
                ("revenue", &self.price(offer.sales.revenue)),
            ],
        )];
        if let Some(stock) = offer.stock {
            let count = number(stock);
            sales.push(text_with("ste_shop_stock_left", &[("count", &count)]));
        }
        if offer.requires_approval {
            sales.push(text("ste_shop_needs_approval"));
        }
        let place = format!("{}/offers/{}", self.address, offer.id);
        OfferRow {
            name: offer.name.clone(),
            category: offer.category.clone(),
            summary: format!("{} · {price}", self.summary(offer)),
            sales: sales.join(" · "),
            is_role_out_of_reach: offer.role_id.is_some()
                && !self
                    .role(&offer.role_id)
                    .is_some_and(|role| role.assignable),
            is_on: offer.enabled,
            switch: format!("{place}/{}", switched(offer.enabled)),
            delete: format!("{place}/delete"),
            delete_question: format!(
                "{}\n\n{}",
                text("ste_shop_offer_delete_title"),
                text_with("ste_shop_offer_delete_confirm", &[("name", &offer.name)])
            ),
            edit: format!("{}?offer={}", self.address, offer.id),
            id: offer.id.clone(),
            up: format!("{place}/up"),
            down: format!("{place}/down"),
        }
    }

    pub(super) fn code(&self, code: &Code) -> CodeRow {
        let uses = number(code.uses);
        let mut details = vec![
            match code.percent_off {
                Some(percent) => format!("−{percent} %"),
                None => format!("−{}", self.price(code.amount_off.unwrap_or_default())),
            },
            match code.max_uses {
                None => text_with("ste_shop_code_uses_open", &[("count", &uses)]),
                Some(max) => text_with(
                    "ste_shop_code_uses",
                    &[("count", &uses), ("max", &number(max))],
                ),
            },
        ];
        if let Some(end) = &code.expires_at {
            let date = day(end, &self.zone);
            details.push(text_with("ste_shop_code_until", &[("date", &date)]));
        }
        if !code.offer_ids.is_empty() {
            let count = code.offer_ids.len().to_string();
            details.push(text_with("ste_shop_code_offers", &[("count", &count)]));
        }
        let place = format!("{}/codes/{}", self.address, code.id);
        CodeRow {
            code: code.code.clone(),
            details: details.join(" · "),
            is_on: code.enabled,
            switch: format!("{place}/{}", switched(code.enabled)),
            delete: format!("{place}/delete"),
            delete_question: format!(
                "{}\n\n{}",
                text("ste_shop_code_delete_title"),
                text_with("ste_shop_code_delete_confirm", &[("code", &code.code)])
            ),
            edit: format!("{}?code={}", self.address, code.id),
        }
    }

    /// Who buys, for whom, and when.
    fn people(&self, order: &Order) -> String {
        let date = day_and_time(&order.created_at, &self.zone);
        if order.recipient_id == order.buyer_id {
            format!("{} · {date}", order.buyer_name)
        } else {
            format!("{} → {} · {date}", order.buyer_name, order.recipient_name)
        }
    }

    pub(super) fn pending(&self, order: &Order) -> PendingRow {
        let price = self.price(order.price);
        PendingRow {
            id: order.id.clone(),
            title: format!("{} · {price}", order.offer_name),
            people: self.people(order),
            note: order.note.clone().filter(|note| !note.is_empty()),
            decide: format!("{}/orders/{}", self.address, order.id),
            refund: text_with(
                "ste_shop_refuse_desc",
                &[("price", &price), ("name", &order.offer_name)],
            ),
        }
    }

    pub(super) fn order(&self, order: &Order) -> OrderRow {
        let source = match order.source.as_str() {
            "renewal" => text("ste_shop_source_renewal"),
            "discord" => "Discord".to_owned(),
            _ => text("ste_shop_source_site"),
        };
        let (status, tone) = match order.status {
            Status::Pending => ("ste_shop_status_pending", "warning"),
            Status::Completed => ("ste_shop_status_completed", "success"),
            Status::Refused => ("ste_shop_status_refused", "danger"),
        };
        OrderRow {
            title: format!("{} · {}", order.offer_name, self.price(order.price)),
            list_price: (order.price != order.list_price).then(|| self.price(order.list_price)),
            details: format!("{} · {source}", self.people(order)),
            status: text(status),
            tone,
        }
    }
}
