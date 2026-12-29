//! The form of a lottery: new, copied from another, or saved. Once it is open,
//! only its texts, its date and its look change. The bot checks what it is sent.
mod choices;
mod limits;
mod rows;
mod start;

use runique::chrono_tz::Tz;
use runique::prelude::*;
use std::borrow::Cow;

use super::{
    answer::{Answer, Appearance, Offer, Price, Prize, Status},
    labels::Labels,
};
use choices::{Named, keeping};
use limits::Rules;
use rows::Button;
use tools::{
    forms::form_choices::{Choice, Color, with_missing_ids},
    writing::translated_texts::{text, text_with},
};

pub use choices::{Around, LineChoices};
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

/// The offer a new lottery starts with.
static USUAL_OFFERS: [Offer; 1] = [Offer {
    price: Price::Coins { coins: USUAL_PRICE },
    tickets: 1,
    button: None,
}];

/// What the choices of the form are made from.
pub struct Known<'a> {
    pub answer: &'a Answer,
    pub labels: &'a Labels<'a>,
    pub channels: &'a [Choice],
    /// Every role of the server, for who may take part.
    pub roles: Vec<Choice>,
    pub address: &'a str,
    pub guild_id: &'a str,
    /// Its end is written on the clock of the server.
    pub zone: Tz,
}

#[derive(Serialize)]
pub struct Form<'a> {
    title: String,
    subtitle: Cow<'a, str>,
    save: String,
    /// Where it is sent.
    saves: String,
    is_edited: bool,
    name: Cow<'a, str>,
    description: &'a str,
    /// `2026-12-24T18:30`, in `zone`.
    ends_at: String,
    zone: &'static str,
    quick_dates: [QuickDate; 3],
    max_per_member: i64,
    max_in_total: Option<i64>,
    channels: Vec<Named<'a>>,
    channel_id: &'a str,
    request_channels: Vec<Named<'a>>,
    request_channel_id: &'a str,
    has_wheel: bool,
    roles: Vec<Choice>,
    required_roles: &'a [String],
    offers: Vec<OfferRow<'a>>,
    prizes: Vec<PrizeRow<'a>>,
    #[serde(flatten)]
    lines: LineChoices<'a>,
    advice: Option<Advice>,
    color: Color,
    image_url: &'a str,
    mine_button: Button<'a>,
    rules: Rules,
}

/// Shown while an offer or a prize is of one of the `kinds`.
#[derive(Serialize)]
struct Advice {
    text: String,
    kinds: &'static str,
}

#[derive(Serialize)]
struct QuickDate {
    days: i64,
    label: String,
}

impl<'a> Form<'a> {
    pub fn of(start: Start<'a>, known: Known<'a>) -> Self {
        let labels = known.labels;
        let source = start.lottery();
        let edited = start.edited();
        let is_open = edited.is_some_and(|lottery| lottery.status == Status::Open);
        let offers = source.map_or(&USUAL_OFFERS[..], |lottery| &lottery.offers);
        let prizes = source.map_or(&[][..], |lottery| &lottery.prizes);
        let channel_id = source.and_then(|lottery| lottery.channel_id.as_deref());
        let request_channel_id = source.and_then(|lottery| lottery.request_channel_id.as_deref());
        let required_roles = source.map_or(&[][..], |lottery| &lottery.required_role_ids);
        let look = source.and_then(|lottery| lottery.appearance.as_ref());
        let around = Around {
            items: &known.answer.items,
            labels,
            address: known.address,
            guild_id: known.guild_id,
        };
        let items_held = offers.iter().filter_map(Offer::item);
        let items_held = items_held.chain(prizes.iter().filter_map(Prize::item));
        let roles_held: Vec<_> = prizes.iter().filter_map(Prize::role).collect();
        let lines = LineChoices::of(&around, is_open, items_held, &roles_held);
        let refused_roles = lines
            .prize_roles
            .iter()
            .filter_map(|role| Some((role.id.clone(), labels.roles.refusal(&role.id)?.reason())))
            .collect();
        let (title, save) = if edited.is_some() {
            ("lot_edit_title", "lot_btn_save")
        } else {
            ("lot_create_title", "lot_btn_create_draft")
        };
        Self {
            title: text(title),
            subtitle: edited.map_or_else(
                || text("lot_create_subtitle").into(),
                |lottery| Cow::Borrowed(lottery.title.as_str()),
            ),
            save: text(save),
            saves: format!(
                "{}/save/{}",
                known.address,
                edited.map_or("new", |lottery| &lottery.id)
            ),
            is_edited: edited.is_some(),
            name: start.title(),
            description: source.map_or("", |lottery| &lottery.description),
            ends_at: start
                .ends_at(Utc::now())
                .with_timezone(&known.zone)
                .format(FIELD_TIME)
                .to_string(),
            zone: known.zone.name(),
            quick_dates: QUICK_DAYS.map(|days| QuickDate {
                days,
                label: text_with("lot_quick_days", &[("count", &days.to_string())]),
            }),
            max_per_member: source.map_or(USUAL_TICKETS_PER_MEMBER, |lottery| {
                lottery.max_tickets_per_member
            }),
            max_in_total: source.and_then(|lottery| lottery.max_tickets),
            channels: keeping(known.channels, channel_id),
            channel_id: channel_id.unwrap_or_default(),
            request_channels: keeping(known.channels, request_channel_id),
            request_channel_id: request_channel_id.unwrap_or_default(),
            has_wheel: source.is_none_or(|lottery| lottery.wheel_animation),
            roles: with_missing_ids(known.roles, required_roles.iter().map(String::as_str), ""),
            required_roles,
            offers: offers
                .iter()
                .enumerate()
                .map(|(at, offer)| OfferRow::of(at, offer, labels))
                .collect(),
            prizes: prizes
                .iter()
                .enumerate()
                .map(|(at, prize)| PrizeRow::of(at, prize, labels))
                .collect(),
            lines,
            advice: Advice::of(known.answer),
            color: Color {
                name: "appearance.embedColor",
                label: text("lot_field_embed_color"),
                value: look.map_or_else(String::new, |look| look.embed_color.clone()),
                usual: USUAL_COLOR,
            },
            image_url: look.map_or("", |look: &Appearance| &look.image_url),
            mine_button: Button::of(look.map(|look| &look.mine_button)),
            rules: Rules::written(refused_roles),
        }
    }
}

impl Advice {
    /// `None` when the lines may be of any kind.
    fn of(answer: &Answer) -> Option<Self> {
        let (name, kinds) = if !answer.economy_enabled {
            ("lot_advice_economy_off_desc", "COINS ITEM")
        } else if !answer.rpg_enabled {
            ("lot_advice_rpg_off_desc", "ITEM")
        } else {
            return None;
        };
        Some(Self {
            text: text(name),
            kinds,
        })
    }
}
