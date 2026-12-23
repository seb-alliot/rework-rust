//! The form of a lottery: new, copied from another, or saved. Once it is open,
//! only its texts, its date and its look change. The bot checks what it is sent.
use chrono::TimeDelta;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    answer::{Answer, ButtonLook, Item, LONGEST, Lottery, Offer, Price, Prize, SHORTEST, Status},
    labels::Labels,
};
use crate::pages::dashboard::shared::{
    assignable_roles::Refusal,
    emojis::Emojis,
    form_choices::{Choice, Color, keeping},
    translated_texts::{number, text, text_with},
};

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
    offers: u32,
    prizes: u32,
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
    offers: 5,
    prizes: 10,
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
    too_soon: String,
    too_far: String,
    most_roles: usize,
    too_many_roles: String,
    twice: String,
    two_free: String,
}

impl Rules {
    fn written() -> Self {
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
    pub api: &'a str,
    pub guild_id: &'a str,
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
    /// `POST /api/…` for a new lottery, `PUT /api/…/{id}` for another.
    writes: String,
    /// What `data-body` holds before the fields: the lists, if they are sent.
    body: String,
    /// Where it leads once saved, or left.
    after: String,
    is_open: bool,

    name: String,
    description: String,
    ends_at: DateTime<Utc>,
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
    /// Why some of them can't be given.
    refusals: Vec<String>,
    economy_advice: Option<String>,

    color: Color,
    image_url: String,
    mine_button: ButtonLook,
    button_styles: Vec<Choice>,
    emojis: Emojis,
    limits: Limits,
    rules: Rules,
}

#[derive(Serialize)]
struct QuickDate {
    days: i64,
    label: String,
}

/// A kind of offer or prize that can be added.
#[derive(Serialize)]
struct Kind {
    id: &'static str,
    name: String,
    icon: &'static str,
    hint: String,
    /// Its line in the preview, `{coins}` being the field of that name.
    reads: String,
    /// The color of its button when none is picked.
    usual_style: &'static str,
}

/// As `components/lotteries/offer_fields.html` takes it. What doesn't go with
/// the kind is empty.
#[derive(Default, Serialize)]
struct OfferRow {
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

/// As `components/lotteries/prize_fields.html` takes it.
#[derive(Default, Serialize)]
struct PrizeRow {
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
        let prize_roles = labels.roles.choices(&given);
        let look = source
            .and_then(|lottery| lottery.appearance.clone())
            .unwrap_or_default();
        Self {
            title: text(if edited.is_some() {
                "lot_edit_title"
            } else {
                "lot_create_title"
            }),
            subtitle: text(if is_open {
                "lot_editor_locked"
            } else {
                "lot_create_subtitle"
            }),
            save: text(if edited.is_some() {
                "lot_btn_save"
            } else {
                "lot_btn_create_draft"
            }),
            writes: edited.map_or_else(
                || format!("POST {}", known.api),
                |lottery| format!("PUT {}/{}", known.api, lottery.id),
            ),
            body: if is_open {
                json!({ "offers": [] })
            } else {
                json!({ "offers": [], "prizes": [] })
            }
            .to_string(),
            after: known.address.to_owned(),
            is_open,

            name: start.title(),
            description: source
                .map(|lottery| lottery.description.clone())
                .unwrap_or_default(),
            ends_at: start.ends_at(Utc::now()),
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
                .map(|offer| OfferRow::of(offer, labels))
                .collect(),
            offer_kinds: offer_kinds(labels),
            prizes: prizes
                .iter()
                .map(|prize| PrizeRow::of(prize, labels))
                .collect(),
            prize_kinds: prize_kinds(labels),
            refusals: labels
                .roles
                .refusals(&prize_roles)
                .into_iter()
                .map(Refusal::reason)
                .collect(),
            prize_roles,
            economy_advice: if !known.answer.economy_enabled {
                Some(text("lot_advice_economy_off_desc"))
            } else if !known.answer.rpg_enabled {
                Some(text("lot_advice_rpg_off_desc"))
            } else {
                None
            },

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
            rules: Rules::written(),
        }
    }
}

impl OfferRow {
    fn of(offer: &Offer, labels: &Labels) -> Self {
        let row = Self {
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
    fn of(prize: &Prize, labels: &Labels) -> Self {
        let row = Self {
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
