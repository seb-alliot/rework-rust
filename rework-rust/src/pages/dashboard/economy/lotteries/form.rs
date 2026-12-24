//! The form of a lottery: new, copied from another, or saved. Once it is open,
//! only its texts, its date and its look change. The bot checks what it is sent.
use std::collections::BTreeMap;

use chrono::TimeDelta;
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{Answer, ButtonLook, Item, LONGEST, Lottery, Offer, Price, Prize, SHORTEST, Status},
    labels::Labels,
};
use crate::formulaires::{
    lotteries::{MOST_OFFERS, MOST_PRIZES, OFFERS, PRIZES},
    shared::page_form::line_start,
};
use crate::pages::dashboard::shared::{
    emojis::Emojis,
    form_choices::{Choice, Color, keeping},
    translated_texts::{number, text, text_with},
};

/// As a field `datetime-local` holds a time.
pub(super) const FIELD_TIME: &str = "%Y-%m-%dT%H:%M";
const USUAL_LENGTH: TimeDelta = TimeDelta::days(7);
const USUAL_TICKETS_PER_MEMBER: i64 = 10;
const USUAL_PRICE: i64 = 100;
/// Offered beside the date of the draw.
const QUICK_DAYS: [i64; 3] = [1, 3, 7];
/// What Discord shows when the staff picks none.
const USUAL_COLOR: &str = "#5865f2";

/// The bot's own limits.
#[derive(Serialize)]
struct Limits {
    title: u32,
    description: u32,
    offers: usize,
    prizes: usize,
    tickets: i64,
    price: i64,
    prize: i64,
    quantity: i64,
    offer_name: u32,
    prize_name: u32,
    per_member: i64,
    in_total: i64,
    image_url: u32,
    button_label: u32,
    button_emoji: u32,
}

const LIMITS: Limits = Limits {
    title: 80,
    description: 1000,
    offers: MOST_OFFERS,
    prizes: MOST_PRIZES,
    tickets: 100,
    price: 1_000_000,
    prize: 10_000_000,
    quantity: 1000,
    offer_name: 60,
    prize_name: 100,
    per_member: 10_000,
    in_total: 1_000_000,
    image_url: 500,
    button_label: 80,
    button_emoji: 64,
};

const MOST_REQUIRED_ROLES: usize = 10;

/// What to say of a field the bot would refuse, and the limits only
/// `lottery_form.js` checks.
#[derive(Serialize)]
struct Rules {
    title: String,
    in_total: String,
    per_member: String,
    image_url: String,
    offer_coins: String,
    offer_item: String,
    offer_label: String,
    offer_tickets: String,
    prize_coins: String,
    prize_item: String,
    prize_label: String,
    prize_role: String,
    quantity: String,

    /// In minutes from now.
    shortest: i64,
    longest: i64,
    bad_date: String,
    too_soon: String,
    too_far: String,
    most_roles: usize,
    too_many_roles: String,
    twice: String,
    two_free: String,
    too_many_offers: String,
    too_many_prizes: String,
    /// Said under a role the bot can't give, by its id. The form is sent all the same.
    refused_roles: BTreeMap<String, String>,
    /// The button of an offer that isn't written yet.
    unnamed_button: String,
}

impl Rules {
    fn written(refused_roles: BTreeMap<String, String>) -> Self {
        let up_to = |name: &str, max: i64| text_with(name, &[("max", &number(max))]);
        Self {
            title: up_to("lot_error_title", LIMITS.title.into()),
            in_total: up_to("lot_error_max_total", LIMITS.in_total),
            per_member: up_to("lot_error_max_tickets", LIMITS.per_member),
            image_url: text("lot_error_image_url"),
            offer_coins: up_to("lot_error_offer_coins", LIMITS.price),
            offer_item: text("lot_error_offer_item"),
            offer_label: up_to("lot_error_offer_label", LIMITS.offer_name.into()),
            offer_tickets: up_to("lot_error_offer_tickets", LIMITS.tickets),
            prize_coins: up_to("lot_error_prize_coins", LIMITS.prize),
            prize_item: text("lot_error_prize_item"),
            prize_label: up_to("lot_error_prize_label", LIMITS.prize_name.into()),
            prize_role: text("lot_error_prize_role"),
            quantity: up_to("lot_error_quantity", LIMITS.quantity),
            shortest: SHORTEST.num_minutes(),
            longest: LONGEST.num_minutes(),
            bad_date: text("lot_error_end_date"),
            too_soon: text_with(
                "lot_error_end_too_soon",
                &[("min", &SHORTEST.num_minutes().to_string())],
            ),
            too_far: text_with(
                "lot_error_end_too_far",
                &[("days", &LONGEST.num_days().to_string())],
            ),
            most_roles: MOST_REQUIRED_ROLES,
            too_many_roles: text_with(
                "lot_error_required_roles",
                &[("max", &MOST_REQUIRED_ROLES.to_string())],
            ),
            twice: text("lot_error_offer_duplicate"),
            two_free: text("lot_error_offers_free"),
            too_many_offers: up_to("lot_error_offers_too_many", MOST_OFFERS as i64),
            too_many_prizes: up_to("lot_error_prizes_too_many", MOST_PRIZES as i64),
            refused_roles,
            unnamed_button: text("reaction_roles_preview_button_default"),
        }
    }
}

