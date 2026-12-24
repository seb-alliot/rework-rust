//! The shop of the server: what it sells, its codes, its orders and its
//! settings.
use chrono_tz::Tz;
use runique::prelude::*;

use super::Known;
use crate::guild::{access::Own, economy::shop::overview};
use crate::pages::dashboard::shared::{
    form_choices::{Choice, SelectOption, keeping},
    route_answers::read_answer,
    translated_texts::{day, day_and_time, number, text, text_with, without_custom_emoji},
};
use crate::settings::SETTINGS;

/// What the bot refuses, by the code it answers.
const REASONS: [(&str, &str); 19] = [
    ("code_taken", "ste_err_code_taken"),
    ("delivery_failed", "ste_err_delivery_failed"),
    ("forbidden", "ste_err_forbidden"),
    ("invalid_code", "ste_err_invalid_code"),
    ("invalid_discount", "ste_err_invalid_discount"),
    ("invalid_duration", "ste_shop_err_duration"),
    ("invalid_kind", "ste_err_invalid"),
    ("invalid_price", "ste_shop_err_price"),
    ("invalid_quantity", "ste_shop_err_quantity"),
    ("item_missing", "ste_err_item_missing"),
    ("item_required", "ste_shop_err_item"),
    ("name_required", "ste_shop_err_name"),
    ("offer_missing", "ste_err_offer_missing"),
    ("order_decided", "ste_err_order_decided"),
    ("order_missing", "ste_err_order_decided"),
    ("role_required", "ste_shop_err_role"),
    ("role_unmanageable", "ste_err_role_unmanageable"),
    ("too_many_codes", "ste_err_too_many_codes"),
    ("too_many_offers", "ste_err_too_many_offers"),
];

/// What a refusal says, which our routes and the bot name by a code.
pub fn explained(refusal: &str) -> String {
    let known = REASONS.iter().find(|(code, _)| *code == refusal);
    known.map_or_else(|| refusal.to_owned(), |(_, name)| text(name))
}

const USUAL_PERIOD: i64 = 30;
const USUAL_XP: i64 = 500;
/// The colour of a shop that picked none.
const USUAL_COLOR: &str = "#818cf8";

/// `/api/shop-admin/{guild_id}`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    settings: Settings,
    currency: Currency,
    channels: Vec<Choice>,
    offers: Vec<Offer>,
    codes: Vec<Code>,
    pending: Vec<Order>,
    recent: Vec<Order>,
    items: Vec<Item>,
    roles: Vec<Role>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    enabled: bool,
    approval_channel_id: Option<String>,
    log_channel_id: Option<String>,
    grace_days: i64,
    #[serde(default)]
    web_shop_enabled: bool,
    web_shop_title: Option<String>,
    web_shop_description: Option<String>,
    web_shop_accent_color: Option<String>,
    web_shop_banner_url: Option<String>,
    web_shop_custom_css: Option<String>,
}

#[derive(Deserialize)]
struct Currency {
    name: String,
    emoji: String,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Kind {
    Role,
    Item,
    Xp,
    Subscription,
    Custom,
}

impl Kind {
    const ALL: [Self; 5] = [
        Self::Role,
        Self::Item,
        Self::Xp,
        Self::Subscription,
        Self::Custom,
    ];

