//! A lottery, new, copied or saved: `/dashboard/{guild_id}/lotteries/save/{lottery_id}`,
//! `POST /api/dashboard/guilds/{guild_id}/lotteries` and
//! `PUT /api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}`. `guild::lotteries::drafts`
//! writes a draft, `guild::lotteries::open_changes` an open lottery.
//!
//! The refusals are the codes the route answers with, such as `lot_bad_title`.
use std::ops::RangeInclusive;

use runique::chrono::TimeDelta;
use runique::prelude::{serde_json::Value, *};

use base_database::db::now;
use base_writing::sent_values::{date_in, length};
use entities_games::lottery::{self, ActiveModel};
use form_shared::page_form::{
    Field, List, PageForm,
    Sent::{Number, NumberIfAny, SeveralIfShown, Toggle, Words, WordsIfAny, WordsOrNull},
    describe,
};

pub const OFFERS: &str = "offers";
pub const PRIZES: &str = "prizes";
pub const MOST_OFFERS: usize = 5;
pub const MOST_PRIZES: usize = 10;

const LONGEST_TITLE: usize = 80;
const LONGEST_DESCRIPTION: usize = 1000;
const MOST_ROLES: usize = 10;
/// The tickets a member buys at most, 0 for as many as they like.
const PER_MEMBER: RangeInclusive<f64> = 0.0..=10_000.0;
const IN_ALL: RangeInclusive<f64> = 1.0..=1_000_000.0;
/// From now to the draw, in minutes.
pub(crate) const SOONEST: i64 = 5;
const LATEST: i64 = 90 * 24 * 60;

const OFFER: &[Field] = &[
    ("kind", Words),
    ("tickets", Number),
    ("coins", NumberIfAny),
    ("itemId", WordsIfAny),
    ("quantity", NumberIfAny),
    ("label", WordsIfAny),
    ("button.emoji", Words),
    ("button.label", Words),
    ("button.style", Words),
];
const PRIZE: &[Field] = &[
    ("kind", Words),
    ("coins", NumberIfAny),
    ("itemId", WordsIfAny),
    ("quantity", NumberIfAny),
    ("roleId", WordsIfAny),
    ("label", WordsIfAny),
];

#[form(
    schema = lottery,
    fields = [
        title, description, max_tickets, max_tickets_per_member, channel_id, wheel_animation,
        request_channel_id
    ]
)]
pub struct LotteryDetails;

/// Its offers and its prizes are saved with it: the bot takes each list whole, and
/// refuses two offers that sell the same.
impl PageForm for LotteryDetails {
    const NAME: &'static str = "lottery_form";
    const FIELDS: &'static [Field] = &[
        ("title", Words),
        ("description", Words),
        ("endsAt", Words),
        // The end an open lottery has: the same is left out.
        ("shownEnd", Words),
        ("maxTickets", Number),
        ("maxTicketsPerMember", Number),
        ("channelId", WordsOrNull),
        ("requiredRoleIds", SeveralIfShown),
        ("wheelAnimation", Toggle),
        ("requestChannelId", WordsOrNull),
        ("appearance.embedColor", Words),
        ("appearance.imageUrl", Words),
        ("appearance.mineButton.emoji", Words),
        ("appearance.mineButton.label", Words),
        ("appearance.mineButton.style", Words),
    ];
    const LISTS: &'static [List] = &[
        List {
            name: OFFERS,
            most: MOST_OFFERS,
            fields: OFFER,
            lists: &[],
        },
        List {
            name: PRIZES,
            most: MOST_PRIZES,
            fields: PRIZE,
            lists: &[],
        },
    ];
}

impl RuniqueForm for LotteryDetails {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

fn whole_number_within(sent: &Value, limits: &RangeInclusive<f64>) -> Option<i32> {
    let number = sent.as_f64()?;
    (number.fract() == 0.0 && limits.contains(&number)).then_some(number as i32)
}

/// When the lottery is drawn, far enough for members to see it.
pub(crate) fn drawn_at(sent: Option<&Value>) -> Result<NaiveDateTime, &'static str> {
    let ends_at = sent.and_then(Value::as_str).and_then(date_in);
    let ends_at = ends_at.ok_or("lot_bad_end_date")?;
    let left = ends_at - now();
    if left < TimeDelta::minutes(SOONEST) {
        return Err("lot_end_too_soon");
    }
    if left > TimeDelta::minutes(LATEST) {
        return Err("lot_end_too_far");
    }
    Ok(ends_at)
}

/// The title and the description, without the spaces around them.
pub(crate) fn texts<'a>(
    title: Option<&'a Value>,
    description: Option<&'a Value>,
) -> Result<(&'a str, &'a str), &'static str> {
    let title = title.and_then(Value::as_str).unwrap_or_default().trim();
    if title.is_empty() || length(title) > LONGEST_TITLE {
        return Err("lot_bad_title");
    }
    let description = match description {
        None | Some(Value::Null) => "",
        Some(Value::String(text)) => text.trim(),
        Some(_) => return Err("lot_bad_description"),
    };
    if length(description) > LONGEST_DESCRIPTION {
        return Err("lot_bad_description");
    }
    Ok((title, description))
}

/// The roles to hold one of to play, each once.
fn required_roles(sent: Option<&Value>) -> Result<Vec<String>, &'static str> {
    const WRONG: &str = "lot_bad_required_roles";
    let mut roles: Vec<String> = Vec::new();
    let Some(sent) = sent.filter(|sent| !sent.is_null()) else {
        return Ok(roles);
    };
    for id in sent.as_array().ok_or(WRONG)? {
        let id = id.as_str().filter(|id| !id.is_empty()).ok_or(WRONG)?;
        if roles.iter().all(|kept| kept != id) {
            roles.push(id.to_string());
        }
    }
    if roles.len() > MOST_ROLES {
        return Err(WRONG);
    }
    Ok(roles)
}

impl LotteryDetails {
    /// The lottery `sent` describes, in the order the page shows its mistakes. Its
    /// offers, its prizes and its look come after: `guild::lotteries::stored` checks them
    /// as it does those already saved.
    pub fn read(sent: &Value) -> Result<ActiveModel, &'static str> {
        let field = |name: &str| sent.get(name);
        let (title, description) = texts(field("title"), field("description"))?;
        let ends_at = drawn_at(field("endsAt"))?;
        let per_member =
            field("maxTicketsPerMember").and_then(|sent| whole_number_within(sent, &PER_MEMBER));
        let per_member = per_member.ok_or("lot_bad_max_tickets")?;
        let in_all = match field("maxTickets") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) if text.is_empty() => None,
            Some(sent) => Some(whole_number_within(sent, &IN_ALL).ok_or("lot_bad_max_total")?),
        };
        let roles = required_roles(field("requiredRoleIds"))?;
        let channel = |name: &str| {
            let id = field(name).and_then(Value::as_str);
            id.filter(|id| !id.is_empty()).map(str::to_string)
        };
        Ok(ActiveModel {
            title: Set(title.to_string()),
            description: Set(description.to_string()),
            channel_id: Set(channel("channelId")),
            ends_at: Set(ends_at),
            max_tickets_per_member: Set(per_member),
            max_tickets: Set(in_all),
            request_channel_id: Set(channel("requestChannelId")),
            wheel_animation: Set(field("wheelAnimation") != Some(&Value::Bool(false))),
            required_role_ids: Set(Some(roles)),
            ..Default::default()
        })
    }
}