const BUTTON_STYLES: [(&str, &str); 5] = [
    ("", "reaction_roles_embed_color_reset"),
    ("secondary", "reaction_roles_style_secondary_label"),
    ("primary", "reaction_roles_style_primary_label"),
    ("success", "reaction_roles_style_success_label"),
    ("danger", "reaction_roles_style_danger_label"),
];

/// What the choices of the form are made from.
pub struct Known<'a> {
    pub answer: &'a Answer,
    pub labels: &'a Labels<'a>,
    pub channels: Vec<Choice>,
    /// Every role of the server, for who may take part.
    pub roles: Vec<Choice>,
    pub address: &'a str,
    pub guild_id: &'a str,
    /// Its end is written on the clock of the server.
    pub zone: Tz,
}

/// The lottery the form starts from.
#[derive(Clone, Copy)]
pub enum Start<'a> {
    Blank,
    Copy(&'a Lottery),
    Edit(&'a Lottery),
}

#[derive(Serialize)]
pub struct Form {
    title: String,
    subtitle: String,
    save: String,
    /// Where it is sent.
    saves: String,
    /// Where a new line of its lists is asked for: `{adds}/offers/line`.
    adds: String,
    is_edited: bool,
    is_open: bool,

    name: String,
    description: String,
    /// `2026-12-24T18:30`, in `zone`.
    ends_at: String,
    zone: &'static str,
    quick_dates: Vec<QuickDate>,
    max_per_member: i64,
    max_in_total: Option<i64>,
    channels: Vec<Choice>,
    channel_id: String,
    request_channels: Vec<Choice>,
    request_channel_id: String,
    has_wheel: bool,
    roles: Vec<Choice>,
    required_roles: Vec<String>,

    offers: Vec<OfferRow>,
    offer_kinds: Vec<Kind>,
    prizes: Vec<PrizeRow>,
    prize_kinds: Vec<Kind>,
    items: Vec<Choice>,
    prize_roles: Vec<Choice>,
    advice: Option<Advice>,
    places: Places,

    color: Color,
    image_url: String,
    mine_button: ButtonLook,
    button_styles: Vec<Choice>,
    emojis: Emojis,
    limits: Limits,
    rules: Rules,
}

/// Shown while an offer or a prize is of one of the `kinds`.
#[derive(Serialize)]
struct Advice {
    text: String,
    kinds: &'static str,
}

/// What names a line of a list, `{n}` being its place.
#[derive(Serialize)]
struct Places {
    offer_remove: String,
    prize: String,
    prize_up: String,
    prize_down: String,
    prize_remove: String,
}

impl Places {
    fn written() -> Self {
        Self {
            offer_remove: text_with("lot_offer_remove", &[("index", "{n}")]),
            prize: text_with("lot_prize_rank", &[("rank", "{n}")]),
            prize_up: text_with("lot_prize_up", &[("rank", "{n}")]),
            prize_down: text_with("lot_prize_down", &[("rank", "{n}")]),
            prize_remove: text_with("lot_prize_remove", &[("rank", "{n}")]),
        }
    }
}

#[derive(Serialize)]
struct QuickDate {
    days: i64,
    label: String,
}

/// A kind of offer or prize that can be added.
#[derive(Clone, Serialize)]
pub struct Kind {
    id: &'static str,
    name: String,
    icon: &'static str,
    hint: String,
    /// Its line in the preview, `{coins}` being the field of that name.
    reads: String,
    /// The color of its button when none is picked.
    usual_style: &'static str,
}

/// As `components/lotteries/form_rows.html` takes it. What doesn't go with the kind is
/// empty, unless another kind was picked: its fields keep what they held.
#[derive(Default, Serialize)]
pub struct OfferRow {
    at: usize,
    /// What the names of its fields start with.
    start: String,
    kind: &'static str,
    /// The whole offer in words.
    label: String,
    tickets: i64,
    button: ButtonLook,
    coins: Option<i64>,
    item_id: String,
    quantity: Option<i64>,
    name: String,
}

/// The same for a prize.
#[derive(Default, Serialize)]
pub struct PrizeRow {
    at: usize,
    start: String,
    kind: &'static str,
    label: String,
    coins: Option<i64>,
    item_id: String,
    quantity: Option<i64>,
    role_id: String,
    name: String,
}

impl<'a> Start<'a> {
    fn lottery(self) -> Option<&'a Lottery> {
        match self {
            Self::Blank => None,
            Self::Copy(lottery) | Self::Edit(lottery) => Some(lottery),
        }
    }

    fn edited(self) -> Option<&'a Lottery> {
        match self {
            Self::Edit(lottery) => Some(lottery),
            _ => None,
        }
    }

    fn title(self) -> String {
        match self {
            Self::Blank => String::new(),
            Self::Edit(lottery) => lottery.title.clone(),
            Self::Copy(lottery) => text_with("lot_copy_title", &[("title", &lottery.title)])
                .chars()
                .take(LIMITS.title as usize)
                .collect(),
        }
    }

    /// A copy lasts as long as the first one did.
    fn ends_at(self, now: DateTime<Utc>) -> DateTime<Utc> {
        match self {
            Self::Blank => now + USUAL_LENGTH,
            Self::Edit(lottery) => lottery.ends_at,
            Self::Copy(lottery) => {
                let start = lottery.opened_at.unwrap_or(lottery.created_at);
                let length = lottery.ends_at - start;
                let is_accepted = (SHORTEST..=LONGEST).contains(&length);
                now + if is_accepted { length } else { USUAL_LENGTH }
            }
        }
    }
}

