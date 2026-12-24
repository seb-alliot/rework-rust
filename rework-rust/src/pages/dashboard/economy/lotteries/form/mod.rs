//! The form of a lottery: new, copied from another, or saved. Once it is open,
//! only its texts, its date and its look change. The bot checks what it is sent.
mod limits;
mod rows;
mod start;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{Answer, ButtonLook, Offer, Price, Prize, Status},
    labels::Labels,
};
use limits::{LIMITS, Limits, Rules};
use pages_core::dashboard::shared::{
    discord::emojis::Emojis,
    forms::form_choices::{Choice, Color, with_missing_choices},
    writing::translated_texts::{text, text_with},
};
use rows::{items, offer_kinds, prize_kinds};

pub use rows::{Kind, OfferRow, PrizeRow};
pub use start::Start;

/// As a field `datetime-local` holds a time.
pub(super) const FIELD_TIME: &str = "%Y-%m-%dT%H:%M";

const USUAL_TICKETS_PER_MEMBER: i64 = 10;

const USUAL_PRICE: i64 = 100;

/// Offered beside the date of the draw.
const QUICK_DAYS: [i64; 3] = [1, 3, 7];

/// What Discord shows when the staff picks none.
const USUAL_COLOR: &str = "#5865f2";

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
            channels: with_missing_choices(known.channels.clone(), &[&channel_id], ""),
            channel_id: channel_id.unwrap_or_default(),
            request_channels: with_missing_choices(known.channels, &[&request_channel_id], ""),
            request_channel_id: request_channel_id.unwrap_or_default(),
            has_wheel: source.is_none_or(|lottery| lottery.wheel_animation),
            roles: {
                let saved: Vec<_> = required_roles.iter().cloned().map(Some).collect();
                with_missing_choices(known.roles, &saved.iter().collect::<Vec<_>>(), "")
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
