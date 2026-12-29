//! What the members may sell and on what terms.
use runique::prelude::*;

use super::answer::{self, Item};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_economy::{
    formulaires::market_rules as limits,
    marketplace::settings::{self, MarketSettings},
};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, with_missing_choices, with_missing_ids},
    writing::translated_texts::text_with,
};

#[derive(Serialize)]
pub struct Rules {
    may_manage: bool,
    config: MarketSettings,
    items: Vec<Choice>,
    channels: Vec<Choice>,
    ranges: Ranges,
    blocked_hint: String,
}

/// The least and the most of each number.
#[derive(Serialize)]
struct Ranges {
    tax: limits::Limits,
    hours: limits::Limits,
    listings: limits::Limits,
    price: limits::Limits,
    bid_step: limits::Limits,
    extension: limits::Limits,
    big_sale: limits::Limits,
}

const RANGES: Ranges = Ranges {
    tax: limits::TAX,
    hours: limits::HOURS,
    listings: limits::LISTINGS,
    price: limits::PRICE,
    bid_step: limits::BID_STEP,
    extension: limits::EXTENSION,
    big_sale: limits::BIG_SALE,
};

impl From<&Item> for Choice {
    fn from(item: &Item) -> Self {
        Self {
            id: item.id.clone(),
            name: item.shown_name(),
        }
    }
}

/// `None` when they can't be read.
pub async fn load(visit: &Visit, may_manage: bool) -> Option<Rules> {
    let read = settings::read(visit.engine(), visit.member.clone());
    let (saved, channels) = tokio::join!(
        read_answer::<answer::Rules>(read),
        server_choices::writable_channels(visit),
    );
    let answer::Rules { config, items } = saved?;
    let items = items.iter().map(Choice::from).collect();
    let blocked = config.market_blocked_item_ids.iter().map(String::as_str);
    let channel = &config.market_announce_channel_id;
    let most = limits::MOST_BLOCKED.to_string();
    Some(Rules {
        may_manage,
        items: with_missing_ids(items, blocked, ""),
        channels: with_missing_choices(channels.unwrap_or_default(), &[channel], ""),
        ranges: RANGES,
        blocked_hint: text_with("mar_set_blocked_hint", &[("max", &most)]),
        config,
    })
}