impl Form {
    pub fn of(start: Start, known: Known) -> Self {
        let labels = known.labels;
        let source = start.lottery();
        let edited = start.edited();
        let is_open = edited.is_some_and(|lottery| lottery.status == Status::Open);
        let offers = source.map_or_else(
            || {
                vec![Offer {
                    price: Price::Coins { coins: USUAL_PRICE },
                    tickets: 1,
                    button: None,
                }]
            },
            |lottery| lottery.offers.clone(),
        );
        let prizes = source.map_or(&[][..], |lottery| &lottery.prizes);
        let channel_id = source.and_then(|lottery| lottery.channel_id.clone());
        let request_channel_id = source.and_then(|lottery| lottery.request_channel_id.clone());
        let required_roles = source
            .map(|lottery| lottery.required_role_ids.clone())
            .unwrap_or_default();
        let given: Vec<_> = prizes
            .iter()
            .filter_map(|prize| match prize {
                Prize::Role { role_id } => Some(role_id.as_str()),
                _ => None,
            })
            .collect();
        let prize_roles = role_choices(labels, &given);
        let refused_roles = prize_roles
            .iter()
            .filter_map(|role| Some((role.id.clone(), labels.roles.refusal(&role.id)?.reason())))
            .collect();
        let look = source
            .and_then(|lottery| lottery.appearance.clone())
            .unwrap_or_default();
        Self {
            title: text(if edited.is_some() {
                "lot_edit_title"
            } else {
                "lot_create_title"
            }),
            subtitle: edited.map_or_else(
                || text("lot_create_subtitle"),
                |lottery| lottery.title.clone(),
            ),
            save: text(if edited.is_some() {
                "lot_btn_save"
            } else {
                "lot_btn_create_draft"
            }),
            saves: format!(
                "{}/save/{}",
                known.address,
                edited.map_or("new", |lottery| &lottery.id)
            ),
            adds: known.address.to_owned(),
            is_edited: edited.is_some(),
            is_open,

            name: start.title(),
            description: source
                .map(|lottery| lottery.description.clone())
                .unwrap_or_default(),
            ends_at: start
                .ends_at(Utc::now())
                .with_timezone(&known.zone)
                .format(FIELD_TIME)
                .to_string(),
            zone: known.zone.name(),
            quick_dates: QUICK_DAYS
                .iter()
                .map(|days| QuickDate {
                    days: *days,
                    label: text_with("lot_quick_days", &[("count", &days.to_string())]),
                })
                .collect(),
            max_per_member: source.map_or(USUAL_TICKETS_PER_MEMBER, |lottery| {
                lottery.max_tickets_per_member
            }),
            max_in_total: source.and_then(|lottery| lottery.max_tickets),
            channels: keeping(known.channels.clone(), &[&channel_id], ""),
            channel_id: channel_id.unwrap_or_default(),
            request_channels: keeping(known.channels, &[&request_channel_id], ""),
            request_channel_id: request_channel_id.unwrap_or_default(),
            has_wheel: source.is_none_or(|lottery| lottery.wheel_animation),
            roles: {
                let saved: Vec<_> = required_roles.iter().cloned().map(Some).collect();
                keeping(known.roles, &saved.iter().collect::<Vec<_>>(), "")
            },
            required_roles,

            items: items(&known.answer.items, &offers, prizes),
            offers: offers
                .iter()
                .enumerate()
                .map(|(at, offer)| OfferRow::of(at, offer, labels))
                .collect(),
            offer_kinds: offer_kinds(labels),
            prizes: prizes
                .iter()
                .enumerate()
                .map(|(at, prize)| PrizeRow::of(at, prize, labels))
                .collect(),
            prize_kinds: prize_kinds(labels),
            prize_roles,
            advice: if !known.answer.economy_enabled {
                Some(Advice {
                    text: text("lot_advice_economy_off_desc"),
                    kinds: "COINS ITEM",
                })
            } else if !known.answer.rpg_enabled {
                Some(Advice {
                    text: text("lot_advice_rpg_off_desc"),
                    kinds: "ITEM",
                })
            } else {
                None
            },
            places: Places::written(),

            color: Color {
                name: "appearance.embedColor",
                label: text("lot_field_embed_color"),
                value: look.embed_color,
                usual: USUAL_COLOR,
            },
            image_url: look.image_url,
            mine_button: look.mine_button,
            button_styles: BUTTON_STYLES
                .iter()
                .map(|(id, name)| Choice {
                    id: String::from(*id),
                    name: text(name),
                })
                .collect(),
            emojis: Emojis::of(known.guild_id),
            limits: LIMITS,
            rules: Rules::written(refused_roles),
        }
    }
}