    /// What the bot calls it, its name and what it is.
    fn texts(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Role => ("ROLE", "ste_shop_kind_role", "ste_shop_kind_role_hint"),
            Self::Item => ("ITEM", "ste_shop_kind_item", "ste_shop_kind_item_hint"),
            Self::Xp => ("XP", "ste_shop_kind_xp", "ste_shop_kind_xp_hint"),
            Self::Subscription => (
                "SUBSCRIPTION",
                "ste_shop_kind_subscription",
                "ste_shop_kind_subscription_hint",
            ),
            Self::Custom => (
                "CUSTOM",
                "ste_shop_kind_custom",
                "ste_shop_kind_custom_hint",
            ),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    id: String,
    kind: Kind,
    name: String,
    #[serde(default)]
    description: String,
    image_url: Option<String>,
    category: Option<String>,
    price: i64,
    role_id: Option<String>,
    duration_days: Option<i64>,
    item_id: Option<String>,
    quantity: i64,
    stock: Option<i64>,
    per_member_limit: Option<i64>,
    #[serde(default)]
    required_role_ids: Vec<String>,
    min_level: i64,
    requires_approval: bool,
    giftable: bool,
    enabled: bool,
    #[serde(rename = "sales30d")]
    sales: Sales,
}

#[derive(Deserialize)]
struct Sales {
    count: i64,
    revenue: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Code {
    id: String,
    code: String,
    percent_off: Option<i64>,
    amount_off: Option<i64>,
    max_uses: Option<i64>,
    uses: i64,
    #[serde(default)]
    offer_ids: Vec<String>,
    expires_at: Option<DateTime<Utc>>,
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Order {
    id: String,
    offer_name: String,
    buyer_id: String,
    recipient_id: String,
    buyer_name: String,
    recipient_name: String,
    price: i64,
    list_price: i64,
    status: Status,
    source: String,
    note: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Status {
    Pending,
    Completed,
    Refused,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    name: String,
    #[serde(default)]
    emoji: String,
}

#[derive(Deserialize)]
struct Role {
    id: String,
    name: String,
    color: String,
    /// The bot may give it.
    assignable: bool,
}

#[derive(Serialize)]
pub struct ShopTab {
    pending_title: String,
    pending: Vec<PendingRow>,
    offers: Vec<OfferRow>,
    codes: Vec<CodeRow>,
    recent: Vec<OrderRow>,
    new_offer: String,
    new_code: String,
    settings: SettingsForm,
    offer_form: Option<OfferForm>,
    code_form: Option<CodeForm>,
}

#[derive(Serialize)]
struct PendingRow {
    id: String,
    title: String,
    people: String,
    note: Option<String>,
    /// Where it is decided: `{decide}/approve` and `{decide}/refuse`.
    decide: String,
    refund: String,
}

#[derive(Serialize)]
struct OfferRow {
    name: String,
    category: Option<String>,
    summary: String,
    sales: String,
    is_role_out_of_reach: bool,
    is_on: bool,
    /// Turns it on or off.
    switch: String,
    delete: String,
    delete_question: String,
    edit: String,
    id: String,
    up: String,
    down: String,
}

#[derive(Serialize)]
struct CodeRow {
    code: String,
    details: String,
    is_on: bool,
    switch: String,
    delete: String,
    delete_question: String,
    edit: String,
}

#[derive(Serialize)]
struct OrderRow {
    title: String,
    list_price: Option<String>,
    details: String,
    status: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct SettingsForm {
    saves: String,
    is_open: bool,
    channels: Vec<SelectOption>,
    log_channels: Vec<SelectOption>,
    grace_days: i64,
    has_page: bool,
    page_hint: String,
    page_address: String,
    title: String,
    description: String,
    color: String,
    banner: String,
    css: String,
}

#[derive(Serialize)]
struct OfferForm {
    title: String,
    saves: String,
    closes_to: String,
    kind: &'static str,
    kinds: Vec<SelectOption>,
    hints: Vec<KindHint>,
    name: String,
    price_label: String,
    price: i64,
    description: String,
    roles: Vec<Choice>,
    role_id: String,
    /// Empty for a role kept forever.
    duration: String,
    period: i64,
    items: Vec<Choice>,
    item_id: String,
    quantity: i64,
    xp: i64,
    category: String,
    image: String,
    stock: String,
    per_member: String,
    min_level: i64,
    all_roles: Vec<RoleBox>,
    required_roles: Vec<String>,
    needs_approval: bool,
    is_giftable: bool,
}

/// A box to check.
#[derive(Serialize)]
struct RoleBox {
    id: String,
    name: String,
    /// `None` for a role without its own.
    color: Option<String>,
}

#[derive(Serialize)]
struct KindHint {
    kind: &'static str,
    hint: String,
}

#[derive(Serialize)]
struct CodeForm {
    title: String,
    saves: String,
    closes_to: String,
    code: String,
    modes: Vec<SelectOption>,
    value: String,
    max_uses: String,
    /// Its last day, as a field reads it; empty without one.
    expires_at: String,
    offers: Vec<Choice>,
    picked: Vec<String>,
}

/// What the lines of the shop are written with.
struct Reader<'a> {
    answer: &'a Answer,
    address: &'a str,
    zone: Tz,
}

/// What a switch leads to.
fn switched(is_on: bool) -> &'static str {
    if is_on { "off" } else { "on" }
}

fn or_empty(value: Option<i64>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

impl ShopTab {
    /// `None` when it can't be read.
    pub async fn of(known: &Known<'_>, zone: Tz) -> Option<Self> {
        let guild_id = known.visit.guild_id();
        let answer = read_answer::<Answer>(overview::read(
            known.visit.engine(),
            Own(known.visit.member.clone()),
        ))
        .await?;
        let reader = Reader {
            answer: &answer,
            address: known.address,
            zone,
        };
        let offer = known.asked.offer.as_deref();
        let code = known.asked.code.as_deref();
        let edited_offer = offer.and_then(|id| answer.offers.iter().find(|offer| offer.id == id));
        let edited_code = code.and_then(|id| answer.codes.iter().find(|code| code.id == id));
        Some(Self {
            pending_title: text_with(
                "ste_shop_pending_title",
                &[("count", &answer.pending.len().to_string())],
            ),
            pending: answer
                .pending
                .iter()
                .map(|order| reader.pending(order))
                .collect(),
            offers: (0..answer.offers.len())
                .map(|index| reader.offer(index))
                .collect(),
            codes: answer.codes.iter().map(|code| reader.code(code)).collect(),
            recent: answer
                .recent
                .iter()
                .map(|order| reader.order(order))
                .collect(),
            new_offer: format!("{}?offer=new", known.address),
            new_code: format!("{}?code=new", known.address),
            settings: reader.settings(guild_id),
            offer_form: (offer == Some("new") || edited_offer.is_some())
                .then(|| reader.offer_form(edited_offer)),
            code_form: (code == Some("new") || edited_code.is_some())
                .then(|| reader.code_form(edited_code)),
        })
    }
}

impl Reader<'_> {
    fn price(&self, amount: i64) -> String {
        let Currency { name, emoji } = &self.answer.currency;
        let written = format!("{} {} {name}", number(amount), without_custom_emoji(emoji));
        written.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn role(&self, id: &Option<String>) -> Option<&Role> {
        let id = id.as_deref()?;
        self.answer.roles.iter().find(|role| role.id == id)
    }

    fn role_name<'b>(&'b self, id: &'b Option<String>) -> &'b str {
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

    fn offer(&self, index: usize) -> OfferRow {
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

    fn code(&self, code: &Code) -> CodeRow {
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

    fn pending(&self, order: &Order) -> PendingRow {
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

    fn order(&self, order: &Order) -> OrderRow {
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

    fn settings(&self, guild_id: &str) -> SettingsForm {
        let settings = &self.answer.settings;
        let channels = |saved: &Option<String>| {
            let channels = self.answer.channels.iter().map(|channel| Choice {
                id: channel.id.clone(),
                name: format!("#{}", channel.name),
            });
            let none = SelectOption::of("", "ste_announce_none", saved.is_none());
            let kept = keeping(channels.collect(), &[saved], "#");
            std::iter::once(none)
                .chain(kept.into_iter().map(|channel| SelectOption {
                    picked: Some(&channel.id) == saved.as_ref(),
                    value: channel.id,
                    label: channel.name,
                }))
                .collect()
        };
        let written = |value: &Option<String>| value.clone().unwrap_or_default();
        SettingsForm {
            saves: format!("{}/settings", self.address),
            is_open: settings.enabled,
            channels: channels(&settings.approval_channel_id),
            log_channels: channels(&settings.log_channel_id),
            grace_days: settings.grace_days,
            has_page: settings.web_shop_enabled,
            page_hint: text_with("ste_shop_web_url", &[("id", guild_id)]),
            page_address: format!("{}/boutique/{guild_id}", SETTINGS.dashboard_url),
            title: written(&settings.web_shop_title),
            description: written(&settings.web_shop_description),
            color: settings
                .web_shop_accent_color
                .clone()
                .unwrap_or_else(|| USUAL_COLOR.to_owned()),
            banner: written(&settings.web_shop_banner_url),
            css: written(&settings.web_shop_custom_css),
        }
    }

    fn offer_form(&self, edited: Option<&Offer>) -> OfferForm {
        let kind = edited.map_or(Kind::Role, |offer| offer.kind);
        let (kind_id, ..) = kind.texts();
        let of_kind = |asked: Kind| edited.filter(|_| kind == asked);
        let written = |read: fn(&Offer) -> &Option<String>| {
            edited
                .and_then(|offer| read(offer).clone())
                .unwrap_or_default()
        };
        let named = |role: &Role| Choice {
            id: role.id.clone(),
            name: format!("@{}", role.name),
        };
        let roles = &self.answer.roles;
        let given = roles.iter().filter(|role| role.assignable).map(named);
        let role_id = edited.and_then(|offer| offer.role_id.clone());
        let required: Vec<_> = edited.map_or_else(Vec::new, |offer| {
            offer.required_role_ids.iter().cloned().map(Some).collect()
        });
        OfferForm {
            title: text(if edited.is_some() {
                "ste_shop_offer_edit"
            } else {
                "ste_shop_offer_add"
            }),
            saves: format!(
                "{}/offers/save/{}",
                self.address,
                edited.map_or("new", |offer| &offer.id)
            ),
            closes_to: self.address.to_owned(),
            kind: kind_id,
            kinds: Kind::ALL
                .into_iter()
                .map(|other| {
                    let (id, name, _) = other.texts();
                    SelectOption::of(id, name, other == kind)
                })
                .collect(),
            hints: Kind::ALL
                .into_iter()
                .map(|kind| {
                    let (kind, _, hint) = kind.texts();
                    KindHint {
                        kind,
                        hint: text(hint),
                    }
                })
                .collect(),
            name: edited.map(|offer| offer.name.clone()).unwrap_or_default(),
            price_label: text_with(
                "ste_shop_price",
                &[("currency", &self.answer.currency.name)],
            ),
            price: edited.map_or(100, |offer| offer.price),
            description: edited
                .map(|offer| offer.description.clone())
                .unwrap_or_default(),
            roles: keeping(
                given.collect(),
                &[&role_id],
                &format!("⚠ @{}", self.role_name(&role_id)),
            ),
            role_id: role_id.unwrap_or_default(),
            duration: or_empty(of_kind(Kind::Role).and_then(|offer| offer.duration_days)),
            period: of_kind(Kind::Subscription)
                .and_then(|offer| offer.duration_days)
                .unwrap_or(USUAL_PERIOD),
            items: self
                .answer
                .items
                .iter()
                .map(|item| Choice {
                    id: item.id.clone(),
                    name: item.label(),
                })
                .collect(),
            item_id: written(|offer| &offer.item_id),
            quantity: of_kind(Kind::Item).map_or(1, |offer| offer.quantity),
            xp: of_kind(Kind::Xp).map_or(USUAL_XP, |offer| offer.quantity),
            category: written(|offer| &offer.category),
            image: written(|offer| &offer.image_url),
            stock: or_empty(edited.and_then(|offer| offer.stock)),
            per_member: or_empty(edited.and_then(|offer| offer.per_member_limit)),
            min_level: edited.map_or(0, |offer| offer.min_level),
            all_roles: keeping(
                roles.iter().map(named).collect(),
                &required.iter().collect::<Vec<_>>(),
                "@",
            )
            .into_iter()
            .map(|Choice { id, name }| RoleBox {
                color: roles
                    .iter()
                    .find(|role| role.id == id && role.color != "#000000")
                    .map(|role| role.color.clone()),
                id,
                name,
            })
            .collect(),
            required_roles: required.into_iter().flatten().collect(),
            needs_approval: edited.is_some_and(|offer| offer.requires_approval),
            is_giftable: edited.is_none_or(|offer| offer.giftable),
        }
    }

    fn code_form(&self, edited: Option<&Code>) -> CodeForm {
        let is_amount = edited.is_some_and(|code| code.percent_off.is_none());
        let currency = &self.answer.currency.name;
        CodeForm {
            title: text(if edited.is_some() {
                "ste_shop_code_edit"
            } else {
                "ste_shop_code_add"
            }),
            saves: format!(
                "{}/codes/save/{}",
                self.address,
                edited.map_or("new", |code| &code.id)
            ),
            closes_to: self.address.to_owned(),
            code: edited.map(|code| code.code.clone()).unwrap_or_default(),
            modes: vec![
                SelectOption::of("percent", "ste_shop_code_percent", !is_amount),
                SelectOption {
                    value: "amount".to_owned(),
                    label: text_with("ste_shop_code_amount", &[("currency", currency)]),
                    picked: is_amount,
                },
            ],
            value: or_empty(edited.map_or(Some(10), |code| code.percent_off.or(code.amount_off))),
            max_uses: or_empty(edited.and_then(|code| code.max_uses)),
            expires_at: edited
                .and_then(|code| code.expires_at)
                .map(|end| end.with_timezone(&self.zone).format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            offers: self
                .answer
                .offers
                .iter()
                .map(|offer| Choice {
                    id: offer.id.clone(),
                    name: offer.name.clone(),
                })
                .collect(),
            picked: edited
                .map(|code| code.offer_ids.clone())
                .unwrap_or_default(),
        }
    }
}

impl Item {
    fn label(&self) -> String {
        let emoji = without_custom_emoji(&self.emoji);
        format!("{emoji} {}", self.name).trim().to_owned()
    }
}