impl Form {
    /// The kind of offer or of prize `id`.
    pub fn kind(&self, is_offer: bool, id: &str) -> Option<Kind> {
        let kinds = if is_offer {
            &self.offer_kinds
        } else {
            &self.prize_kinds
        };
        kinds.iter().find(|kind| kind.id == id).cloned()
    }

    /// Offers what a line already holds too, even if it is gone. Empty for nothing.
    pub fn keep(&mut self, item_id: &str, role_id: &str, labels: &Labels) {
        if !item_id.is_empty() && !self.items.iter().any(|item| item.id == item_id) {
            self.items.push(Choice {
                id: item_id.to_owned(),
                name: text("lot_item_deleted"),
            });
        }
        if !role_id.is_empty() {
            self.prize_roles = role_choices(labels, &[role_id]);
        }
    }
}

/// Without the mark of those the bot can't give: the form says why under the one picked.
fn role_choices(labels: &Labels, saved: &[&str]) -> Vec<Choice> {
    let mut choices = labels.roles.choices(saved);
    for choice in &mut choices {
        if let Some(name) = choice.name.strip_prefix("⚠ ") {
            choice.name = name.to_owned();
        }
    }
    choices
}

fn number_in(written: &str) -> Option<i64> {
    written.parse().ok()
}

impl OfferRow {
    /// The line `at` as the form holds it, `field` being what is written in each.
    pub fn sent<'a>(at: usize, kind: &Kind, field: impl Fn(&str) -> &'a str) -> Self {
        Self {
            at,
            start: line_start("", OFFERS, at),
            kind: kind.id,
            label: String::new(),
            tickets: number_in(field("tickets")).unwrap_or(1),
            button: ButtonLook {
                label: field("button.label").to_owned(),
                emoji: field("button.emoji").to_owned(),
                style: field("button.style").to_owned(),
            },
            coins: number_in(field("coins")),
            item_id: field("itemId").to_owned(),
            quantity: number_in(field("quantity")),
            name: field("label").to_owned(),
        }
    }

    fn of(at: usize, offer: &Offer, labels: &Labels) -> Self {
        let row = Self {
            at,
            start: line_start("", OFFERS, at),
            label: labels.offer(offer),
            tickets: offer.tickets,
            button: offer.button.clone().unwrap_or_default(),
            ..Self::default()
        };
        match offer.price.clone() {
            Price::Coins { coins } => Self {
                kind: "COINS",
                coins: Some(coins),
                ..row
            },
            Price::Item { item_id, quantity } => Self {
                kind: "ITEM",
                item_id,
                quantity: Some(quantity),
                ..row
            },
            Price::Free => Self {
                kind: "FREE",
                ..row
            },
            Price::Custom { label } => Self {
                kind: "CUSTOM",
                name: label,
                ..row
            },
        }
    }
}

impl PrizeRow {
    /// As `OfferRow::sent`.
    pub fn sent<'a>(at: usize, kind: &Kind, field: impl Fn(&str) -> &'a str) -> Self {
        Self {
            at,
            start: line_start("", PRIZES, at),
            kind: kind.id,
            label: String::new(),
            coins: number_in(field("coins")),
            item_id: field("itemId").to_owned(),
            quantity: number_in(field("quantity")),
            role_id: field("roleId").to_owned(),
            name: field("label").to_owned(),
        }
    }

    fn of(at: usize, prize: &Prize, labels: &Labels) -> Self {
        let row = Self {
            at,
            start: line_start("", PRIZES, at),
            label: labels.prize(prize),
            ..Self::default()
        };
        match prize.clone() {
            Prize::Coins { coins } => Self {
                kind: "COINS",
                coins: Some(coins),
                ..row
            },
            Prize::Item { item_id, quantity } => Self {
                kind: "ITEM",
                item_id,
                quantity: Some(quantity),
                ..row
            },
            Prize::Role { role_id } => Self {
                kind: "ROLE",
                role_id,
                ..row
            },
            Prize::Custom { label } => Self {
                kind: "CUSTOM",
                name: label,
                ..row
            },
        }
    }
}

fn offer_kinds(labels: &Labels) -> Vec<Kind> {
    let sold_for = |cost: String| {
        text_with(
            "lot_offer_value",
            &[("tickets", "{tickets}"), ("cost", &cost)],
        )
    };
    vec![
        Kind {
            id: "COINS",
            name: labels.currency.clone(),
            icon: "coins",
            hint: String::new(),
            reads: sold_for(labels.coins_written("{coins}")),
            usual_style: "primary",
        },
        Kind {
            id: "ITEM",
            name: text("lot_kind_item"),
            icon: "package",
            hint: String::new(),
            reads: sold_for(item_reads()),
            usual_style: "primary",
        },
        Kind {
            id: "FREE",
            name: text("lot_kind_free"),
            icon: "gift",
            hint: text("lot_free_hint"),
            reads: text("lot_offer_free_value"),
            usual_style: "success",
        },
        Kind {
            id: "CUSTOM",
            name: text("lot_kind_ticket_custom"),
            icon: "ticket",
            hint: text("lot_ticket_custom_hint"),
            reads: sold_for("{label}".to_owned()),
            usual_style: "primary",
        },
    ]
}

fn prize_kinds(labels: &Labels) -> Vec<Kind> {
    let kind = |id, name, icon, hint, reads| Kind {
        id,
        name,
        icon,
        hint,
        reads,
        usual_style: "",
    };
    vec![
        kind(
            "COINS",
            labels.currency.clone(),
            "coins",
            String::new(),
            labels.coins_written("{coins}"),
        ),
        kind(
            "ITEM",
            text("lot_kind_item"),
            "package",
            String::new(),
            item_reads(),
        ),
        kind(
            "ROLE",
            text("lot_kind_role"),
            "shield",
            String::new(),
            "{roleId}".to_owned(),
        ),
        kind(
            "CUSTOM",
            text("lot_kind_custom"),
            "award",
            text("lot_custom_hint"),
            "{label}".to_owned(),
        ),
    ]
}

fn item_reads() -> String {
    text_with(
        "lot_item_quantity",
        &[("quantity", "{quantity}"), ("item", "{itemId}")],
    )
}

/// The items of the server, with those of the lottery that are gone.
fn items(items: &[Item], offers: &[Offer], prizes: &[Prize]) -> Vec<Choice> {
    let mut choices: Vec<_> = items
        .iter()
        .map(|item| Choice {
            id: item.id.clone(),
            name: item.label(),
        })
        .collect();
    let sold = offers.iter().filter_map(|offer| match &offer.price {
        Price::Item { item_id, .. } => Some(item_id),
        _ => None,
    });
    let won = prizes.iter().filter_map(|prize| match prize {
        Prize::Item { item_id, .. } => Some(item_id),
        _ => None,
    });
    for id in sold.chain(won) {
        if !choices.iter().any(|choice| choice.id == *id) {
            choices.push(Choice {
                id: id.clone(),
                name: text("lot_item_deleted"),
            });
        }
    }
    choices
}
